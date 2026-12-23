pub mod ai;
pub mod config;
pub mod knowledge_base;
pub mod logger;
pub mod mock_interview;
pub mod pipeline;
pub mod platform;
pub mod skills;
pub mod stt;
pub mod updater;
pub mod window_coordinator;

use ai::providers::{InferenceRequest, verify_provider_api_key};
use ai::router::{StreamDelta, ai_routes_readiness_error, run_with_failover};
use config::chats::{ChatSession, ChatStore, StoredAnswerEntry, load_chats, now_ms, save_chats};
use config::secrets;
use config::settings::{
    AppSettings, AudioSourceMode, LlmProviderId, SttEngineMode, WhisperModelId, load_settings,
    save_settings,
};
use knowledge_base::{KbCard, KbImportResult, KbSearchHit, KbSnapshot, KnowledgeBase};
use logger::LogEntry;
use mock_interview::{
    FollowUpHint, MockScore, MockSnapshot, MockStore, PracticeEntry, RubricItem,
    bank_to_reference_cards, build_followup_prompts, build_grade_prompts, extract_md_section,
    parse_verdict, practice_to_reference_cards, strip_verdict,
};
use pipeline::{CaptureSummary, PipelineRuntime, PromptRunInput, read_dropped_text_file};
use platform::traits::{CaptureRect, KeyTyper, StealthStatus, TyperOptions};
use serde::Serialize;
use skills::loader::save_custom_skill;
use skills::profile::{CandidateProfile, load_profile, save_profile};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use stt::vad::SILERO_VAD_MODEL_URL;
use stt::whisper::{
    DownloadControl, ModelDownloadProgress, WhisperModelSpec, download_file_atomic,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tracing::{error, info, warn};
use tracing_subscriber::prelude::*;
use updater::{AppUpdateState, UpdaterRuntime};
use window_coordinator::{HudVisibilitySnapshot, WindowCoordinator, stealth_hw_changed};

#[cfg(target_os = "windows")]
use platform::windows::typer::WindowsKeyTyper;

pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub profile: Mutex<CandidateProfile>,
    pub chats: Mutex<ChatStore>,
    pub kb: Mutex<KnowledgeBase>,
    pub mock: Mutex<MockStore>,
    pub mock_active: AtomicBool,
    pub tts_pid: AtomicU32,
    pub github_stats_cache: Mutex<Option<(std::time::Instant, GitHubRepoStats)>>,
    pub coordinator: WindowCoordinator,
    pub pipeline: Arc<PipelineRuntime>,
    pub download_control: DownloadControl,
    pub active_download: AtomicBool,
    pub panic_generation: AtomicU64,
    active_streams: Mutex<HashMap<String, ActiveStreamHandle>>,
    pub updater: UpdaterRuntime,
    #[cfg(target_os = "windows")]
    pub typer: WindowsKeyTyper,
}

struct ActiveStreamHandle {
    session_id: String,
    streamed_chars: Arc<AtomicUsize>,
    superseded: Arc<AtomicBool>,
    cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
}

struct ActiveStreamGuard<'a> {
    map: &'a Mutex<HashMap<String, ActiveStreamHandle>>,
    request_id: String,
}

impl Drop for ActiveStreamGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.map.lock() {
            guard.remove(&self.request_id);
        }
    }
}

struct ActiveFlagGuard<'a>(&'a AtomicBool);

impl Drop for ActiveFlagGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitHubRepoStats {
    pub stars: u64,
    pub downloads: u64,
    pub forks: u64,
    pub repo_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrapPayload {
    pub os: &'static str,
    pub settings: AppSettings,
    pub stealth: StealthStatus,
    pub visibility: HudVisibilitySnapshot,
    pub api_keys_configured: HashMap<String, bool>,
    pub chats: Vec<ChatSession>,
    pub active_chat_id: String,
}

fn key_presence_map() -> HashMap<String, bool> {
    let mut map = HashMap::new();
    for provider in [
        "gemini",
        "groq",
        "openrouter",
        "openai",
        "anthropic",
        "custom",
        "deepgram",
        "azure_speech",
        "azure_region",
        "custom_stt",
    ] {
        map.insert(
            provider.to_string(),
            secrets::load_api_key(provider).is_some(),
        );
    }
    map
}

fn build_bootstrap_payload(state: &AppState) -> AppBootstrapPayload {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let mut stealth = platform::current_stealth_status();
    stealth.non_activating = settings.stealth.non_activating;
    stealth.capture_excluded = settings.stealth.exclude_from_capture;
    stealth.layered_stripped = settings.stealth.opaque_mode || !settings.stealth.click_through;
    let (chats, active_chat_id) = state
        .chats
        .lock()
        .map(|c| (c.sessions.clone(), c.active_session_id.clone()))
        .unwrap_or_else(|_| {
            let def = ChatStore::default();
            (def.sessions, def.active_session_id)
        });
    AppBootstrapPayload {
        os: std::env::consts::OS,
        settings,
        stealth,
        visibility: state.coordinator.snapshot(),
        api_keys_configured: key_presence_map(),
        chats,
        active_chat_id,
    }
}

#[tauri::command]
fn get_app_state(_app: AppHandle, state: State<AppState>) -> AppBootstrapPayload {
    build_bootstrap_payload(&state)
}

const GITHUB_STATS_TTL: std::time::Duration = std::time::Duration::from_secs(300);
const GITHUB_REPO_API: &str = "https://api.github.com/repos/TechyCSR/OpenCluely";
const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/TechyCSR/OpenCluely/releases?per_page=100";

#[tauri::command]
async fn get_github_repo_stats(state: State<'_, AppState>) -> Result<GitHubRepoStats, String> {
    if let Ok(cache) = state.github_stats_cache.lock()
        && let Some((fetched_at, ref cached)) = *cache
        && fetched_at.elapsed() < GITHUB_STATS_TTL
    {
        return Ok(cached.clone());
    }

    let client = state.pipeline.http_client.clone();
    let repo_req = client
        .get(GITHUB_REPO_API)
        .header("User-Agent", "OpenCluely-App")
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(6))
        .send();
    let releases_req = client
        .get(GITHUB_RELEASES_API)
        .header("User-Agent", "OpenCluely-App")
        .header("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(6))
        .send();

    let (repo_res, releases_res) = tokio::join!(repo_req, releases_req);
    let repo_resp = repo_res.map_err(|e| format!("GitHub repo request failed: {e}"))?;
    if !repo_resp.status().is_success() {
        return Err(format!("GitHub repo HTTP {}", repo_resp.status()));
    }
    let repo_json: serde_json::Value = repo_resp
        .json()
        .await
        .map_err(|e| format!("GitHub repo JSON error: {e}"))?;

    let stars = repo_json["stargazers_count"].as_u64().unwrap_or(0);
    let forks = repo_json["forks_count"].as_u64().unwrap_or(0);

    let mut downloads = 0u64;
    if let Ok(rel_resp) = releases_res
        && rel_resp.status().is_success()
        && let Ok(rel_json) = rel_resp.json::<serde_json::Value>().await
        && let Some(arr) = rel_json.as_array()
    {
        for rel in arr {
            if let Some(assets) = rel["assets"].as_array() {
                for asset in assets {
                    downloads =
                        downloads.saturating_add(asset["download_count"].as_u64().unwrap_or(0));
                }
            }
        }
    }

    let stats = GitHubRepoStats {
        stars,
        downloads,
        forks,
        repo_url: "https://github.com/TechyCSR/OpenCluely".to_string(),
    };
    if let Ok(mut cache) = state.github_stats_cache.lock() {
        *cache = Some((std::time::Instant::now(), stats.clone()));
    }
    Ok(stats)
}

#[tauri::command]
fn reset_settings_to_defaults(
    app: AppHandle,
    state: State<AppState>,
) -> Result<AppBootstrapPayload, String> {
    let next = AppSettings {
        onboarding_completed: true,
        ..Default::default()
    };
    save_settings(&app, &next)?;
    {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        *guard = next.clone();
    }
    let _ = state
        .coordinator
        .apply_stealth_to_all(&app, &next.stealth)?;
    let _ = app.emit("hud:settings-updated", &next);
    info!("all settings restored to defaults");
    Ok(build_bootstrap_payload(&state))
}

#[tauri::command]
fn restart_onboarding(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let next = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.onboarding_completed = false;
        guard.clone()
    };
    save_settings(&app, &next)?;
    let _ = app.emit("hud:settings-updated", &next);
    let _ = state
        .coordinator
        .set_window_visible(&app, "settings", false, false, &next.stealth);
    if let Some(onboarding) = app.get_webview_window("onboarding") {
        let _ = onboarding.center();
    }
    state
        .coordinator
        .set_window_visible(&app, "onboarding", true, true, &next.stealth)?;
    let _ = app.emit_to("onboarding", "hud:onboarding-reset", ());
    info!("onboarding wizard restarted from preferences");
    Ok(())
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    next: AppSettings,
) -> Result<StealthStatus, String> {
    save_settings(&app, &next)?;
    let prev_stealth = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        let old = guard.stealth.clone();
        *guard = next.clone();
        old
    };
    let stealth = if stealth_hw_changed(&prev_stealth, &next.stealth) {
        state
            .coordinator
            .apply_stealth_to_all(&app, &next.stealth)?
    } else {
        let mut status = platform::current_stealth_status();
        status.non_activating = next.stealth.non_activating;
        status.capture_excluded = next.stealth.exclude_from_capture;
        status.layered_stripped = !next.stealth.click_through;
        status
    };
    let _ = app.emit("hud:settings-updated", &next);
    Ok(stealth)
}

