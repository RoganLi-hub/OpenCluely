<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { createHudClient, defaultSettings } from './stores/app.svelte';
  import { clonePlain } from './lib/clone';
  import {
    applyAnswerDelta,
    mergeBackendChats,
    removeAnswerEntry,
    upsertAnswerInit,
  } from './lib/chatSync';
  import {
    EARLY_SUPERSEDE_MAX_CHARS,
    EARLY_SUPERSEDE_WINDOW_MS,
    PENDING_CONTEXT_TTL_MS,
    classifyInterviewerTurn,
    computeAutoFlushDelayMs,
    isBackchannelOrFiller,
    isPureLeadInWithoutTopic,
    mergeSpeechFragments,
  } from './lib/voiceTurn';
  import { checkAiReadiness, checkVoiceReadiness } from './lib/readiness';
  import type {
    AppSettings,
    AppUpdateState,
    AudioSourceMode,
    CandidateProfile,
    CaptureRect,
    ChatSession,
    GitHubRepoStats,
    HudWindowLabel,
    KbCard,
    KbSearchHit,
    KbSnapshot,
    LogEntry,
    MockPracticeEntry,
    MockSnapshot,
    ModelDownloadProgress,
    StealthStatus,
    StreamDelta,
    TranscriptLine,
    TyperStatusPayload,
    WhisperModelId,
    WhisperModelSpec,
  } from './lib/types';
  import CommandPill from './windows/CommandPill.svelte';
  import AnswerDeck from './windows/AnswerDeck.svelte';
  import SnipperOverlay from './windows/SnipperOverlay.svelte';
  import SettingsDrawer from './windows/SettingsDrawer.svelte';
  import Onboarding from './windows/Onboarding.svelte';

  function resolveSurface(): HudWindowLabel {
    try {
      const label = getCurrentWindow().label;
      if (label === 'answer' || label === 'snipper' || label === 'settings' || label === 'onboarding') {
        return label;
      }
    } catch {
      const hash = window.location.hash.replace('#', '');
      if (hash === 'answer' || hash === 'snipper' || hash === 'settings' || hash === 'onboarding') {
        return hash;
      }
    }
    return 'pill';
  }

  const surface = resolveSurface();
  const hud = createHudClient();

  let settings = $state<AppSettings>(clonePlain(defaultSettings));
  let stealth = $state<StealthStatus>({
    captureExcluded: true,
    nonActivating: true,
    layeredStripped: false,
    summary: '正在初始化 Windows 隐身保护...',
  });
  let apiKeysConfigured = $state<Record<string, boolean>>({});
  let whisperModels = $state<WhisperModelSpec[]>([]);
  let downloadProgress = $state<ModelDownloadProgress | null>(null);
  let appLogs = $state<LogEntry[]>([]);
  let profile = $state<CandidateProfile>({ resumeSummary: '', targetRole: '', jobDescription: '' });
  let listening = $state(false);
  let answerOpen = $state(false);
  let chatSessions = $state<ChatSession[]>([
    {
      id: 'default-chat',
      title: '对话 1',
      createdAt: Date.now(),
      updatedAt: Date.now(),
      entries: [],
    },
  ]);
  let activeChatId = $state('default-chat');
  const activeSession = $derived(
    chatSessions.find((s) => s.id === activeChatId) ?? chatSessions[0] ?? null
  );
  const entries = $derived(activeSession?.entries ?? []);
  let activeIndex = $state(0);
  let onboardingResetTick = $state(0);
  let snipperOpenTick = $state(0);
  let focusFollowupTick = $state(0);
  let panicWipeTick = $state(0);
  let githubStats = $state<GitHubRepoStats | null>(null);
  let liveTranscript = $state<TranscriptLine | null>(null);
  let liveKbHits = $state<KbSearchHit[]>([]);
  let webcamSnapped = $state(false);
  let scrollCommand = $state<{ dir: 'up' | 'down'; tick: number } | null>(null);
  let kbSnapshot = $state<KbSnapshot>({ cards: [], warning: null });
  let mockSnapshot = $state<MockSnapshot>({
    bank: { name: '软件测试 / 测试开发高频真题库', jobDescription: '', questions: [] },
    practiceHistory: [],
  });
  let mockActive = $state(false);
  let mockStreamDelta = $state<StreamDelta | null>(null);
  let audioLevel = $state(0);
  let lastAutoSolvedId = '';
  let pendingContext = '';
  let pendingContextTs = 0;
  let autoQuestionBuf = '';
  let autoQuestionParts = 0;
  let autoFlushTimer: ReturnType<typeof setTimeout> | null = null;
  let lastAutoVoice: { requestId: string; prompt: string; ts: number } | null = null;
  let lastLiveKbTs = 0;
  let lastLiveKbQuery = '';
  let fileDragActive = $state(false);
  let dropFeedback = $state<string | null>(null);
  let collapsePopoversTick = $state(0);
  let globalSettingsHotkeyRegistered = $state(false);
  let typerStatus = $state<TyperStatusPayload>({
    state: 'idle',
    typedChars: 0,
    totalChars: 0,
  });
  let updateState = $state<AppUpdateState | null>(null);
  let requestedSettingsTab = $state<{ tab: 'about' | 'mock' | 'kb'; tick: number } | null>(null);
  let dropFeedbackTimer: ReturnType<typeof setTimeout> | null = null;
  let bootLoaded = $state(false);
  let voiceRuntimeError = $state<string | null>(null);
  let lastVoiceConfigSig = '';

  const voiceReadiness = $derived(checkVoiceReadiness(settings, apiKeysConfigured, whisperModels));
  const aiReadiness = $derived(checkAiReadiness(settings, apiKeysConfigured));
  const voiceBlockedReason = $derived(
    bootLoaded ? (!voiceReadiness.ready ? voiceReadiness.message : voiceRuntimeError) : null
  );
  const aiBlockedReason = $derived(bootLoaded && !aiReadiness.ready ? aiReadiness.message : null);

  $effect(() => {
    const installed = whisperModels.find((m) => m.id === settings.whisperModel)?.installed ?? false;
    const sig = [
      settings.sttEngine,
      settings.whisperModel,
      settings.audioSourceMode,
      installed,
      Boolean(apiKeysConfigured.groq),
      Boolean(apiKeysConfigured.deepgram),
      Boolean(apiKeysConfigured.azure_speech),
      Boolean(apiKeysConfigured.azure_region),
      Boolean(apiKeysConfigured.custom_stt),
    ].join('|');
    if (sig !== lastVoiceConfigSig) {
      lastVoiceConfigSig = sig;
      voiceRuntimeError = null;
    }
  });

  $effect(() => {
    if (surface === 'pill') {
      void hud.setPillBanner(Boolean(dropFeedback)).catch(() => {});
    }
  });

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (!globalSettingsHotkeyRegistered && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key === ',') {
      e.preventDefault();
      void hud.toggleSettings();
      return;
    }
    if (surface === 'settings' && e.key === 'Escape' && !(e.target instanceof HTMLSelectElement)) {
      e.preventDefault();
      closeSettingsCleanly();
    }
  }

  function closeSettingsCleanly() {
    const wasMock = mockActive;
    void hud.setMockModeActive(false);
    if (wasMock && listening) {
      void hud.stopListening();
    }
    void hud.toggleSettings(false);
  }

  function showDropFeedback(message: string) {
    dropFeedback = message;
    if (dropFeedbackTimer) clearTimeout(dropFeedbackTimer);
    dropFeedbackTimer = setTimeout(() => {
      dropFeedback = null;
    }, 6000);
  }

  function dismissFeedback() {
    dropFeedback = null;
    voiceRuntimeError = null;
    if (dropFeedbackTimer) {
      clearTimeout(dropFeedbackTimer);
      dropFeedbackTimer = null;
    }
  }

  async function handleDroppedFiles(paths: string[]) {
    const firstPath = paths[0];
    if (!firstPath) return;

    try {
      if (surface === 'settings') {
        const text = await hud.readDroppedText(firstPath);
        const nextProfile: CandidateProfile = {
          ...profile,
          resumeSummary: text.trim(),
        };
        profile = nextProfile;
        await hud.saveCandidateProfile(nextProfile);
        const fileName = firstPath.split(/[/\\]/).pop() ?? 'file';
        showDropFeedback(`已从 ${fileName} 导入背景资料`);
      } else if (surface === 'pill' || surface === 'answer') {
        await hud.solveDroppedFile(firstPath);
      }
    } catch (err) {
      showDropFeedback(err instanceof Error ? err.message : String(err));
    }
  }

  function syncChatsFromBackend(
    incomingSessions: ChatSession[] | undefined,
    incomingActiveId?: string,
    jumpToLatestOnChange = false
  ) {
    if (!incomingSessions || incomingSessions.length === 0) return;
    const synced = mergeBackendChats(
      chatSessions,
      activeChatId,
      activeIndex,
      incomingSessions,
      incomingActiveId,
      { jumpToLatestOnChange }
    );
    chatSessions = synced.sessions;
    activeChatId = synced.activeChatId;
    activeIndex = synced.activeIndex;
  }

  function applyDelta(delta: StreamDelta) {
    const next = applyAnswerDelta(
      chatSessions,
      activeChatId,
      activeIndex,
      delta,
      settings.activeSkill,
      !bootLoaded
    );
    chatSessions = next.sessions;
    activeChatId = next.activeChatId;
    activeIndex = next.activeIndex;
    if (next.missedInit && delta.kind !== 'done') {
      // Recover missing Question prompt if WebView2 woke up after hud:answer-init already fired.
      void refreshLiveReadiness();
    }
  }

  async function toggleMicListening() {
    listening = !listening;
    try {
      if (listening) {
        await hud.startListening();
        voiceRuntimeError = null;
      } else {
        await hud.stopListening();
      }
    } catch (err) {
      listening = false;
      const msg = err instanceof Error ? err.message : String(err);
      voiceRuntimeError = msg;
      showDropFeedback(msg);
      void hud.logFrontendEvent('ERROR', surface, `Audio listen error: ${msg}`);
    }
  }

  async function handleSnapAction() {
    try {
      await hud.captureAndSolve(undefined, undefined, false);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showDropFeedback(msg);
    }
  }

  async function handleSnipAction() {
    try {
      await hud.openSnipper();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showDropFeedback(msg);
    }
  }

  function isPlaceholderTranscript(text: string): boolean {
    return (
      !text.trim() ||
      text.startsWith('正在接收语音') ||
      text.startsWith('正在转写语音') ||
      text.startsWith('正在识别')
    );
  }

  function clearVoiceTurnBuffers(resetLastAuto = false) {
    if (autoFlushTimer) {
      clearTimeout(autoFlushTimer);
      autoFlushTimer = null;
    }
    pendingContext = '';
    pendingContextTs = 0;
    autoQuestionBuf = '';
    autoQuestionParts = 0;
    if (resetLastAuto) {
      lastAutoVoice = null;
    }
  }

  async function refreshLiveKbPreview(rawText: string, force = false) {
    if (surface !== 'answer') return;
    if (settings.kbEnabled === false) {
      liveKbHits = [];
      return;
    }
    const q = rawText.trim();
    if (isPlaceholderTranscript(q) || q.length < 2) return;
    const now = Date.now();
    if (!force && (q === lastLiveKbQuery || now - lastLiveKbTs < 220)) return;
    lastLiveKbTs = now;
    lastLiveKbQuery = q;
    try {
      const hits = await hud.searchKbPreview(q, 2);
      if (hits.length > 0 || force) {
        liveKbHits = hits;
      }
    } catch {
      // Ignore outside native Tauri context
    }
  }

  async function submitAutoVoiceQuestion(rawText: string, forceManual = false) {
    const cleaned = rawText.trim();
    if (!cleaned) return;
    if (!forceManual && isBackchannelOrFiller(cleaned)) return;
    if (!aiReadiness.ready) return;
    if (!forceManual && (!listening || !(settings.autoVoiceAnswer ?? true))) return;

    const now = Date.now();
    let finalPrompt = cleaned;
    const prev = lastAutoVoice;

    if (!forceManual && prev && now - prev.ts <= EARLY_SUPERSEDE_WINDOW_MS) {
      try {
        const superseded = await hud.trySupersedeEarlyStream(
          prev.requestId,
          EARLY_SUPERSEDE_MAX_CHARS
        );
        if (superseded) {
          finalPrompt = mergeSpeechFragments(prev.prompt, cleaned);
        }
      } catch {
        // Keep previous answer intact if supersede check fails.
      }
    }

    const requestId = crypto.randomUUID();
    lastAutoVoice = { requestId, prompt: finalPrompt, ts: Date.now() };
    try {
      await hud.askAiPrompt(finalPrompt, 'voice', requestId, {
        displayPrompt: finalPrompt,
        kbQuery: finalPrompt,
      });
    } catch (err) {
      if (lastAutoVoice?.requestId === requestId) {
        lastAutoVoice = null;
      }
      const msg = err instanceof Error ? err.message : String(err);
      if (!msg.includes('Cancelled')) {
        showDropFeedback(msg);
      }
    }
  }

  function resolveBaseQuestion(): string {
    const raw =
      entries[entries.length - 1]?.prompt?.trim() || lastAutoVoice?.prompt?.trim() || '';
    return raw.replace(/^\[(?:更简短|深挖原理|用例·项目|极简代码)\]\s*/, '').trim();
  }

  async function triggerQuickFollowup(slot: 1 | 2 | 3 | 4) {
    const baseQ = resolveBaseQuestion();
    if (!baseQ) {
      showDropFeedback('请先解答一个问题后再使用一键追问 (Alt+1~4)');
      return;
    }
    const topic = `【${baseQ}】`;
    let prompt = '';
    let displayPrompt = '';
    let allowLong = false;

    if (slot === 1) {
      displayPrompt = `[更简短] ${baseQ}`;
      prompt =
        `把针对${topic}的回答压成 10 秒防扫眼极简版（≤95字）：\n` +
        '### 先开口\n1 句自然口语结论（≤20字）。\n' +
        '### 核心要点\n- 严格 3 条 **4~8字核心锚点** + 极短短语（每条 ≤12字，一眼扫完就能脱稿）。\n' +
        '不要写防追问。';
    } else if (slot === 2) {
      displayPrompt = `[深挖原理] ${baseQ}`;
      allowLong = true;
      prompt =
        `面试官继续深挖${topic}。严禁重复刚才已经讲过的表层结论！请直接下潜一层，从「底层机制/源码或协议细节」「并发或极端边界踩坑」「线上定位与工程权衡」给出 260~360 字自然口述补充（仍保持 **核心锚点**：口语精讲 结构，不要写防追问）。`;
    } else if (slot === 3) {
      displayPrompt = `[用例·项目] ${baseQ}`;
      allowLong = true;
      prompt =
        `针对${topic}，请按软件测试实战视角补充：若偏功能/场景题，直接按「正常流 / 边界异常 / 接口数据一致性 / 安全与性能」列出 4~5 条高含金量测试点；若偏技术或项目题，按「测试痛点 → 排查/落地做法 → 沉淀效果」给一个 35 秒自然口述案例（不要写防追问）。`;
    } else {
      displayPrompt = `[极简代码] ${baseQ}`;
      allowLong = true;
      prompt =
        `针对${topic}，给出面试现场可直接手写运行的最核心极简代码（优先用当前编程语言或 SQL，仅在关键行加简短注释），在 ### 先开口 用 1 句说清思路与时间/空间复杂度，末尾补 2 个高频边界测试用例（不要写防追问）。`;
    }

    try {
      await hud.askAiPrompt(prompt, 'chat', undefined, {
        displayPrompt,
        kbQuery: baseQ,
        allowLong,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showDropFeedback(msg);
    }
  }

  function triggerSolveNowFromPill() {
    if (surface !== 'pill') return;
    if (autoFlushTimer) {
      clearTimeout(autoFlushTimer);
      autoFlushTimer = null;
    }
    let text = autoQuestionBuf;
    if (pendingContext && !text.includes(pendingContext)) {
      text = mergeSpeechFragments(pendingContext, text);
    }
    if (
      liveTranscript &&
      !isPlaceholderTranscript(liveTranscript.text) &&
      !text.includes(liveTranscript.text.trim())
    ) {
      text = mergeSpeechFragments(text, liveTranscript.text);
    }
    clearVoiceTurnBuffers(false);
    if (!text.trim()) {
      showDropFeedback('当前暂无可抢答的语音字幕，请先按 Alt+R 开启监听');
      return;
    }
    void submitAutoVoiceQuestion(text, true);
  }

  async function handleAskAiPrompt(prompt: string, source: 'chat' | 'voice') {
    try {
      await hud.askAiPrompt(prompt, source, undefined, {
        displayPrompt: prompt,
        kbQuery: prompt,
      });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      showDropFeedback(msg);
    }
  }

  async function refreshLogs() {
    try {
      appLogs = await hud.getAppLogs();
    } catch {
      // Ignore outside native Tauri context
    }
  }

  async function handleRegionSnip(rect: CaptureRect) {
    await hud.closeSnipper();
    await new Promise((resolve) => setTimeout(resolve, 90));
    try {
      await hud.captureAndSolve(rect, undefined, false);
    } catch (err) {
      void hud.logFrontendEvent('ERROR', 'snipper', `Snip capture error: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  $effect(() => {
    if (surface !== 'pill' || !settings.liveWatchEnabled) return;
    const ms = Math.max(1200, settings.liveWatchIntervalMs || 2500);
    const id = setInterval(() => {
      void hud.captureAndSolve(undefined, undefined, true);
    }, ms);
    return () => clearInterval(id);
  });

  async function refreshLiveReadiness() {
    try {
      const boot = await hud.bootstrap();
      settings = boot.settings;
      stealth = boot.stealth;
      answerOpen = boot.visibility.answerOpen;
      apiKeysConfigured = boot.apiKeysConfigured;
      syncChatsFromBackend(boot.chats, boot.activeChatId);
      bootLoaded = true;
      if (surface === 'pill' || surface === 'answer' || surface === 'settings') {
        whisperModels = await hud.listWhisperModels();
      }
    } catch {
      // Ignore outside native Tauri context
    }
  }

  onMount(() => {
    const onWindowFocus = () => {
      void refreshLiveReadiness();
    };
    const onDocumentVisibility = () => {
      if (document.visibilityState === 'visible') {
        void refreshLiveReadiness();
      }
    };
    window.addEventListener('focus', onWindowFocus);
    document.addEventListener('visibilitychange', onDocumentVisibility);

    const onWindowError = (e: ErrorEvent) => {
      void hud.logFrontendEvent('ERROR', surface, `${e.message} (${e.filename}:${e.lineno})`);
    };
    const onUnhandledRejection = (e: PromiseRejectionEvent) => {
      void hud.logFrontendEvent('ERROR', surface, `Unhandled rejection: ${String(e.reason)}`);
    };
    window.addEventListener('error', onWindowError);
    window.addEventListener('unhandledrejection', onUnhandledRejection);

    const unlistenPromise = Promise.all([
      hud.onSettingsUpdated((next) => {
        settings = next;
        void refreshLiveReadiness();
      }),
      hud.onStealthChanged((next) => {
        stealth = next;
      }),
      hud.onKeysUpdated((keys) => {
        apiKeysConfigured = keys;
      }),
      hud.onListeningChanged((nextListening) => {
        listening = nextListening;
        if (!nextListening) {
          audioLevel = 0;
          liveKbHits = [];
          lastLiveKbQuery = '';
          clearVoiceTurnBuffers(true);
        }
      }),
      hud.onAudioLevel((level) => {
        audioLevel = Number.isFinite(level) ? level : 0;
      }),
      hud.onAudioError((msg) => {
        listening = false;
        audioLevel = 0;
        voiceRuntimeError = msg;
        showDropFeedback(msg);
      }),
      hud.onWhisperModelsUpdated((models) => {
        whisperModels = models;
      }),
      hud.onFeatureError((msg) => {
        showDropFeedback(msg);
      }),
      hud.onVisibilityChanged((snap) => {
        answerOpen = snap.answerOpen;
        if (snap.hudVisible || snap.answerOpen || snap.settingsOpen) {
          void refreshLiveReadiness();
        }
      }),
      hud.onSnipperOpened(() => {
        snipperOpenTick += 1;
      }),
      hud.onHistoryCleared(() => {
        activeIndex = 0;
      }),
      hud.onChatsUpdated((payload) => {
        syncChatsFromBackend(payload.sessions, payload.activeSessionId, true);
      }),
      hud.onFocusFollowup(() => {
        if (surface === 'answer') {
          answerOpen = true;
          focusFollowupTick += 1;
          void hud.setFocusUnlock('answer', true);
        }
      }),
      hud.onOnboardingReset(() => {
        onboardingResetTick += 1;
      }),
      hud.onUpdateState((nextUpdate) => {
        updateState = nextUpdate;
      }),
      hud.onSettingsTab((tab) => {
        if (tab === 'about' || tab === 'mock' || tab === 'kb') {
          requestedSettingsTab = { tab, tick: (requestedSettingsTab?.tick ?? 0) + 1 };
        }
      }),
      hud.onAnswerInit((init) => {
        const next = upsertAnswerInit(chatSessions, activeChatId, init);
        chatSessions = next.sessions;
        activeChatId = next.activeChatId;
        activeIndex = next.activeIndex;
        answerOpen = true;
        liveKbHits = [];
      }),
      hud.onAnswerDelta((delta) => {
        applyDelta(delta);
      }),
      hud.onAnswerSuperseded(({ sessionId, requestId }) => {
        const next = removeAnswerEntry(
          chatSessions,
          activeChatId,
          activeIndex,
          sessionId,
          requestId
        );
        chatSessions = next.sessions;
        activeChatId = next.activeChatId;
        activeIndex = next.activeIndex;
      }),
      hud.onTranscriptLine((line) => {
        liveTranscript = line;
        if (surface === 'answer' && !isPlaceholderTranscript(line.text)) {
          void refreshLiveKbPreview(line.text, line.isFinal);
        }
        if (
          surface === 'pill' &&
          !mockActive &&
          line.isFinal &&
          line.speaker === 'interviewer' &&
          (settings.autoVoiceAnswer ?? true) &&
          aiReadiness.ready &&
          line.id !== lastAutoSolvedId
        ) {
          lastAutoSolvedId = line.id;
          const cleaned = line.text.trim();
          if (!cleaned) return;

          const now = Date.now();
          if (pendingContext && now - pendingContextTs > PENDING_CONTEXT_TTL_MS) {
            pendingContext = '';
            pendingContextTs = 0;
          }

          const intent = classifyInterviewerTurn(cleaned);
          if (intent === 'ignore_noise') {
            return;
          }

          if (intent === 'context_lead_in') {
            if (autoFlushTimer) {
              clearTimeout(autoFlushTimer);
              autoFlushTimer = null;
            }
            if (autoQuestionBuf) {
              autoQuestionBuf = mergeSpeechFragments(autoQuestionBuf, cleaned);
              autoQuestionParts += 1;
              const waitMs = autoQuestionParts >= 3 ? 250 : 750;
              autoFlushTimer = setTimeout(() => {
                const flushed = autoQuestionBuf;
                clearVoiceTurnBuffers(false);
                if (flushed && !isPureLeadInWithoutTopic(flushed)) {
                  void submitAutoVoiceQuestion(flushed);
                }
              }, waitMs);
            } else {
              pendingContext = pendingContext
                ? mergeSpeechFragments(pendingContext, cleaned)
                : cleaned;
              pendingContextTs = now;
              // If the lead-in already carries a real topic ("我看你简历里写了 Modbus TCP 模块。"),
              // give the interviewer 2.2s to add a second clause, then auto-answer instead of stalling.
              if (!isPureLeadInWithoutTopic(pendingContext) && pendingContext.length >= 8) {
                autoFlushTimer = setTimeout(() => {
                  const flushed = pendingContext;
                  clearVoiceTurnBuffers(false);
                  if (flushed && !isPureLeadInWithoutTopic(flushed)) {
                    void submitAutoVoiceQuestion(flushed);
                  }
                }, 2200);
              }
            }
            return;
          }

          // Actionable interviewer question: attach fresh lead-in context and use smart tiered debounce.
          if (autoFlushTimer) {
            clearTimeout(autoFlushTimer);
            autoFlushTimer = null;
          }
          if (!autoQuestionBuf) {
            autoQuestionBuf = pendingContext
              ? mergeSpeechFragments(pendingContext, cleaned)
              : cleaned;
            pendingContext = '';
            pendingContextTs = 0;
            autoQuestionParts = 1;
          } else {
            autoQuestionBuf = mergeSpeechFragments(autoQuestionBuf, cleaned);
            autoQuestionParts += 1;
          }

          const waitMs = computeAutoFlushDelayMs(autoQuestionBuf, cleaned, autoQuestionParts);
          autoFlushTimer = setTimeout(() => {
            const flushed = autoQuestionBuf;
            clearVoiceTurnBuffers(false);
            if (flushed && !isPureLeadInWithoutTopic(flushed)) {
              void submitAutoVoiceQuestion(flushed);
            }
          }, waitMs);
        }
      }),
      hud.onShortcutSnap(() => {
        if (surface === 'pill') {
          void handleSnapAction();
        }
      }),
      hud.onShortcutMic(() => {
        if (surface === 'pill') {
          void toggleMicListening();
        }
      }),
      hud.onShortcutWebcamSnap((snapped) => {
        webcamSnapped = snapped;
      }),
      hud.onShortcutSolveNow(() => {
        if (surface === 'pill') {
          triggerSolveNowFromPill();
        }
      }),
      hud.onShortcutFollowup((slot) => {
        if (surface === 'pill' && (slot === 1 || slot === 2 || slot === 3 || slot === 4)) {
          void triggerQuickFollowup(slot);
        }
      }),
      hud.onShortcutScroll((dir) => {
        if (surface === 'answer') {
          scrollCommand = { dir, tick: (scrollCommand?.tick ?? 0) + 1 };
        }
      }),
      hud.onKbUpdated((snap) => {
        kbSnapshot = snap;
      }),
      hud.onMockActive((active) => {
        mockActive = active;
        if (active) {
          clearVoiceTurnBuffers(false);
        }
      }),
      hud.onMockUpdated((snap) => {
        mockSnapshot = snap;
      }),
      hud.onMockDelta((delta) => {
        if (surface === 'settings') {
          mockStreamDelta = delta;
        }
      }),
      hud.onPanicWipe(() => {
        liveTranscript = null;
        liveKbHits = [];
        lastLiveKbQuery = '';
        listening = false;
        audioLevel = 0;
        clearVoiceTurnBuffers(true);
        answerOpen = false;
        activeIndex = 0;
        dropFeedback = null;
        voiceRuntimeError = null;
        panicWipeTick += 1;
      }),
      hud.onCollapsePopovers(() => {
        collapsePopoversTick += 1;
      }),
      hud.onTyperState((payload) => {
        if (payload.state === 'done' || payload.state === 'cancelled') {
          typerStatus = { state: 'idle', typedChars: 0, totalChars: 0, remainingSecs: null };
        } else if (payload.state === 'countdown') {
          typerStatus = {
            state: 'countdown',
            typedChars: 0,
            totalChars: payload.totalChars,
            remainingSecs: payload.remainingSecs ?? null,
          };
        } else if (payload.state === 'paused' && payload.typedChars === 0 && payload.totalChars === 0) {
          typerStatus = {
            ...typerStatus,
            state: 'paused',
            remainingSecs: null,
          };
        } else {
          typerStatus = {
            state: payload.state,
            typedChars: payload.typedChars,
            totalChars: payload.totalChars || typerStatus.totalChars,
            remainingSecs: payload.remainingSecs ?? null,
          };
        }
      }),
      hud
        .onDragDrop((payload) => {
          if (payload.type === 'enter' || payload.type === 'over') {
            fileDragActive = true;
          } else if (payload.type === 'leave') {
            fileDragActive = false;
          } else if (payload.type === 'drop') {
            fileDragActive = false;
            void handleDroppedFiles(payload.paths);
          }
        })
        .catch(() => () => {}),
    ]);

    void (async () => {
      // Subscribe to Tauri events before snapshotting state so early startup answers cannot slip past.
      await unlistenPromise.catch(() => []);
      try {
        const boot = await hud.bootstrap();
        settings = boot.settings;
        stealth = boot.stealth;
        answerOpen = boot.visibility.answerOpen;
        apiKeysConfigured = boot.apiKeysConfigured;
        syncChatsFromBackend(boot.chats, boot.activeChatId);
        bootLoaded = true;
        globalSettingsHotkeyRegistered = await hud.isSettingsShortcutRegistered();
        if (surface === 'pill' || surface === 'answer' || surface === 'settings') {
          whisperModels = await hud.listWhisperModels();
        }
        if (surface === 'settings') {
          profile = await hud.getCandidateProfile();
          appLogs = await hud.getAppLogs();
          kbSnapshot = await hud.listKbCards();
          mockSnapshot = await hud.getMockState();
        }
        if (surface === 'settings' || surface === 'onboarding') {
          void hud.getGitHubStats().then((stats) => {
            githubStats = stats;
          }).catch(() => {});
        }
        if (surface === 'pill' || surface === 'settings') {
          void hud.getUpdateState().then((st) => {
            updateState = st;
          }).catch(() => {});
        }
      } catch {
        // Pure browser preview fallback
      }
    })();

    return () => {
      clearVoiceTurnBuffers(true);
      window.removeEventListener('focus', onWindowFocus);
      document.removeEventListener('visibilitychange', onDocumentVisibility);
      window.removeEventListener('error', onWindowError);
      window.removeEventListener('unhandledrejection', onUnhandledRejection);
      void unlistenPromise.then((fns) => fns.forEach((u) => u()));
    };
  });

  function handleTyperError(source: string, err: unknown) {
    const msg = err instanceof Error ? err.message : String(err);
    if (msg === 'Auto-typing stopped' || msg === 'Tap-to-Type stopped') {
      return;
    }
    showDropFeedback(msg);
    void hud.logFrontendEvent('ERROR', source, msg);
  }

  async function saveSettings(next: AppSettings) {
    const prevMode = settings.audioSourceMode;
    settings = next;
    try {
      stealth = await hud.updateSettings(next);
      if (surface === 'pill' && listening && next.audioSourceMode !== prevMode) {
        await hud.stopListening();
        await hud.startListening();
      }
    } catch (err) {
      if (surface === 'pill' && listening && next.audioSourceMode !== prevMode) {
        listening = false;
        const msg = err instanceof Error ? err.message : String(err);
        voiceRuntimeError = msg;
        showDropFeedback(msg);
      }
    }
  }

  async function handleCopy(text: string) {
    try {
      await writeText(text);
    } catch {
      await navigator.clipboard?.writeText(text);
    }
  }

  async function handleDownloadWhisper(modelId: WhisperModelId) {
    downloadProgress = {
      modelId,
      downloadedBytes: 0,
      percent: 0,
      done: false,
      status: 'downloading',
    };
    try {
      await hud.downloadWhisperModel(modelId, (prog) => {
        downloadProgress = prog;
      });
      whisperModels = await hud.listWhisperModels();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      const cancelled = msg.toLowerCase().includes('cancel');
      downloadProgress = {
        modelId,
        downloadedBytes: 0,
        percent: 0,
        done: true,
        status: cancelled ? 'cancelled' : 'error',
        error: cancelled ? null : msg,
      };
      void hud.logFrontendEvent(cancelled ? 'INFO' : 'ERROR', 'whisper', `Download ${modelId}: ${msg}`);
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if surface === 'pill'}
  <CommandPill
    {settings}
    {stealth}
    {listening}
    {audioLevel}
    {answerOpen}
    {voiceBlockedReason}
    {aiBlockedReason}
    {fileDragActive}
    {dropFeedback}
    {collapsePopoversTick}
    {updateState}
    onSnap={() => void handleSnapAction()}
    onSnip={() => void handleSnipAction()}
    onToggleMic={() => void toggleMicListening()}
    onCycleAudioMode={(mode: AudioSourceMode) =>
      void saveSettings({ ...settings, audioSourceMode: mode })}
    onSelectSkill={(activeSkill) => void saveSettings({ ...settings, activeSkill })}
    onSelectLanguage={(codingLanguage) => void saveSettings({ ...settings, codingLanguage })}
    onToggleAnswer={() => {
      answerOpen = !answerOpen;
      void (answerOpen ? hud.openAnswerDeck() : hud.closeAnswerDeck());
    }}
    onToggleClickThrough={() => void hud.toggleClickThrough()}
    onOpenSettings={() => void hud.toggleSettings()}
    onOpenUpdateSettings={() => void hud.toggleSettings(true, 'about')}
    onHideAll={() => void hud.toggleVisibility()}
    onPopoverStateChange={(open) => void hud.setPillPopover(open)}
    onDismissFeedback={dismissFeedback}
  />
{:else if surface === 'answer'}
  <AnswerDeck
    {settings}
    sessions={chatSessions}
    activeSessionId={activeChatId}
    {entries}
    {activeIndex}
    {liveTranscript}
    {liveKbHits}
    {webcamSnapped}
    {scrollCommand}
    {listening}
    {voiceBlockedReason}
    {aiBlockedReason}
    {fileDragActive}
    {dropFeedback}
    onDismissFeedback={dismissFeedback}
    onSelectSession={(sessionId) => {
      activeChatId = sessionId;
      const target = chatSessions.find((s) => s.id === sessionId);
      activeIndex = Math.max(0, (target?.entries.length ?? 1) - 1);
      void hud.selectChatSession(sessionId);
    }}
    onCreateSession={() => void hud.createChatSession()}
    onDeleteSession={(sessionId) => void hud.deleteChatSession(sessionId)}
    onChangeIndex={(idx) => (activeIndex = idx)}
    onSubmitFollowUp={(prompt) => void handleAskAiPrompt(prompt, 'chat')}
    onSolveTranscript={(text) => void handleAskAiPrompt(text, 'voice')}
    onQuickFollowup={(slot) => void triggerQuickFollowup(slot)}
    onSnapToWebcam={() =>
      void hud.snapAnswerToWebcam().then((snapped) => {
        webcamSnapped = snapped;
      })}
    onOpenMockInterview={() => void hud.toggleSettings(true, 'mock')}
    onToggleAnswerStyle={() =>
      void saveSettings({
        ...settings,
        answerStyle: (settings.answerStyle ?? 'compact') === 'flashcard' ? 'compact' : 'flashcard',
      })}
    onToggleAutoAnswer={() =>
      void saveSettings({ ...settings, autoVoiceAnswer: !(settings.autoVoiceAnswer ?? true) })}
    onToggleMic={() => void toggleMicListening()}
    onOpenSettings={() => void hud.toggleSettings(true)}
    onOpenUrl={(url) => void hud.openExternalUrl(url)}
    onCopyText={handleCopy}
    onAutoTypeText={(code) =>
      void hud.autoTypeText(code).catch((err) => handleTyperError('typer', err))}
    onStartTapType={(code) =>
      void hud.startTapType(code).catch((err) => handleTyperError('tap-typer', err))}
    {typerStatus}
    {focusFollowupTick}
    {panicWipeTick}
    onPauseAutoType={() => void hud.pauseAutoType()}
    onResumeAutoType={() => void hud.resumeAutoType()}
    onStopAutoType={() => void hud.cancelAutoType()}
    onClearHistory={() => void hud.createChatSession()}
    onClose={() => {
      answerOpen = false;
      void hud.closeAnswerDeck();
    }}
    onInputFocusChange={(focused) => void hud.setFocusUnlock('answer', focused)}
  />
{:else if surface === 'snipper'}
  <SnipperOverlay
    openTick={snipperOpenTick}
    onConfirmRegion={(rect) => void handleRegionSnip(rect)}
    onCancel={() => void hud.closeSnipper()}
  />
{:else if surface === 'settings'}
  <SettingsDrawer
    {settings}
    {stealth}
    {apiKeysConfigured}
    {whisperModels}
    {downloadProgress}
    {profile}
    {kbSnapshot}
    {mockSnapshot}
    {listening}
    mockMicActive={listening && mockActive}
    liveLoopbackActive={listening && !mockActive}
    {liveTranscript}
    {mockStreamDelta}
    {githubStats}
    {updateState}
    requestedTab={requestedSettingsTab}
    logs={appLogs}
    {fileDragActive}
    {dropFeedback}
    onUpsertKbCard={async (card: KbCard) => {
      kbSnapshot = await hud.upsertKbCard(card);
    }}
    onDeleteKbCard={async (id: string) => {
      kbSnapshot = await hud.deleteKbCard(id);
    }}
    onImportKbMarkdown={async (markdown: string, category: string) => {
      const res = await hud.importKbMarkdown(markdown, category);
      kbSnapshot = res.snapshot;
      return res.added;
    }}
    onResetKbPresets={async () => {
      kbSnapshot = await hud.resetKbPresets();
    }}
    onTestKbSearch={(query: string) => hud.searchKbPreview(query, 5)}
    onMockTabChange={(active: boolean) => {
      if (!bootLoaded) return;
      if (!active) {
        void hud.stopMockSpeech().catch(() => {});
        if (mockActive) {
          void hud.setMockModeActive(false);
          if (listening) {
            void hud.stopListening();
          }
        }
      }
    }}
    onToggleMockMic={async () => {
      try {
        if (listening && mockActive) {
          await hud.stopListening();
        } else {
          await hud.startMockMicListening();
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        showDropFeedback(msg);
      }
    }}
    onStartMockLoopbackTest={async () => {
      await hud.startMockLoopbackTest();
    }}
    onSpeakMockQuestion={(text: string, rate: number) => hud.speakMockQuestion(text, rate)}
    onStopMockSpeech={() => hud.stopMockSpeech()}
    onGradeMockAnswer={(params) => hud.gradeMockAnswer(params)}
    onGenerateMockFollowup={(params) => hud.generateMockFollowup(params)}
    onSaveMockPractice={async (entry: MockPracticeEntry) => {
      mockSnapshot = await hud.saveMockPractice(entry);
    }}
    onDeleteMockPractice={async (id: string) => {
      mockSnapshot = await hud.deleteMockPractice(id);
    }}
    onCheckForUpdate={() => void hud.checkForUpdate().then((st) => (updateState = st)).catch(() => {})}
    onInstallUpdate={() => void hud.installAppUpdate().then((st) => (updateState = st)).catch(() => {})}
    onCancelUpdate={() => void hud.cancelAppUpdate().then((st) => (updateState = st)).catch(() => {})}
    onSave={saveSettings}
    onSaveKey={(provider, key) =>
      void hud.setProviderApiKey(provider, key).then((keys) => (apiKeysConfigured = keys))}
    onVerifyKey={(provider, key, baseUrl) => hud.verifyProviderKey(provider, key, baseUrl)}
    onDownloadWhisper={handleDownloadWhisper}
    onPauseDownload={() => {
      if (downloadProgress) downloadProgress = { ...downloadProgress, status: 'paused' };
      void hud.pauseWhisperDownload();
    }}
    onResumeDownload={() => {
      if (downloadProgress) downloadProgress = { ...downloadProgress, status: 'downloading' };
      void hud.resumeWhisperDownload();
    }}
    onCancelDownload={() => {
      void hud.cancelWhisperDownload();
    }}
    onRefreshLogs={() => void refreshLogs()}
    onClearLogs={() => {
      appLogs = [];
      void hud.clearAppLogs();
    }}
    onCopyText={handleCopy}
    onOpenUrl={(url) => void hud.openExternalUrl(url)}
    onSaveProfile={(nextProfile) => {
      profile = nextProfile;
      void hud.saveCandidateProfile(nextProfile);
    }}
    onResetDefaults={() =>
      void hud.resetSettingsToDefaults().then((boot) => {
        settings = boot.settings;
        stealth = boot.stealth;
        apiKeysConfigured = boot.apiKeysConfigured;
      })}
    onRestartOnboarding={() => void hud.restartOnboarding()}
    onClose={closeSettingsCleanly}
    onQuit={() => void hud.quitApp()}
  />
{:else}
  <Onboarding
    {settings}
    {stealth}
    {apiKeysConfigured}
    {githubStats}
    resetTick={onboardingResetTick}
    onSaveKey={(provider, key) =>
      void hud.setProviderApiKey(provider, key).then((keys) => (apiKeysConfigured = keys))}
    onVerifyKey={(provider, key) => hud.verifyProviderKey(provider, key)}
    onOpenUrl={(url) => void hud.openExternalUrl(url)}
    onFinish={(next) => void hud.completeOnboarding(next)}
  />
{/if}
