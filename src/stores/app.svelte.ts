import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview, type DragDropEvent } from '@tauri-apps/api/webview';
import type {
  AnswerInitPayload,
  AppSettings,
  AppUpdateState,
  CandidateProfile,
  CaptureRect,
  ChatSession,
  ChatStorePayload,
  GitHubRepoStats,
  HudVisibilitySnapshot,
  KbCard,
  KbImportResult,
  KbSearchHit,
  KbSnapshot,
  LlmProviderId,
  LogEntry,
  MockFollowUpHint,
  MockGradeResult,
  MockPracticeEntry,
  MockRubricItem,
  MockSnapshot,
  ModelDownloadProgress,
  StealthStatus,
  StreamDelta,
  TranscriptLine,
  TyperStatusPayload,
  WhisperModelId,
  WhisperModelSpec,
} from '../lib/types';

export interface AppBootstrapPayload {
  os: string;
  settings: AppSettings;
  stealth: StealthStatus;
  visibility: HudVisibilitySnapshot;
  apiKeysConfigured: Record<string, boolean>;
  chats?: ChatSession[];
  activeChatId?: string;
}

export const defaultSettings: AppSettings = {
  codingLanguage: 'cpp',
  activeSkill: 'dsa',
  audioSourceMode: 'dual',
  sttEngine: 'local_whisper',
  whisperModel: 'small.q5_0',
  whisperLanguage: 'zh',
  sttBaseUrl: 'https://api.siliconflow.cn/v1/audio/transcriptions',
  sttModel: 'FunAudioLLM/SenseVoiceSmall',
  autoVoiceAnswer: true,
  answerStyle: 'compact',
  kbEnabled: true,
  vadSilenceMs: 1200,
  ocrPreferTextFastPath: true,
  liveWatchEnabled: false,
  liveWatchIntervalMs: 2500,
  stealth: {
    excludeFromCapture: true,
    nonActivating: true,
    opaqueMode: false,
    clickThrough: false,
    lockCursor: true,
    opacity: 0.94,
  },
  windowGapPx: 10,
  routes: [
    { provider: 'gemini', model: 'gemini-2.5-flash', enabled: true },
    { provider: 'groq', model: 'openai/gpt-oss-120b', enabled: false },
    { provider: 'openrouter', model: 'openrouter/auto', enabled: false },
    { provider: 'openai', model: 'gpt-4.1-mini', enabled: false },
    { provider: 'anthropic', model: 'claude-sonnet-4-20250514', enabled: false },
    {
      provider: 'ollama',
      model: 'qwen2.5-coder:7b',
      baseUrl: 'http://127.0.0.1:11434',
      enabled: false,
    },
    {
      provider: 'custom',
      model: 'llama-3.3-70b-instruct',
      baseUrl: 'https://api.example.com/v1',
      enabled: false,
    },
  ],
  typerWpm: 88,
  typerTrimIndent: true,
  typerDelaySecs: 5,
  typerTapEnabled: false,
  onboardingCompleted: false,
};