#[tauri::command]
fn set_provider_api_key(
    app: AppHandle,
    provider: String,
    api_key: String,
) -> Result<HashMap<String, bool>, String> {
    secrets::store_api_key(&provider, &api_key)?;
    let status = key_presence_map();
    let _ = app.emit("hud:keys-updated", &status);
    Ok(status)
}

#[tauri::command]
fn toggle_hud_visibility(
    app: AppHandle,
    state: State<AppState>,
) -> Result<HudVisibilitySnapshot, String> {
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state.coordinator.toggle_all_visibility(&app, &stealth)
}

fn execute_panic_wipe(app: &AppHandle, state: &AppState) -> Result<HudVisibilitySnapshot, String> {
    state.panic_generation.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut streams) = state.active_streams.lock() {
        for (_, mut handle) in streams.drain() {
            handle.superseded.store(true, Ordering::Release);
            if let Some(tx) = handle.cancel_tx.take() {
                let _ = tx.send(());
            }
        }
    }
    let _ = state.pipeline.stop_listening();
    state.pipeline.clear_history();
    if let Ok(mut chats) = state.chats.lock() {
        chats.reset_all_sessions();
        let _ = save_chats(app, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    #[cfg(target_os = "windows")]
    state.typer.cancel();
    state.coordinator.panic_wipe(app)
}

#[tauri::command]
fn panic_wipe_hud(app: AppHandle, state: State<AppState>) -> Result<HudVisibilitySnapshot, String> {
    execute_panic_wipe(&app, &state)
}

#[tauri::command]
fn toggle_click_through(app: AppHandle, state: State<AppState>) -> Result<StealthStatus, String> {
    let updated = {
        let mut guard = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        guard.stealth.click_through = !guard.stealth.click_through;
        guard.clone()
    };
    save_settings(&app, &updated)?;
    let status = state
        .coordinator
        .apply_stealth_to_all(&app, &updated.stealth)?;
    let _ = app.emit("hud:settings-updated", &updated);
    Ok(status)
}

#[tauri::command]
fn set_pill_popover(app: AppHandle, state: State<AppState>, expanded: bool) -> Result<(), String> {
    state.coordinator.set_pill_popover(&app, expanded)
}

#[tauri::command]
fn set_pill_banner(app: AppHandle, state: State<AppState>, open: bool) -> Result<(), String> {
    state.coordinator.set_pill_banner(&app, open)
}

#[tauri::command]
fn open_answer_deck(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(10);
    state.coordinator.open_answer_deck(&app, gap)
}

#[tauri::command]
fn close_answer_deck(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.coordinator.close_answer_deck(&app)
}

#[tauri::command]
fn snap_answer_to_webcam(app: AppHandle, state: State<AppState>) -> Result<bool, String> {
    state.coordinator.snap_answer_to_webcam(&app)
}

#[tauri::command]
fn list_kb_cards(state: State<AppState>) -> KbSnapshot {
    state
        .kb
        .lock()
        .map(|kb| kb.snapshot())
        .unwrap_or(KbSnapshot {
            cards: Vec::new(),
            warning: Some("知识库锁异常".to_string()),
        })
}

#[tauri::command]
fn upsert_kb_card(
    app: AppHandle,
    state: State<AppState>,
    card: KbCard,
) -> Result<KbSnapshot, String> {
    let mut kb = state
        .kb
        .lock()
        .map_err(|_| "knowledge base lock poisoned".to_string())?;
    let snap = kb.upsert_card(&app, card)?;
    let _ = app.emit("hud:kb-updated", &snap);
    Ok(snap)
}

#[tauri::command]
fn delete_kb_card(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<KbSnapshot, String> {
    let mut kb = state
        .kb
        .lock()
        .map_err(|_| "knowledge base lock poisoned".to_string())?;
    let snap = kb.delete_card(&app, &id)?;
    let _ = app.emit("hud:kb-updated", &snap);
    Ok(snap)
}

#[tauri::command]
fn import_kb_markdown(
    app: AppHandle,
    state: State<AppState>,
    markdown: String,
    category: Option<String>,
) -> Result<KbImportResult, String> {
    let mut kb = state
        .kb
        .lock()
        .map_err(|_| "knowledge base lock poisoned".to_string())?;
    let res = kb.import_markdown(&app, &markdown, category.as_deref().unwrap_or("导入笔记"))?;
    let _ = app.emit("hud:kb-updated", &res.snapshot);
    Ok(res)
}

#[tauri::command]
fn reset_kb_presets(app: AppHandle, state: State<AppState>) -> Result<KbSnapshot, String> {
    let mut kb = state
        .kb
        .lock()
        .map_err(|_| "knowledge base lock poisoned".to_string())?;
    let snap = kb.reset_to_presets(&app)?;
    let _ = app.emit("hud:kb-updated", &snap);
    Ok(snap)
}

#[tauri::command]
fn search_kb_preview(state: State<AppState>, query: String, top_k: Option<usize>) -> Vec<KbSearchHit> {
    let enabled = state
        .settings
        .lock()
        .map(|s| s.kb_enabled)
        .unwrap_or(true);
    if !enabled || query.trim().is_empty() {
        return Vec::new();
    }
    state
        .kb
        .lock()
        .map(|kb| kb.search(&query, top_k.unwrap_or(2).clamp(1, 5), 3.0))
        .unwrap_or_default()
}

fn spawn_llm_warmup(http: reqwest::Client, settings: &AppSettings) {
    let Some(route) = settings.routes.iter().find(|r| r.enabled) else {
        return;
    };
    let target_url = match route.provider {
        LlmProviderId::Custom | LlmProviderId::Ollama => route
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
            .map(|s| s.trim_end_matches('/').to_string()),
        LlmProviderId::Gemini => Some("https://generativelanguage.googleapis.com".to_string()),
        LlmProviderId::Groq => Some("https://api.groq.com".to_string()),
        LlmProviderId::Openrouter => Some("https://openrouter.ai".to_string()),
        LlmProviderId::Openai => Some("https://api.openai.com".to_string()),
        LlmProviderId::Anthropic => Some("https://api.anthropic.com".to_string()),
    };
    if let Some(url) = target_url {
        let http_llm = http.clone();
        tauri::async_runtime::spawn(async move {
            let _ = http_llm
                .head(&url)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await;
        });
    }

    let stt_url = match settings.stt_engine {
        SttEngineMode::CustomStt => {
            let custom = settings
                .stt_base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                .unwrap_or("https://api.siliconflow.cn");
            Some(custom.trim_end_matches('/').to_string())
        }
        SttEngineMode::GroqWhisper => Some("https://api.groq.com".to_string()),
        SttEngineMode::Deepgram => Some("https://api.deepgram.com".to_string()),
        _ => None,
    };
    if let Some(url) = stt_url {
        tauri::async_runtime::spawn(async move {
            let _ = http
                .head(&url)
                .timeout(std::time::Duration::from_secs(4))
                .send()
                .await;
        });
    }
}

#[tauri::command]
fn warmup_ai_connection(state: State<AppState>) {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    spawn_llm_warmup(state.pipeline.http_client.clone(), &settings);
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MockGradeResult {
    pub raw_markdown: String,
    pub score: Option<MockScore>,
    pub better_answer: String,
    pub takeaway: String,
}

fn sync_mock_into_kb(state: &AppState) {
    let refs = state.mock.lock().ok().map(|m| {
        (
            bank_to_reference_cards(&m.bank),
            practice_to_reference_cards(&m.practice_history),
        )
    });
    if let Some((bank_cards, practice_cards)) = refs
        && let Ok(mut kb) = state.kb.lock()
    {
        kb.set_runtime_references(bank_cards, practice_cards);
    }
}

#[tauri::command]
fn get_mock_state(state: State<AppState>) -> MockSnapshot {
    state
        .mock
        .lock()
        .map(|m| m.snapshot())
        .unwrap_or_else(|_| MockStore::default().snapshot())
}

#[tauri::command]
fn set_mock_mode_active(app: AppHandle, state: State<AppState>, active: bool) {
    state.mock_active.store(active, Ordering::Release);
    let _ = app.emit("hud:mock-active", active);
}

fn stop_native_tts_inner(state: &AppState) {
    let pid = state.tts_pid.swap(0, Ordering::AcqRel);
    #[cfg(target_os = "windows")]
    if pid != 0 {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F", "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(target_os = "windows"))]
    let _ = pid;
}

#[tauri::command]
fn stop_mock_speech(state: State<AppState>) -> Result<(), String> {
    stop_native_tts_inner(&state);
    Ok(())
}

#[tauri::command]
async fn speak_mock_question(
    state: State<'_, AppState>,
    text: String,
    rate: Option<f32>,
) -> Result<(), String> {
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() {
        return Ok(());
    }
    stop_native_tts_inner(&state);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let clamped = rate.unwrap_or(1.0).clamp(0.75, 1.5);
        let sapi_rate = ((clamped - 1.0) * 6.0).round().clamp(-3.0, 4.0) as i32;
        let script = concat!(
            "Add-Type -AssemblyName System.Speech; ",
            "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; ",
            "try { ",
            "$v = $s.GetInstalledVoices() | Where-Object { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'zh*' } | Select-Object -First 1; ",
            "if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }; ",
            "$s.Rate = [int]$env:OPENCLUELY_TTS_RATE; ",
            "$s.Volume = 100; ",
            "$s.Speak($env:OPENCLUELY_TTS_TEXT) ",
            "} finally { $s.Dispose() }"
        );
        let mut child = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .env("OPENCLUELY_TTS_TEXT", &trimmed)
            .env("OPENCLUELY_TTS_RATE", sapi_rate.to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("无法启动 Windows 语音朗读：{e}"))?;

        let pid = child.id();
        state.tts_pid.store(pid, Ordering::Release);

        let wait_res = tokio::task::spawn_blocking(move || child.wait())
            .await
            .map_err(|e| format!("语音朗读等待失败：{e}"))?;
        let _ = state
            .tts_pid
            .compare_exchange(pid, 0, Ordering::AcqRel, Ordering::Acquire);
        let _ = wait_res;
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = rate;
        Err("原生系统朗读仅支持 Windows".to_string())
    }
}

#[tauri::command]
fn start_mock_mic_listening(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    stop_native_tts_inner(&state);
    let mut settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    // Always capture user's microphone during mock practice without mutating saved loopback settings.
    settings.audio_source_mode = AudioSourceMode::Mic;
    state.mock_active.store(true, Ordering::Release);
    let _ = app.emit("hud:mock-active", true);
    state.pipeline.start_listening(app.clone(), settings)?;
    let _ = app.emit("hud:listening-changed", true);
    Ok(())
}

#[tauri::command]
fn start_mock_loopback_test(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    // Force system loopback capture without mutating saved settings, and keep mock_active=false
    // so the live HUD & Answer Deck recognize and auto-answer the spoken mock question.
    settings.audio_source_mode = AudioSourceMode::Loopback;
    state.mock_active.store(false, Ordering::Release);
    let _ = app.emit("hud:mock-active", false);
    state
        .pipeline
        .start_listening(app.clone(), settings.clone())?;
    spawn_llm_warmup(state.pipeline.http_client.clone(), &settings);
    if let Err(err) = state
        .coordinator
        .open_answer_deck(&app, settings.window_gap_px)
    {
        warn!(error = %err, "failed opening answer deck on mock loopback test");
    }
    let _ = app.emit("hud:listening-changed", true);
    info!("mock loopback live-recognition test listening started");
    Ok(())
}

#[tauri::command]
fn save_mock_practice(
    app: AppHandle,
    state: State<AppState>,
    entry: PracticeEntry,
) -> Result<MockSnapshot, String> {
    let snap = {
        let mut mock = state
            .mock
            .lock()
            .map_err(|_| "mock store lock poisoned".to_string())?;
        mock.save_practice(&app, entry)?
    };
    sync_mock_into_kb(&state);
    let _ = app.emit("hud:mock-updated", &snap);
    Ok(snap)
}

#[tauri::command]
fn delete_mock_practice(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<MockSnapshot, String> {
    let snap = {
        let mut mock = state
            .mock
            .lock()
            .map_err(|_| "mock store lock poisoned".to_string())?;
        mock.delete_practice(&app, &id)?
    };
    sync_mock_into_kb(&state);
    let _ = app.emit("hud:mock-updated", &snap);
    Ok(snap)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn grade_mock_answer(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    question: String,
    rubric: Vec<RubricItem>,
    avoid: Vec<String>,
    reference_answer: String,
    user_answer: String,
    spoken_seconds: u32,
    follow_up_depth: Option<u8>,
    attempts: Option<u8>,
) -> Result<MockGradeResult, String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let profile_ctx = state
        .profile
        .lock()
        .ok()
        .map(|p| p.to_prompt_context())
        .filter(|s| !s.trim().is_empty());

    let (system_prompt, user_prompt) = build_grade_prompts(
        &question,
        &rubric,
        &avoid,
        &reference_answer,
        &user_answer,
        spoken_seconds,
        profile_ctx.as_deref(),
    );

    let req = InferenceRequest {
        system_prompt,
        history: Vec::new(),
        user_prompt,
        image_jpeg: None,
    };

    let mut full_raw = String::new();
    run_with_failover(
        &state.pipeline.http_client,
        &settings.routes,
        &request_id,
        &req,
        |delta| {
            if delta.kind == "chunk"
                && let Some(text) = &delta.text
            {
                full_raw.push_str(text);
            }
            let _ = app.emit_to("settings", "hud:mock-delta", &delta);
        },
    )
    .await?;

    let score = parse_verdict(
        &full_raw,
        &rubric,
        follow_up_depth.unwrap_or(0),
        attempts.unwrap_or(1),
    );
    let cleaned_md = strip_verdict(&full_raw);
    let better_answer = extract_md_section(&cleaned_md, "升级版口述示范");
    let takeaway = extract_md_section(&cleaned_md, "一句话改进建议");

    Ok(MockGradeResult {
        raw_markdown: cleaned_md,
        score,
        better_answer,
        takeaway,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn generate_mock_followup(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    question: String,
    user_answer: String,
    follow_up_hints: Vec<FollowUpHint>,
    pressure: bool,
) -> Result<String, String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let profile_ctx = state
        .profile
        .lock()
        .ok()
        .map(|p| p.to_prompt_context())
        .filter(|s| !s.trim().is_empty());

    let (system_prompt, user_prompt) = build_followup_prompts(
        &question,
        &user_answer,
        &follow_up_hints,
        pressure,
        profile_ctx.as_deref(),
    );

    let req = InferenceRequest {
        system_prompt,
        history: Vec::new(),
        user_prompt,
        image_jpeg: None,
    };

    let mut full_text = String::new();
    run_with_failover(
        &state.pipeline.http_client,
        &settings.routes,
        &request_id,
        &req,
        |delta| {
            if delta.kind == "chunk"
                && let Some(text) = &delta.text
            {
                full_text.push_str(text);
            }
            let _ = app.emit_to("settings", "hud:mock-delta", &delta);
        },
    )
    .await?;

    Ok(full_text.trim().to_string())
}

#[tauri::command]
fn open_snipper(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    state.coordinator.open_snipper(&app, &settings.stealth)
}

#[tauri::command]
fn close_snipper(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state.coordinator.close_snipper(&app, &stealth)
}

static SETTINGS_HOTKEY_REGISTERED: AtomicBool = AtomicBool::new(false);

fn toggle_settings_surface(
    app: &AppHandle,
    state: &AppState,
    open: Option<bool>,
) -> Result<(), String> {
    let tracked_open = state.coordinator.snapshot().settings_open;
    let actually_visible = state
        .coordinator
        .is_window_actually_visible(app, "settings");
    let is_focused = app
        .get_webview_window("settings")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    // Only close on toggle when Settings is genuinely open, OS-visible, and focused.
    let currently_active = tracked_open && actually_visible && is_focused;
    let next_open = open.unwrap_or(!currently_active);
    if !next_open {
        stop_native_tts_inner(state);
        state.mock_active.store(false, Ordering::Release);
        let _ = app.emit("hud:mock-active", false);
    }
    let stealth = state
        .settings
        .lock()
        .map(|s| s.stealth.clone())
        .unwrap_or_default();
    state
        .coordinator
        .set_window_visible(app, "settings", next_open, next_open, &stealth)
}

#[tauri::command]
fn toggle_settings_window(
    app: AppHandle,
    state: State<AppState>,
    open: Option<bool>,
    tab: Option<String>,
) -> Result<(), String> {
    if let Some(target_tab) = tab.filter(|t| !t.trim().is_empty()) {
        let _ = app.emit_to("settings", "hud:settings-tab", target_tab);
    }
    toggle_settings_surface(&app, &state, open)
}

#[tauri::command]
fn is_settings_shortcut_registered() -> bool {
    SETTINGS_HOTKEY_REGISTERED.load(Ordering::Acquire)
}

#[tauri::command]
fn set_input_focus_unlock(
    app: AppHandle,
    state: State<AppState>,
    window_label: String,
    unlocked: bool,
) -> Result<StealthStatus, String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    state
        .coordinator
        .set_input_focus_unlock(&app, &window_label, &settings, unlocked)
}

#[tauri::command]
fn begin_window_drag(window: WebviewWindow, state: State<AppState>) -> Result<(), String> {
    state.coordinator.begin_window_drag(&window)
}

#[tauri::command]
fn complete_onboarding(
    app: AppHandle,
    state: State<AppState>,
    next: AppSettings,
) -> Result<(), String> {
    let mut final_settings = next;
    final_settings.onboarding_completed = true;
    save_settings(&app, &final_settings)?;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = final_settings.clone();
    }
    state.coordinator.set_window_visible(
        &app,
        "onboarding",
        false,
        false,
        &final_settings.stealth,
    )?;
    let _ = state
        .coordinator
        .apply_stealth_to_all(&app, &final_settings.stealth);
    let _ = app.emit("hud:settings-updated", &final_settings);
    Ok(())
}

#[tauri::command]
fn start_listening(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    state.mock_active.store(false, Ordering::Release);
    let _ = app.emit("hud:mock-active", false);
    state
        .pipeline
        .start_listening(app.clone(), settings.clone())?;
    spawn_llm_warmup(state.pipeline.http_client.clone(), &settings);
    if let Err(err) = state
        .coordinator
        .open_answer_deck(&app, settings.window_gap_px)
    {
        warn!(error = %err, "failed opening answer deck on voice capture start");
    }
    let _ = app.emit("hud:listening-changed", true);
    info!("live audio listening started");
    Ok(())
}

#[tauri::command]
fn stop_listening(app: AppHandle, state: State<AppState>) -> Result<(), String> {
    state.pipeline.stop_listening()?;
    state.mock_active.store(false, Ordering::Release);
    let _ = app.emit("hud:mock-active", false);
    let _ = app.emit("hud:listening-changed", false);
    info!("live audio listening stopped");
    Ok(())
}

fn sync_active_chat_history(state: &AppState, store: &ChatStore) {
    state.pipeline.set_history(store.active_history_messages());
}

#[tauri::command]
fn create_chat_session(app: AppHandle, state: State<AppState>) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.create_session();
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    info!(session_id = %snapshot.active_session_id, "created new chat session");
    Ok(snapshot)
}

#[tauri::command]
fn select_chat_session(
    app: AppHandle,
    state: State<AppState>,
    session_id: String,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.select_session(&session_id)?;
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn delete_chat_session(
    app: AppHandle,
    state: State<AppState>,
    session_id: String,
) -> Result<ChatStore, String> {
    let snapshot = {
        let mut guard = state
            .chats
            .lock()
            .map_err(|_| "chats lock poisoned".to_string())?;
        guard.delete_session(&session_id)?;
        save_chats(&app, &guard)?;
        sync_active_chat_history(&state, &guard);
        guard.clone()
    };
    let _ = app.emit("hud:chats-updated", &snapshot);
    info!(deleted = %session_id, active = %snapshot.active_session_id, "deleted chat session");
    Ok(snapshot)
}

#[tauri::command]
fn clear_session_history(app: AppHandle, state: State<AppState>) {
    // Starts a fresh active chat while keeping previous stored chats accessible via < >.
    if let Ok(mut guard) = state.chats.lock() {
        guard.create_session();
        let _ = save_chats(&app, &guard);
        sync_active_chat_history(&state, &guard);
        let _ = app.emit("hud:chats-updated", &*guard);
    } else {
        state.pipeline.clear_history();
        let _ = app.emit("hud:history-cleared", ());
    }
    info!("started new chat session");
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionDeltaEvent<'a> {
    session_id: &'a str,
    #[serde(flatten)]
    delta: &'a StreamDelta,
}

fn emit_loading_answer_card(
    app: &AppHandle,
    state: &AppState,
    settings: &AppSettings,
    session_id: &str,
    request_id: &str,
    source: &str,
    preview_prompt: &str,
) {
    if let Ok(mut chats) = state.chats.lock() {
        chats.upsert_entry_init(
            session_id,
            StoredAnswerEntry {
                id: request_id.to_string(),
                prompt: preview_prompt.to_string(),
                source: source.to_string(),
                skill_id: settings.active_skill.clone(),
                provider: None,
                model: None,
                latency_ms: None,
                ocr_elapsed_ms: None,
                content: String::new(),
                streaming: true,
                error: None,
                created_at: now_ms(),
            },
        );
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    let _ = state
        .coordinator
        .open_answer_deck(app, settings.window_gap_px);
    let payload = serde_json::json!({
        "sessionId": session_id,
        "requestId": request_id,
        "prompt": preview_prompt,
        "source": source,
        "skillId": settings.active_skill,
    });
    let _ = app.emit_to("answer", "hud:answer-init", payload);
}

fn emit_answer_error_delta(
    app: &AppHandle,
    state: &AppState,
    session_id: &str,
    request_id: &str,
    err: &str,
) {
    if let Ok(mut chats) = state.chats.lock() {
        chats.finalize_entry(
            session_id,
            request_id,
            None,
            None,
            None,
            None,
            Some(err.to_string()),
        );
        let _ = save_chats(app, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    let delta = StreamDelta {
        request_id: request_id.to_string(),
        kind: "error",
        provider: None,
        model: None,
        text: None,
        error: Some(err.to_string()),
        latency_ms: None,
    };
    let _ = app.emit_to(
        "answer",
        "hud:answer-delta",
        SessionDeltaEvent {
            session_id,
            delta: &delta,
        },
    );
}

struct StreamDispatchRequest {
    session_id: String,
    request_id: String,
    preview_prompt: String,
    prompt: String,
    source: String,
    ocr_elapsed_ms: Option<u64>,
    image_jpeg: Option<Vec<u8>>,
    kb_query: Option<String>,
    allow_long: bool,
}

fn looks_like_coding_prompt(text: &str) -> bool {
    let low = text.to_lowercase();
    const SIGNALS: &[&str] = &[
        "手撕",
        "手写",
        "算法题",
        "编程题",
        "代码题",
        "力扣",
        "leetcode",
        "写一段代码",
        "写段代码",
        "写一下代码",
        "写代码",
        "写一个函数",
        "写个函数",
        "写个sql",
        "写条sql",
        "写sql",
        "sql语句",
        "反转链表",
        "快速排序",
        "快排",
        "二分查找",
        "冒泡排序",
        "单例模式代码",
        "极简代码",
    ];
    SIGNALS.iter().any(|s| low.contains(s))
}

async fn dispatch_answer_prompt(
    app: &AppHandle,
    state: &State<'_, AppState>,
    req: StreamDispatchRequest,
) -> Result<(), String> {
    let start_panic_gen = state.panic_generation.load(Ordering::Acquire);
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let profile = state
        .profile
        .lock()
        .map_err(|_| "profile lock poisoned".to_string())?
        .clone();

    let history_for_session = if let Ok(mut chats) = state.chats.lock() {
        let hist = chats.history_messages_for(&req.session_id);
        chats.upsert_entry_init(
            &req.session_id,
            StoredAnswerEntry {
                id: req.request_id.clone(),
                prompt: req.preview_prompt.clone(),
                source: req.source.clone(),
                skill_id: settings.active_skill.clone(),
                provider: None,
                model: None,
                latency_ms: None,
                ocr_elapsed_ms: req.ocr_elapsed_ms,
                content: String::new(),
                streaming: true,
                error: None,
                created_at: now_ms(),
            },
        );
        let _ = app.emit("hud:chats-updated", &*chats);
        hist
    } else {
        state.pipeline.snapshot_history()
    };

    if state.panic_generation.load(Ordering::Acquire) != start_panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }
    state
        .coordinator
        .open_answer_deck(app, settings.window_gap_px)?;

    let kb_query_text = req
        .kb_query
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .unwrap_or(&req.preview_prompt);
    let kb_hits: Vec<KbSearchHit> = if settings.kb_enabled {
        state
            .kb
            .lock()
            .map(|kb| kb.search(kb_query_text, 3, 3.0))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let is_coding =
        looks_like_coding_prompt(kb_query_text) || looks_like_coding_prompt(&req.prompt);
    let allow_verbatim = settings.kb_enabled
        && req.image_jpeg.is_none()
        && !is_coding
        && settings.answer_style != "flashcard"
        && matches!(req.source.as_str(), "voice" | "chat")
        && req.prompt.trim() == req.preview_prompt.trim();

    let verbatim_hit = if allow_verbatim {
        state
            .kb
            .lock()
            .ok()
            .and_then(|kb| kb.match_verbatim_exact(kb_query_text))
    } else {
        None
    };

    if let Some((hit, body)) = verbatim_hit {
        let mut display_hits = vec![hit.clone()];
        for h in kb_hits {
            if h.id != hit.id && display_hits.len() < 3 {
                display_hits.push(h);
            }
        }
        let mut init_payload = serde_json::json!({
            "sessionId": req.session_id,
            "requestId": req.request_id,
            "prompt": req.preview_prompt,
            "source": req.source,
            "skillId": settings.active_skill,
            "kbHits": display_hits,
        });
        if let Some(ms) = req.ocr_elapsed_ms {
            init_payload["ocrElapsedMs"] = serde_json::json!(ms);
        }
        let _ = app.emit_to("answer", "hud:answer-init", init_payload);

        let provider = Some("local_kb".to_string());
        let model = Some("⚡ 原题直出".to_string());
        let latency = Some(1u64);
        for (kind, text) in [
            ("start", None),
            ("chunk", Some(body.clone())),
            ("done", None),
        ] {
            let delta = StreamDelta {
                request_id: req.request_id.clone(),
                kind,
                provider: provider.clone(),
                model: model.clone(),
                text,
                error: None,
                latency_ms: latency,
            };
            let _ = app.emit_to(
                "answer",
                "hud:answer-delta",
                SessionDeltaEvent {
                    session_id: &req.session_id,
                    delta: &delta,
                },
            );
        }

        if let Ok(mut chats) = state.chats.lock() {
            chats.finalize_entry(
                &req.session_id,
                &req.request_id,
                provider,
                model,
                latency,
                Some(body),
                None,
            );
            let _ = save_chats(app, &chats);
            sync_active_chat_history(state, &chats);
            let _ = app.emit("hud:chats-updated", &*chats);
        }
        info!(card_id = %hit.id, title = %hit.title, "verbatim KB direct answer emitted (0ms)");
        return Ok(());
    }

    let mut effective_prompt = req.prompt;
    if !kb_hits.is_empty() {
        effective_prompt.push_str(&KnowledgeBase::format_for_llm_prompt(&kb_hits));
    }
    if is_coding {
        effective_prompt.push_str(
            "\n\n【手撕代码模式】请跳过口语字数限制，直接按两块输出：\n### 先开口\n1 句口语说清核心数据结构、算法思路与时间/空间复杂度。\n### 极简代码\n给出面试现场可直接手写运行的核心代码（用 ``` 代码块，仅在最关键行加简短注释，末尾补 2 个常见边界用例，不要写防追问）。",
        );
    } else if !req.allow_long && settings.answer_style == "flashcard" {
        effective_prompt.push_str(
            "\n\n【防扫眼闪卡模式】总字数严格控制在 110 字以内，防眼球左右扫动：\n### 先开口\n1 句极短自然口语结论（≤22字）。\n### 核心要点\n- 严格 3~4 条超短锚点（每条 8~16 字，**加粗核心词** + 极短因果短语，一眼扫完就能脱稿）。\n不要写防追问。",
        );
    }

    let mut init_payload = serde_json::json!({
        "sessionId": req.session_id,
        "requestId": req.request_id,
        "prompt": req.preview_prompt,
        "source": req.source,
        "skillId": settings.active_skill,
    });
    if let Some(ms) = req.ocr_elapsed_ms {
        init_payload["ocrElapsedMs"] = serde_json::json!(ms);
    }
    if !kb_hits.is_empty() {
        init_payload["kbHits"] = serde_json::json!(kb_hits);
    }
    let _ = app.emit_to("answer", "hud:answer-init", init_payload);

    let target_session_id = req.session_id.clone();
    let request_id_copy = req.request_id.clone();
    let streamed_chars = Arc::new(AtomicUsize::new(0));
    let superseded = Arc::new(AtomicBool::new(false));
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
    if let Ok(mut streams) = state.active_streams.lock() {
        streams.insert(
            request_id_copy.clone(),
            ActiveStreamHandle {
                session_id: target_session_id.clone(),
                streamed_chars: Arc::clone(&streamed_chars),
                superseded: Arc::clone(&superseded),
                cancel_tx: Some(cancel_tx),
            },
        );
    }
    let active_stream_guard = ActiveStreamGuard {
        map: &state.active_streams,
        request_id: request_id_copy.clone(),
    };

    let mut last_provider: Option<String> = None;
    let mut last_model: Option<String> = None;
    let mut last_latency: Option<u64> = None;
    let mut last_error: Option<String> = None;

    let stream_fut = state.pipeline.run_prompt_with_stream(
        app,
        &settings,
        &profile,
        PromptRunInput {
            request_id: req.request_id,
            prompt: effective_prompt,
            image_jpeg: req.image_jpeg,
            history_override: Some(history_for_session),
        },
        |delta| {
            if app
                .state::<AppState>()
                .panic_generation
                .load(Ordering::Acquire)
                != start_panic_gen
                || superseded.load(Ordering::Acquire)
            {
                return;
            }
            if delta.kind == "chunk"
                && let Some(text) = &delta.text
            {
                streamed_chars.fetch_add(text.chars().count(), Ordering::AcqRel);
            }
            if delta.provider.is_some() {
                last_provider = delta.provider.clone();
            }
            if delta.model.is_some() {
                last_model = delta.model.clone();
            }
            if delta.latency_ms.is_some() {
                last_latency = delta.latency_ms;
            }
            if let Some(err) = &delta.error {
                last_error = Some(err.clone());
            }
            let _ = app.emit_to(
                "answer",
                "hud:answer-delta",
                SessionDeltaEvent {
                    session_id: &target_session_id,
                    delta: &delta,
                },
            );
        },
    );

    let stream_res = tokio::select! {
        res = stream_fut => Some(res),
        _ = cancel_rx => None,
    };
    drop(active_stream_guard);

    if superseded.load(Ordering::Acquire) {
        return Ok(());
    }

    if state.panic_generation.load(Ordering::Acquire) != start_panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let Some(stream_res) = stream_res else {
        return Ok(());
    };

    let (final_content, final_error) = match &stream_res {
        Ok(answer) => (Some(answer.clone()), None),
        Err(err) => (None, last_error.or_else(|| Some(err.clone()))),
    };

    if let Ok(mut chats) = state.chats.lock() {
        chats.finalize_entry(
            &target_session_id,
            &request_id_copy,
            last_provider,
            last_model,
            last_latency,
            final_content,
            final_error,
        );
        let _ = save_chats(app, &chats);
        sync_active_chat_history(state, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }

    stream_res.map(|_| ())
}

#[tauri::command]
async fn capture_and_solve(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    rect: Option<CaptureRect>,
    custom_prompt: Option<String>,
    skip_if_unchanged: bool,
) -> Result<CaptureSummary, String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?
        .clone();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let (scale, origin_override) = if rect.is_some() {
        app.get_webview_window("snipper")
            .map(|w| {
                let s = w.scale_factor().unwrap_or(1.0);
                let pos = w.outer_position().ok().map(|p| (p.x, p.y));
                (s, pos)
            })
            .unwrap_or_else(|| {
                let s = app
                    .get_webview_window("pill")
                    .and_then(|w| w.scale_factor().ok())
                    .unwrap_or(1.0);
                (s, None)
            })
    } else {
        let s = app
            .get_webview_window("pill")
            .and_then(|w| w.scale_factor().ok())
            .unwrap_or(1.0);
        (s, None)
    };

    let panic_gen = state.panic_generation.load(Ordering::Acquire);
    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();

    let source_kind = if rect.is_some() { "snip" } else { "screen" };
    if !skip_if_unchanged {
        let initial_preview = if rect.is_some() {
            "Capturing selected region and analyzing..."
        } else {
            "Capturing screen and analyzing..."
        };
        emit_loading_answer_card(
            &app,
            &state,
            &settings,
            &target_session_id,
            &request_id,
            source_kind,
            initial_preview,
        );
    }

    let pipeline = Arc::clone(&state.pipeline);
    let settings_for_cap = settings.clone();
    let capture_res = tokio::task::spawn_blocking(move || {
        pipeline.capture_screen_for_solve(
            scale,
            rect,
            origin_override,
            &settings_for_cap,
            skip_if_unchanged,
        )
    })
    .await
    .map_err(|e| format!("capture worker panicked: {e}"))
    .and_then(|r| r);

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let (summary, base_prompt, jpeg) = match capture_res {
        Ok(val) => val,
        Err(err) => {
            error!(source = source_kind, error = %err, "screen capture/OCR failed");
            if !skip_if_unchanged {
                emit_answer_error_delta(&app, &state, &target_session_id, &request_id, &err);
            }
            return Err(err);
        }
    };

    if summary.skipped_unchanged {
        return Ok(summary);
    }

    let final_prompt = match custom_prompt.filter(|p| !p.trim().is_empty()) {
        Some(custom) => format!("{custom}\n\n{base_prompt}"),
        None => base_prompt,
    };

    if let Err(err) = dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id: request_id.clone(),
            preview_prompt: summary.ocr_preview.clone(),
            prompt: final_prompt,
            source: source_kind.to_string(),
            ocr_elapsed_ms: summary.ocr_elapsed_ms,
            image_jpeg: jpeg,
            kb_query: None,
            allow_long: false,
        },
    )
    .await
    {
        error!(source = source_kind, error = %err, "AI solve dispatch failed");
        return Err(err);
    }

    Ok(summary)
}

#[tauri::command]
fn try_supersede_early_stream(
    app: AppHandle,
    state: State<AppState>,
    request_id: String,
    max_chars: Option<usize>,
) -> bool {
    let limit = max_chars.unwrap_or(30);
    let cancelled_session = {
        let Ok(mut streams) = state.active_streams.lock() else {
            return false;
        };
        let can_supersede = streams
            .get(&request_id)
            .is_some_and(|h| h.streamed_chars.load(Ordering::Acquire) < limit);
        if !can_supersede {
            return false;
        }
        streams.remove(&request_id).map(|mut handle| {
            handle.superseded.store(true, Ordering::Release);
            if let Some(tx) = handle.cancel_tx.take() {
                let _ = tx.send(());
            }
            handle.session_id
        })
    };

    let Some(session_id) = cancelled_session else {
        return false;
    };

    let _ = app.emit_to(
        "answer",
        "hud:answer-superseded",
        serde_json::json!({
            "sessionId": session_id,
            "requestId": request_id,
        }),
    );

    if let Ok(mut chats) = state.chats.lock()
        && chats.remove_entry(&session_id, &request_id)
    {
        let _ = save_chats(&app, &chats);
        sync_active_chat_history(&state, &chats);
        let _ = app.emit("hud:chats-updated", &*chats);
    }
    info!(request_id = %request_id, max_chars = limit, "superseded early in-flight AI stream");
    true
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn ask_ai_prompt(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    prompt: String,
    source: Option<String>,
    display_prompt: Option<String>,
    kb_query: Option<String>,
    allow_long: Option<bool>,
) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();
    let preview = display_prompt
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| prompt.clone());
    dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id,
            preview_prompt: preview,
            prompt,
            source: source.unwrap_or_else(|| "chat".to_string()),
            ocr_elapsed_ms: None,
            image_jpeg: None,
            kb_query,
            allow_long: allow_long.unwrap_or(false),
        },
    )
    .await
}

#[tauri::command]
async fn solve_dropped_file(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    path: String,
) -> Result<(), String> {
    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
        return Err(err);
    }
    let panic_gen = state.panic_generation.load(Ordering::Acquire);
    let target_session_id = state
        .chats
        .lock()
        .map(|c| c.active_session_id.clone())
        .unwrap_or_default();
    emit_loading_answer_card(
        &app,
        &state,
        &settings,
        &target_session_id,
        &request_id,
        "screen",
        "Reading dropped file...",
    );
    let pipeline = Arc::clone(&state.pipeline);
    let drop_path = PathBuf::from(path);
    let prepared = tokio::task::spawn_blocking(move || {
        pipeline.prepare_dropped_file_for_solve(&drop_path, &settings)
    })
    .await
    .map_err(|e| format!("drop worker panicked: {e}"))
    .and_then(|r| r);

    if state.panic_generation.load(Ordering::Acquire) != panic_gen {
        return Err("Cancelled by panic wipe".to_string());
    }

    let prepared = match prepared {
        Ok(p) => p,
        Err(err) => {
            error!(error = %err, "dropped file solve failed");
            emit_answer_error_delta(&app, &state, &target_session_id, &request_id, &err);
            return Err(err);
        }
    };

    dispatch_answer_prompt(
        &app,
        &state,
        StreamDispatchRequest {
            session_id: target_session_id,
            request_id,
            preview_prompt: prepared.preview,
            prompt: prepared.prompt,
            source: "screen".to_string(),
            ocr_elapsed_ms: prepared.ocr_elapsed_ms,
            image_jpeg: prepared.image_jpeg,
            kb_query: None,
            allow_long: true,
        },
    )
    .await
}