export function createHudClient() {
  return {
    async bootstrap(): Promise<AppBootstrapPayload> {
      return invoke<AppBootstrapPayload>('get_app_state');
    },
    async getGitHubStats(): Promise<GitHubRepoStats> {
      return invoke<GitHubRepoStats>('get_github_repo_stats');
    },
    async updateSettings(next: AppSettings): Promise<StealthStatus> {
      return invoke<StealthStatus>('update_settings', { next });
    },
    async resetSettingsToDefaults(): Promise<AppBootstrapPayload> {
      return invoke<AppBootstrapPayload>('reset_settings_to_defaults');
    },
    async restartOnboarding(): Promise<void> {
      return invoke('restart_onboarding');
    },
    async setProviderApiKey(provider: string, apiKey: string): Promise<Record<string, boolean>> {
      return invoke<Record<string, boolean>>('set_provider_api_key', { provider, apiKey });
    },
    async setPillPopover(expanded: boolean): Promise<void> {
      return invoke('set_pill_popover', { expanded });
    },
    async setPillBanner(open: boolean): Promise<void> {
      return invoke('set_pill_banner', { open });
    },
    async openAnswerDeck(): Promise<void> {
      return invoke('open_answer_deck');
    },
    async closeAnswerDeck(): Promise<void> {
      return invoke('close_answer_deck');
    },
    async snapAnswerToWebcam(): Promise<boolean> {
      return invoke<boolean>('snap_answer_to_webcam');
    },
    async listKbCards(): Promise<KbSnapshot> {
      return invoke<KbSnapshot>('list_kb_cards');
    },
    async upsertKbCard(card: KbCard): Promise<KbSnapshot> {
      return invoke<KbSnapshot>('upsert_kb_card', { card });
    },
    async deleteKbCard(id: string): Promise<KbSnapshot> {
      return invoke<KbSnapshot>('delete_kb_card', { id });
    },
    async importKbMarkdown(markdown: string, category?: string): Promise<KbImportResult> {
      return invoke<KbImportResult>('import_kb_markdown', {
        markdown,
        category: category ?? null,
      });
    },
    async resetKbPresets(): Promise<KbSnapshot> {
      return invoke<KbSnapshot>('reset_kb_presets');
    },
    async searchKbPreview(query: string, topK = 2): Promise<KbSearchHit[]> {
      return invoke<KbSearchHit[]>('search_kb_preview', { query, topK });
    },
    async warmupAiConnection(): Promise<void> {
      return invoke('warmup_ai_connection');
    },
    async getMockState(): Promise<MockSnapshot> {
      return invoke<MockSnapshot>('get_mock_state');
    },
    async setMockModeActive(active: boolean): Promise<void> {
      return invoke('set_mock_mode_active', { active });
    },
    async startMockMicListening(): Promise<void> {
      return invoke('start_mock_mic_listening');
    },
    async startMockLoopbackTest(): Promise<void> {
      return invoke('start_mock_loopback_test');
    },
    async speakMockQuestion(text: string, rate = 1.0): Promise<void> {
      return invoke('speak_mock_question', { text, rate });
    },
    async stopMockSpeech(): Promise<void> {
      return invoke('stop_mock_speech');
    },
    async saveMockPractice(entry: MockPracticeEntry): Promise<MockSnapshot> {
      return invoke<MockSnapshot>('save_mock_practice', { entry });
    },
    async deleteMockPractice(id: string): Promise<MockSnapshot> {
      return invoke<MockSnapshot>('delete_mock_practice', { id });
    },
    async gradeMockAnswer(params: {
      requestId: string;
      question: string;
      rubric: MockRubricItem[];
      avoid: string[];
      referenceAnswer: string;
      userAnswer: string;
      spokenSeconds: number;
      followUpDepth?: number;
      attempts?: number;
    }): Promise<MockGradeResult> {
      return invoke<MockGradeResult>('grade_mock_answer', {
        requestId: params.requestId,
        question: params.question,
        rubric: params.rubric,
        avoid: params.avoid,
        referenceAnswer: params.referenceAnswer,
        userAnswer: params.userAnswer,
        spokenSeconds: params.spokenSeconds,
        followUpDepth: params.followUpDepth ?? 0,
        attempts: params.attempts ?? 1,
      });
    },
    async generateMockFollowup(params: {
      requestId: string;
      question: string;
      userAnswer: string;
      followUpHints: MockFollowUpHint[];
      pressure: boolean;
    }): Promise<string> {
      return invoke<string>('generate_mock_followup', {
        requestId: params.requestId,
        question: params.question,
        userAnswer: params.userAnswer,
        followUpHints: params.followUpHints,
        pressure: params.pressure,
      });
    },
    async openSnipper(): Promise<void> {
      return invoke('open_snipper');
    },
    async closeSnipper(): Promise<void> {
      return invoke('close_snipper');
    },
    async toggleSettings(open?: boolean, tab?: string): Promise<void> {
      return invoke('toggle_settings_window', {
        open: open ?? null,
        tab: tab ?? null,
      });
    },
    async isSettingsShortcutRegistered(): Promise<boolean> {
      return invoke<boolean>('is_settings_shortcut_registered');
    },
    async toggleClickThrough(): Promise<StealthStatus> {
      return invoke<StealthStatus>('toggle_click_through');
    },
    async toggleVisibility(): Promise<unknown> {
      return invoke('toggle_hud_visibility');
    },
    async panicWipe(): Promise<unknown> {
      return invoke('panic_wipe_hud');
    },
    async setFocusUnlock(windowLabel: string, unlocked: boolean): Promise<StealthStatus> {
      return invoke<StealthStatus>('set_input_focus_unlock', { windowLabel, unlocked });
    },
    async completeOnboarding(next: AppSettings): Promise<void> {
      return invoke('complete_onboarding', { next });
    },
    async startListening(): Promise<void> {
      return invoke('start_listening');
    },
    async stopListening(): Promise<void> {
      return invoke('stop_listening');
    },
    async createChatSession(): Promise<ChatStorePayload> {
      return invoke<ChatStorePayload>('create_chat_session');
    },
    async selectChatSession(sessionId: string): Promise<ChatStorePayload> {
      return invoke<ChatStorePayload>('select_chat_session', { sessionId });
    },
    async deleteChatSession(sessionId: string): Promise<ChatStorePayload> {
      return invoke<ChatStorePayload>('delete_chat_session', { sessionId });
    },
    async clearHistory(): Promise<void> {
      return invoke('clear_session_history');
    },
    async captureAndSolve(
      rect?: CaptureRect,
      customPrompt?: string,
      skipIfUnchanged = false
    ): Promise<unknown> {
      const requestId = crypto.randomUUID();
      return invoke('capture_and_solve', {
        requestId,
        rect: rect ?? null,
        customPrompt: customPrompt ?? null,
        skipIfUnchanged,
      });
    },
    async trySupersedeEarlyStream(requestId: string, maxChars = 30): Promise<boolean> {
      return invoke<boolean>('try_supersede_early_stream', {
        requestId,
        maxChars,
      });
    },
    async askAiPrompt(
      prompt: string,
      source: 'chat' | 'voice' = 'chat',
      requestId?: string,
      options?: { displayPrompt?: string; kbQuery?: string; allowLong?: boolean }
    ): Promise<void> {
      const id = requestId ?? crypto.randomUUID();
      return invoke('ask_ai_prompt', {
        requestId: id,
        prompt,
        source,
        displayPrompt: options?.displayPrompt ?? null,
        kbQuery: options?.kbQuery ?? null,
        allowLong: options?.allowLong ?? false,
      });
    },
    async solveDroppedFile(path: string): Promise<void> {
      const requestId = crypto.randomUUID();
      return invoke('solve_dropped_file', { requestId, path });
    },
    async readDroppedText(path: string): Promise<string> {
      return invoke<string>('read_dropped_text', { path });
    },
    async listWhisperModels(): Promise<WhisperModelSpec[]> {
      return invoke<WhisperModelSpec[]>('list_whisper_models');
    },
    async downloadWhisperModel(
      modelId: WhisperModelId,
      onProgressCb: (prog: ModelDownloadProgress) => void
    ): Promise<string> {
      const onProgress = new Channel<ModelDownloadProgress>();
      onProgress.onmessage = (msg) => onProgressCb(msg);
      return invoke<string>('download_whisper_model', { modelId, onProgress });
    },
    async pauseWhisperDownload(): Promise<void> {
      return invoke('pause_whisper_download');
    },
    async resumeWhisperDownload(): Promise<void> {
      return invoke('resume_whisper_download');
    },
    async cancelWhisperDownload(): Promise<void> {
      return invoke('cancel_whisper_download');
    },
    async verifyProviderKey(
      provider: LlmProviderId,
      apiKey?: string,
      baseUrl?: string
    ): Promise<string> {
      return invoke<string>('verify_provider_key', {
        provider,
        apiKey: apiKey ?? null,
        baseUrl: baseUrl ?? null,
      });
    },
    async getAppLogs(): Promise<LogEntry[]> {
      return invoke<LogEntry[]>('get_app_logs');
    },
    async clearAppLogs(): Promise<void> {
      return invoke('clear_app_logs');
    },
    async logFrontendEvent(level: string, source: string, message: string): Promise<void> {
      return invoke('log_frontend_event', { level, source, message });
    },
    async openExternalUrl(url: string): Promise<void> {
      return invoke('open_external_url', { url });
    },
    async getCandidateProfile(): Promise<CandidateProfile> {
      return invoke<CandidateProfile>('get_candidate_profile');
    },
    async saveCandidateProfile(profile: CandidateProfile): Promise<void> {
      return invoke('save_candidate_profile', { profile });
    },
    async autoTypeText(text: string): Promise<void> {
      return invoke('auto_type_text', { text });
    },
    async pauseAutoType(): Promise<void> {
      return invoke('pause_auto_type');
    },
    async resumeAutoType(): Promise<void> {
      return invoke('resume_auto_type');
    },
    async cancelAutoType(): Promise<void> {
      return invoke('cancel_auto_type');
    },
    async startTapType(text: string): Promise<void> {
      return invoke('start_tap_type', { text });
    },
    async quitApp(): Promise<void> {
      return invoke('quit_app');
    },
    async getUpdateState(): Promise<AppUpdateState> {
      return invoke<AppUpdateState>('get_update_state');
    },
    async checkForUpdate(): Promise<AppUpdateState> {
      return invoke<AppUpdateState>('check_for_update');
    },
    async installAppUpdate(): Promise<AppUpdateState> {
      return invoke<AppUpdateState>('install_app_update');
    },
    async cancelAppUpdate(): Promise<AppUpdateState> {
      return invoke<AppUpdateState>('cancel_app_update');
    },
    onUpdateState(cb: (state: AppUpdateState) => void) {
      return listen<AppUpdateState>('hud:update-state', (e) => cb(e.payload));
    },
    onSettingsTab(cb: (tab: string) => void) {
      return listen<string>('hud:settings-tab', (e) => cb(e.payload));
    },
    onSettingsUpdated(cb: (settings: AppSettings) => void) {
      return listen<AppSettings>('hud:settings-updated', (e) => cb(e.payload));
    },
    onStealthChanged(cb: (stealth: StealthStatus) => void) {
      return listen<StealthStatus>('hud:stealth-changed', (e) => cb(e.payload));
    },
    onKeysUpdated(cb: (keys: Record<string, boolean>) => void) {
      return listen<Record<string, boolean>>('hud:keys-updated', (e) => cb(e.payload));
    },
    onAnswerInit(cb: (payload: AnswerInitPayload) => void) {
      return listen<AnswerInitPayload>('hud:answer-init', (e) => cb(e.payload));
    },
    onAnswerDelta(cb: (delta: StreamDelta) => void) {
      return listen<StreamDelta>('hud:answer-delta', (e) => cb(e.payload));
    },
    onAnswerSuperseded(cb: (payload: { sessionId: string; requestId: string }) => void) {
      return listen<{ sessionId: string; requestId: string }>('hud:answer-superseded', (e) =>
        cb(e.payload)
      );
    },
    onTranscriptLine(cb: (line: TranscriptLine) => void) {
      return listen<TranscriptLine>('hud:transcript-line', (e) => cb(e.payload));
    },
    onShortcutSnap(cb: () => void) {
      return listen('hud:shortcut-snap', () => cb());
    },
    onShortcutMic(cb: () => void) {
      return listen('hud:shortcut-mic', () => cb());
    },
    onShortcutWebcamSnap(cb: (snapped: boolean) => void) {
      return listen<boolean>('hud:shortcut-webcam-snap', (e) => cb(e.payload));
    },
    onShortcutSolveNow(cb: () => void) {
      return listen('hud:shortcut-solve-now', () => cb());
    },
    onShortcutFollowup(cb: (slot: number) => void) {
      return listen<number>('hud:shortcut-followup', (e) => cb(e.payload));
    },
    onShortcutScroll(cb: (direction: 'up' | 'down') => void) {
      return listen<'up' | 'down'>('hud:shortcut-scroll', (e) => cb(e.payload));
    },
    onKbUpdated(cb: (snapshot: KbSnapshot) => void) {
      return listen<KbSnapshot>('hud:kb-updated', (e) => cb(e.payload));
    },
    onMockActive(cb: (active: boolean) => void) {
      return listen<boolean>('hud:mock-active', (e) => cb(e.payload));
    },
    onMockUpdated(cb: (snapshot: MockSnapshot) => void) {
      return listen<MockSnapshot>('hud:mock-updated', (e) => cb(e.payload));
    },
    onMockDelta(cb: (delta: StreamDelta) => void) {
      return listen<StreamDelta>('hud:mock-delta', (e) => cb(e.payload));
    },
    onPanicWipe(cb: () => void) {
      return listen('hud:panic-wipe', () => cb());
    },
    onCollapsePopovers(cb: () => void) {
      return listen('hud:collapse-popovers', () => cb());
    },
    onTyperState(cb: (payload: TyperStatusPayload) => void) {
      return listen<TyperStatusPayload>('hud:typer-state', (e) => cb(e.payload));
    },
    onSnipperOpened(cb: () => void) {
      return listen('hud:snipper-opened', () => cb());
    },
    onListeningChanged(cb: (listening: boolean) => void) {
      return listen<boolean>('hud:listening-changed', (e) => cb(e.payload));
    },
    onAudioError(cb: (message: string) => void) {
      return listen<string>('hud:audio-error', (e) => cb(e.payload));
    },
    onAudioLevel(cb: (level: number) => void) {
      return listen<number>('hud:audio-level', (e) => cb(e.payload));
    },
    onVisibilityChanged(cb: (snap: HudVisibilitySnapshot) => void) {
      return listen<HudVisibilitySnapshot>('hud:visibility-changed', (e) => cb(e.payload));
    },
    onWhisperModelsUpdated(cb: (models: WhisperModelSpec[]) => void) {
      return listen<WhisperModelSpec[]>('hud:whisper-models-updated', (e) => cb(e.payload));
    },
    onFeatureError(cb: (message: string) => void) {
      return listen<string>('hud:feature-error', (e) => cb(e.payload));
    },
    onHistoryCleared(cb: () => void) {
      return listen('hud:history-cleared', () => cb());
    },
    onChatsUpdated(cb: (payload: ChatStorePayload) => void) {
      return listen<ChatStorePayload>('hud:chats-updated', (e) => cb(e.payload));
    },
    onFocusFollowup(cb: () => void) {
      return listen('hud:focus-followup', () => cb());
    },
    onOnboardingReset(cb: () => void) {
      return listen('hud:onboarding-reset', () => cb());
    },
    onDragDrop(cb: (payload: DragDropEvent) => void) {
      return getCurrentWebview().onDragDropEvent((event) => cb(event.payload));
    },
  };
}