#[tauri::command]
fn read_dropped_text(path: String) -> Result<String, String> {
    read_dropped_text_file(&PathBuf::from(path))
}

#[tauri::command]
fn list_whisper_models(state: State<AppState>) -> Vec<WhisperModelSpec> {
    state.pipeline.whisper.list_models()
}

#[tauri::command]
async fn download_whisper_model(
    app: AppHandle,
    state: State<'_, AppState>,
    model_id: WhisperModelId,
    on_progress: Channel<ModelDownloadProgress>,
) -> Result<String, String> {
    if state
        .active_download
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Another Whisper model download is already in progress.".to_string());
    }
    let _download_guard = ActiveFlagGuard(&state.active_download);

    let vad_dest = state.pipeline.models_dir.join("ggml-silero-v5.1.2.bin");
    if !vad_dest.is_file() {
        let _ = download_file_atomic(
            &state.pipeline.download_client,
            SILERO_VAD_MODEL_URL,
            &vad_dest,
            |_, _| {},
        )
        .await;
    }

    info!(?model_id, "starting whisper model download");
    let path = state
        .pipeline
        .whisper
        .download_model(
            &state.pipeline.download_client,
            model_id,
            &state.download_control,
            |prog| {
                let _ = on_progress.send(prog);
            },
        )
        .await?;
    info!(?model_id, path = %path.display(), "whisper model download complete");
    let _ = app.emit(
        "hud:whisper-models-updated",
        state.pipeline.whisper.list_models(),
    );
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn pause_whisper_download(state: State<AppState>) {
    state.download_control.pause();
    info!("whisper model download paused");
}

#[tauri::command]
fn resume_whisper_download(state: State<AppState>) {
    state.download_control.resume();
    info!("whisper model download resumed");
}

#[tauri::command]
fn cancel_whisper_download(state: State<AppState>) {
    state.download_control.cancel();
    info!("whisper model download cancelled");
}

#[tauri::command]
async fn verify_provider_key(
    state: State<'_, AppState>,
    provider: LlmProviderId,
    api_key: Option<String>,
    base_url: Option<String>,
) -> Result<String, String> {
    let provider_str = match provider {
        LlmProviderId::Gemini => "gemini",
        LlmProviderId::Groq => "groq",
        LlmProviderId::Openrouter => "openrouter",
        LlmProviderId::Openai => "openai",
        LlmProviderId::Anthropic => "anthropic",
        LlmProviderId::Ollama => "ollama",
        LlmProviderId::Custom => "custom",
    };
    let effective_key = api_key
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| secrets::load_api_key(provider_str))
        .unwrap_or_default();

    verify_provider_api_key(
        &state.pipeline.http_client,
        provider,
        base_url.as_deref(),
        &effective_key,
    )
    .await
}

#[tauri::command]
fn get_app_logs() -> Vec<LogEntry> {
    logger::list_entries()
}

#[tauri::command]
fn clear_app_logs() {
    logger::clear_entries();
}

#[tauri::command]
fn log_frontend_event(level: String, source: String, message: String) {
    logger::record(&level, &source, &message);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err("Only http/https URLs are permitted".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/c", "start", "", trimmed])
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| format!("failed opening browser: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn get_candidate_profile(state: State<AppState>) -> CandidateProfile {
    state.profile.lock().map(|p| p.clone()).unwrap_or_default()
}

#[tauri::command]
fn save_candidate_profile(
    app: AppHandle,
    state: State<AppState>,
    profile: CandidateProfile,
) -> Result<(), String> {
    save_profile(&app, &profile)?;
    if let Ok(mut guard) = state.profile.lock() {
        *guard = profile;
    }
    Ok(())
}

#[tauri::command]
fn save_skill_prompt(app: AppHandle, skill_id: String, markdown: String) -> Result<String, String> {
    let path = save_custom_skill(&app, &skill_id, &markdown)?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TyperStateEvent {
    state: &'static str,
    typed_chars: usize,
    total_chars: usize,
    remaining_secs: Option<u8>,
}

#[tauri::command]
async fn auto_type_text(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let (wpm, trim_indent, delay_secs) = state
        .settings
        .lock()
        .map(|s| (s.typer_wpm, s.typer_trim_indent, s.typer_delay_secs.min(15)))
        .unwrap_or((88, true, 5));

    #[cfg(target_os = "windows")]
    {
        use platform::windows::typer::build_typer_steps;

        let total_chars = build_typer_steps(&text).len();
        if total_chars == 0 {
            return Err("Code snippet is empty — nothing to auto-type.".to_string());
        }
        if state.typer.is_active() {
            return Err("Auto-typer is already active.".to_string());
        }

        let typer = state.typer.clone();
        let app_handle = app.clone();
        let text_for_fallback = text.clone();
        let expected_gen = typer.reset();

        if delay_secs > 0 {
            let mut aborted = false;
            for rem in (1..=delay_secs).rev() {
                let _ = app.emit(
                    "hud:typer-state",
                    TyperStateEvent {
                        state: "countdown",
                        typed_chars: 0,
                        total_chars,
                        remaining_secs: Some(rem),
                    },
                );
                for _ in 0..20 {
                    if typer.current_generation() != expected_gen || typer.is_aborted() {
                        aborted = true;
                        break;
                    }
                    if typer.should_skip_countdown() {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
                if aborted || typer.should_skip_countdown() {
                    break;
                }
            }
            if aborted || typer.current_generation() != expected_gen || typer.is_aborted() {
                typer.finish_if_gen(expected_gen);
                if typer.current_generation() == expected_gen {
                    let _ = app.emit(
                        "hud:typer-state",
                        TyperStateEvent {
                            state: "cancelled",
                            typed_chars: 0,
                            total_chars,
                            remaining_secs: None,
                        },
                    );
                }
                return Err("Auto-typing stopped".to_string());
            }
        }

        let res = tokio::task::spawn_blocking(move || {
            let mut last_state = "";
            let mut last_emit_chars = 0usize;
            typer.type_armed_with_gen(
                &text,
                &TyperOptions {
                    wpm,
                    trim_auto_indent: trim_indent,
                },
                expected_gen,
                |state_str, typed_chars, total_chars| {
                    // Emit on every state transition and periodically during typing to keep UI snappy.
                    if state_str != last_state
                        || typed_chars == total_chars
                        || typed_chars.saturating_sub(last_emit_chars) >= 8
                    {
                        last_state = state_str;
                        last_emit_chars = typed_chars;
                        let _ = app_handle.emit(
                            "hud:typer-state",
                            TyperStateEvent {
                                state: state_str,
                                typed_chars,
                                total_chars,
                                remaining_secs: None,
                            },
                        );
                    }
                },
            )
        })
        .await
        .map_err(|e| format!("typer task error: {e}"))?;

        if let Err(err) = res {
            return handle_typer_result(&app, err, &text_for_fallback);
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, text, wpm, trim_indent, delay_secs);
        Err("Auto-typer implemented for Windows in Milestone 1".to_string())
    }
}

#[cfg(target_os = "windows")]
fn handle_typer_result(app: &AppHandle, err: String, fallback_text: &str) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    if err.contains("Administrator") {
        let _ = app.clipboard().write_text(fallback_text);
        return Err(
            "Target window is running as Administrator (Windows UIPI blocks typing from standard apps). Snippet copied to clipboard — press Ctrl+V to paste, or run @OpenCluely V2 as Administrator."
                .to_string(),
        );
    }
    Err(err)
}

#[tauri::command]
async fn start_tap_type(
    app: AppHandle,
    state: State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let trim_indent = state
        .settings
        .lock()
        .map(|s| s.typer_trim_indent)
        .unwrap_or(true);

    #[cfg(target_os = "windows")]
    {
        use platform::windows::typer::build_typer_steps;
        if build_typer_steps(&text).is_empty() {
            return Err("Code snippet is empty — nothing to tap-type.".to_string());
        }
        if state.typer.is_active() {
            state.typer.cancel();
        }
        let typer = state.typer.clone();
        let app_handle = app.clone();
        let text_for_fallback = text.clone();
        let res = tokio::task::spawn_blocking(move || {
            typer.run_tap_session(&text, trim_indent, |state_str, typed_chars, total_chars| {
                let _ = app_handle.emit(
                    "hud:typer-state",
                    TyperStateEvent {
                        state: state_str,
                        typed_chars,
                        total_chars,
                        remaining_secs: None,
                    },
                );
            })
        })
        .await
        .map_err(|e| format!("tap-typer task error: {e}"))?;

        if let Err(err) = res {
            return handle_typer_result(&app, err, &text_for_fallback);
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app, text, trim_indent);
        Err("Tap-to-Type implemented for Windows only".to_string())
    }
}

#[tauri::command]
fn pause_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(target_os = "windows")]
    {
        state.typer.pause();
        if state.typer.is_active() {
            let _ = app.emit(
                "hud:typer-state",
                TyperStateEvent {
                    state: "paused",
                    typed_chars: 0,
                    total_chars: 0,
                    remaining_secs: None,
                },
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (app, state);
}

#[tauri::command]
fn resume_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(target_os = "windows")]
    {
        let was_paused = state.typer.is_paused();
        state.typer.skip_countdown();
        state.typer.resume();
        if was_paused && state.typer.is_active() {
            let _ = app.emit(
                "hud:typer-state",
                TyperStateEvent {
                    state: "typing",
                    typed_chars: 0,
                    total_chars: 0,
                    remaining_secs: None,
                },
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (app, state);
}

#[tauri::command]
fn cancel_auto_type(app: AppHandle, state: State<AppState>) {
    #[cfg(target_os = "windows")]
    {
        state.typer.cancel();
        let _ = app.emit(
            "hud:typer-state",
            TyperStateEvent {
                state: "cancelled",
                typed_chars: 0,
                total_chars: 0,
                remaining_secs: None,
            },
        );
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (app, state);
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<AppState>) {
    let _ = state.pipeline.stop_listening();
    app.exit(0);
}

#[tauri::command]
fn get_update_state(state: State<AppState>) -> AppUpdateState {
    state.updater.snapshot()
}

#[tauri::command]
async fn check_for_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppUpdateState, String> {
    Ok(state.updater.check_for_update(&app, false).await)
}

#[tauri::command]
async fn install_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppUpdateState, String> {
    let pipeline = Arc::clone(&state.pipeline);
    state
        .updater
        .install_update(&app, move || {
            let _ = pipeline.stop_listening();
        })
        .await
}

#[tauri::command]
fn cancel_app_update(app: AppHandle, state: State<AppState>) -> AppUpdateState {
    state.updater.cancel_download(&app)
}

fn register_global_shortcuts(app: &AppHandle) {
    let gs = app.global_shortcut();
    let specs: &[(&str, &str)] = &[
        ("CommandOrControl+Shift+V", "visibility"),
        ("CommandOrControl+Alt+Q", "panic"),
        ("Alt+A", "click_through"),
        ("CommandOrControl+Shift+S", "snap"),
        ("CommandOrControl+Shift+A", "snip"),
        ("Alt+R", "mic_toggle"),
        ("Alt+T", "webcam_snap"),
        ("Alt+Space", "solve_now"),
        ("Alt+1", "followup_1"),
        ("Alt+2", "followup_2"),
        ("Alt+3", "followup_3"),
        ("Alt+4", "followup_4"),
        ("Alt+Up", "scroll_up"),
        ("Alt+Down", "scroll_down"),
        ("CommandOrControl+Shift+C", "chat_focus"),
        ("CommandOrControl+Comma", "settings"),
    ];

    for (accelerator, action) in specs {
        let action_name = (*action).to_string();
        if let Err(err) = gs.on_shortcut(*accelerator, move |app_handle, _shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let state = app_handle.state::<AppState>();
            match action_name.as_str() {
                "visibility" => {
                    let stealth = state
                        .settings
                        .lock()
                        .map(|s| s.stealth.clone())
                        .unwrap_or_default();
                    let _ = state
                        .coordinator
                        .toggle_all_visibility(app_handle, &stealth);
                }
                "panic" => {
                    let _ = execute_panic_wipe(app_handle, &state);
                }
                "click_through" => {
                    if let Ok(mut settings) = state.settings.lock() {
                        settings.stealth.click_through = !settings.stealth.click_through;
                        let clone = settings.clone();
                        drop(settings);
                        let _ = save_settings(app_handle, &clone);
                        let _ = state
                            .coordinator
                            .apply_stealth_to_all(app_handle, &clone.stealth);
                        let _ = app_handle.emit("hud:settings-updated", &clone);
                    }
                }
                "snap" => {
                    let _ = app_handle.emit("hud:shortcut-snap", ());
                }
                "snip" => {
                    let settings = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
                    if let Some(err) = ai_routes_readiness_error(&settings.routes) {
                        let _ = app_handle.emit_to("pill", "hud:feature-error", &err);
                    } else {
                        let _ = state
                            .coordinator
                            .open_snipper(app_handle, &settings.stealth);
                        let _ = app_handle.emit("hud:shortcut-snip", ());
                    }
                }
                "mic_toggle" => {
                    let _ = app_handle.emit("hud:shortcut-mic", ());
                }
                "webcam_snap" => {
                    if let Ok(snapped) = state.coordinator.snap_answer_to_webcam(app_handle) {
                        let _ = app_handle.emit("hud:shortcut-webcam-snap", snapped);
                    }
                }
                "solve_now" => {
                    let _ = app_handle.emit("hud:shortcut-solve-now", ());
                }
                "followup_1" => {
                    let _ = app_handle.emit("hud:shortcut-followup", 1u8);
                }
                "followup_2" => {
                    let _ = app_handle.emit("hud:shortcut-followup", 2u8);
                }
                "followup_3" => {
                    let _ = app_handle.emit("hud:shortcut-followup", 3u8);
                }
                "followup_4" => {
                    let _ = app_handle.emit("hud:shortcut-followup", 4u8);
                }
                "scroll_up" => {
                    let _ = app_handle.emit_to("answer", "hud:shortcut-scroll", "up");
                }
                "scroll_down" => {
                    let _ = app_handle.emit_to("answer", "hud:shortcut-scroll", "down");
                }
                "chat_focus" => {
                    let gap = state.settings.lock().map(|s| s.window_gap_px).unwrap_or(10);
                    let _ = state.coordinator.open_answer_deck(app_handle, gap);
                    let _ = app_handle.emit("hud:focus-followup", ());
                }
                "settings" => {
                    let _ = toggle_settings_surface(app_handle, &state, None);
                }
                _ => {}
            }
        }) {
            warn!(shortcut = %accelerator, error = %err, "failed registering global shortcut");
            if *action == "settings" {
                SETTINGS_HOTKEY_REGISTERED.store(false, Ordering::Release);
            }
        } else if *action == "settings" {
            SETTINGS_HOTKEY_REGISTERED.store(true, Ordering::Release);
        }
    }
}

pub fn run() {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "opencluely=info".into());
    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .with(logger::CaptureLogLayer)
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(state) = app.try_state::<AppState>() {
                let stealth = state
                    .settings
                    .lock()
                    .map(|s| s.stealth.clone())
                    .unwrap_or_default();
                let restored = state
                    .coordinator
                    .ensure_hud_visible_on_relaunch(app, &stealth)
                    .unwrap_or(false);
                if restored {
                    info!("second instance suppressed; restored hidden HUD cleanly");
                    return;
                }
            }
            info!("second instance suppressed cleanly without stealing focus");
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let loaded = load_settings(app.handle());
            let profile = load_profile(app.handle());
            let chats = load_chats(app.handle());
            let mut kb = KnowledgeBase::load_or_seed(app.handle());
            let mock = MockStore::load_or_seed(app.handle());
            kb.set_runtime_references(
                bank_to_reference_cards(&mock.bank),
                practice_to_reference_cards(&mock.practice_history),
            );
            let local_data = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("OpenCluely"));
            logger::init_log_file(local_data.join("logs").join("opencluely.log"));
            let models_dir = local_data.join("models");

            let coordinator = WindowCoordinator::default();
            if let Err(err) = coordinator.initialize_hud(app.handle(), &loaded) {
                warn!(error = %err, "HUD initialization warning");
            }

            let pipeline = Arc::new(PipelineRuntime::new(models_dir));
            pipeline.set_history(chats.active_history_messages());
            app.manage(AppState {
                settings: Mutex::new(loaded),
                profile: Mutex::new(profile),
                chats: Mutex::new(chats),
                kb: Mutex::new(kb),
                mock: Mutex::new(mock),
                mock_active: AtomicBool::new(false),
                tts_pid: AtomicU32::new(0),
                github_stats_cache: Mutex::new(None),
                coordinator,
                pipeline,
                download_control: DownloadControl::default(),
                active_download: AtomicBool::new(false),
                panic_generation: AtomicU64::new(0),
                active_streams: Mutex::new(HashMap::new()),
                updater: UpdaterRuntime::new(env!("CARGO_PKG_VERSION")),
                #[cfg(target_os = "windows")]
                typer: WindowsKeyTyper::default(),
            });
            register_global_shortcuts(app.handle());
            let startup_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(220)).await;
                let st = startup_handle.state::<AppState>();
                let current = st.settings.lock().map(|s| s.clone()).unwrap_or_default();
                st.coordinator
                    .ensure_startup_surfaces(&startup_handle, &current);

                tokio::time::sleep(std::time::Duration::from_millis(1600)).await;
                spawn_llm_warmup(st.pipeline.http_client.clone(), &current);
                let _ = st.updater.check_for_update(&startup_handle, true).await;
            });
            info!("@OpenCluely V2 HUD & Native Core active");
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let label = window.label();
                if matches!(label, "settings" | "answer" | "snipper" | "onboarding") {
                    api.prevent_close();
                    let app = window.app_handle();
                    let state = app.state::<AppState>();
                    if label == "settings" {
                        stop_native_tts_inner(&state);
                        state.mock_active.store(false, Ordering::Release);
                        let _ = app.emit("hud:mock-active", false);
                    }
                    let stealth = state
                        .settings
                        .lock()
                        .map(|s| s.stealth.clone())
                        .unwrap_or_default();
                    let _ = state
                        .coordinator
                        .set_window_visible(app, label, false, false, &stealth);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            get_github_repo_stats,
            update_settings,
            reset_settings_to_defaults,
            restart_onboarding,
            set_provider_api_key,
            toggle_hud_visibility,
            panic_wipe_hud,
            toggle_click_through,
            set_pill_popover,
            set_pill_banner,
            open_answer_deck,
            close_answer_deck,
            snap_answer_to_webcam,
            list_kb_cards,
            upsert_kb_card,
            delete_kb_card,
            import_kb_markdown,
            reset_kb_presets,
            search_kb_preview,
            warmup_ai_connection,
            get_mock_state,
            set_mock_mode_active,
            start_mock_mic_listening,
            start_mock_loopback_test,
            speak_mock_question,
            stop_mock_speech,
            save_mock_practice,
            delete_mock_practice,
            grade_mock_answer,
            generate_mock_followup,
            open_snipper,
            close_snipper,
            toggle_settings_window,
            is_settings_shortcut_registered,
            set_input_focus_unlock,
            begin_window_drag,
            complete_onboarding,
            start_listening,
            stop_listening,
            create_chat_session,
            select_chat_session,
            delete_chat_session,
            clear_session_history,
            capture_and_solve,
            try_supersede_early_stream,
            ask_ai_prompt,
            solve_dropped_file,
            read_dropped_text,
            list_whisper_models,
            download_whisper_model,
            pause_whisper_download,
            resume_whisper_download,
            cancel_whisper_download,
            verify_provider_key,
            get_app_logs,
            clear_app_logs,
            log_frontend_event,
            open_external_url,
            get_candidate_profile,
            save_candidate_profile,
            save_skill_prompt,
            auto_type_text,
            start_tap_type,
            pause_auto_type,
            resume_auto_type,
            cancel_auto_type,
            quit_app,
            get_update_state,
            check_for_update,
            install_app_update,
            cancel_app_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenCluely");
}
