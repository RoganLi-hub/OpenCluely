<script lang="ts">
  import { untrack } from 'svelte';
  import {
    BookOpen,
    Check,
    Cpu,
    Download,
    Eye,
    Info,
    Keyboard,
    Mic,
    Pause,
    Play,
    Plus,
    Power,
    RefreshCw,
    RotateCcw,
    ShieldCheck,
    Sparkles,
    Star,
    Trash2,
    X,
  } from 'lucide-svelte';
  import DropdownMenu from '../components/DropdownMenu.svelte';
  import MockInterviewStudio from '../components/MockInterviewStudio.svelte';
  import { clonePlain } from '../lib/clone';
  import { handleDragRegionMouseDown } from '../lib/drag';
  import {
    BUILTIN_SKILLS,
    CODING_LANGUAGES,
    GLOBAL_SHORTCUTS,
    PROVIDER_PRESETS,
  } from '../lib/catalog';
  import type {
    AppSettings,
    AppUpdateState,
    CandidateProfile,
    GitHubRepoStats,
    KbCard,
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
    WhisperModelId,
    WhisperModelSpec,
  } from '../lib/types';

  interface Props {
    settings: AppSettings;
    stealth: StealthStatus;
    apiKeysConfigured: Record<string, boolean>;
    whisperModels: WhisperModelSpec[];
    downloadProgress: ModelDownloadProgress | null;
    profile: CandidateProfile;
    kbSnapshot?: KbSnapshot;
    mockSnapshot?: MockSnapshot;
    listening?: boolean;
    mockMicActive?: boolean;
    liveLoopbackActive?: boolean;
    liveTranscript?: TranscriptLine | null;
    mockStreamDelta?: StreamDelta | null;
    githubStats?: GitHubRepoStats | null;
    updateState?: AppUpdateState | null;
    requestedTab?: { tab: 'about' | 'mock' | 'kb'; tick: number } | null;
    logs?: LogEntry[];
    fileDragActive?: boolean;
    dropFeedback?: string | null;
    onUpsertKbCard?: (card: KbCard) => Promise<void> | void;
    onDeleteKbCard?: (id: string) => Promise<void> | void;
    onImportKbMarkdown?: (markdown: string, category: string) => Promise<number>;
    onResetKbPresets?: () => Promise<void> | void;
    onTestKbSearch?: (query: string) => Promise<KbSearchHit[]>;
    onMockTabChange?: (active: boolean) => void;
    onToggleMockMic?: () => Promise<void> | void;
    onStartMockLoopbackTest?: () => Promise<void> | void;
    onSpeakMockQuestion?: (text: string, rate: number) => Promise<void>;
    onStopMockSpeech?: () => Promise<void>;
    onGradeMockAnswer?: (params: {
      requestId: string;
      question: string;
      rubric: MockRubricItem[];
      avoid: string[];
      referenceAnswer: string;
      userAnswer: string;
      spokenSeconds: number;
      followUpDepth: number;
      attempts: number;
    }) => Promise<MockGradeResult>;
    onGenerateMockFollowup?: (params: {
      requestId: string;
      question: string;
      userAnswer: string;
      followUpHints: MockFollowUpHint[];
      pressure: boolean;
    }) => Promise<string>;
    onSaveMockPractice?: (entry: MockPracticeEntry) => Promise<void> | void;
    onDeleteMockPractice?: (id: string) => Promise<void> | void;
    onSave: (next: AppSettings) => void;
    onSaveKey: (provider: string, key: string) => void;
    onVerifyKey?: (provider: LlmProviderId, key?: string, baseUrl?: string) => Promise<string>;
    onDownloadWhisper: (modelId: WhisperModelId) => void;
    onPauseDownload?: () => void;
    onResumeDownload?: () => void;
    onCancelDownload?: () => void;
    onCheckForUpdate?: () => void;
    onInstallUpdate?: () => void;
    onCancelUpdate?: () => void;
    onRefreshLogs?: () => void;
    onClearLogs?: () => void;
    onCopyText?: (text: string) => void;
    onOpenUrl?: (url: string) => void;
    onSaveProfile: (profile: CandidateProfile) => void;
    onResetDefaults?: () => void;
    onRestartOnboarding?: () => void;
    onClose: () => void;
    onQuit: () => void;
  }

  let {
    settings,
    stealth,
    apiKeysConfigured,
    whisperModels,
    downloadProgress,
    profile,
    kbSnapshot = { cards: [], warning: null },
    mockSnapshot = {
      bank: { name: '软件测试高频真题库', jobDescription: '', questions: [] },
      practiceHistory: [],
    },
    listening = false,
    mockMicActive = false,
    liveLoopbackActive = false,
    liveTranscript = null,
    mockStreamDelta = null,
    githubStats = null,
    updateState = null,
    requestedTab = null,
    logs = [],
    fileDragActive = false,
    dropFeedback = null,
    onUpsertKbCard,
    onDeleteKbCard,
    onImportKbMarkdown,
    onResetKbPresets,
    onTestKbSearch,
    onMockTabChange,
    onToggleMockMic,
    onStartMockLoopbackTest,
    onSpeakMockQuestion,
    onStopMockSpeech,
    onGradeMockAnswer,
    onGenerateMockFollowup,
    onSaveMockPractice,
    onDeleteMockPractice,
    onSave,
    onSaveKey,
    onVerifyKey,
    onDownloadWhisper,
    onPauseDownload,
    onResumeDownload,
    onCancelDownload,
    onCheckForUpdate,
    onInstallUpdate,
    onCancelUpdate,
    onRefreshLogs,
    onClearLogs,
    onCopyText,
    onOpenUrl,
    onSaveProfile,
    onResetDefaults,
    onRestartOnboarding,
    onClose,
    onQuit,
  }: Props = $props();

  let activeTab = $state<'models' | 'voice' | 'skills' | 'kb' | 'mock' | 'stealth' | 'logs' | 'about'>('models');

  $effect(() => {
    onMockTabChange?.(activeTab === 'mock');
  });
  let kbFilter = $state('');
  let kbTestQuery = $state('');
  let kbTestHits = $state<KbSearchHit[]>([]);
  let kbStatus = $state<string | null>(null);
  let kbShowImport = $state(false);
  let kbImportCategory = $state('个人笔记');
  let kbImportText = $state('');
  let kbEditingId = $state<string | null>(null);
  let kbForm = $state<KbCard>({
    id: '',
    category: '测试基础',
    title: '',
    keywords: '',
    quickCue: '',
    detail: '',
  });
  let kbShowEditor = $state(false);

  const filteredKbCards = $derived.by(() => {
    const q = kbFilter.trim().toLowerCase();
    if (!q) return kbSnapshot.cards;
    return kbSnapshot.cards.filter(
      (c) =>
        c.title.toLowerCase().includes(q) ||
        c.category.toLowerCase().includes(q) ||
        c.keywords.toLowerCase().includes(q) ||
        c.quickCue.toLowerCase().includes(q)
    );
  });

  function startNewKbCard() {
    kbEditingId = null;
    kbForm = {
      id: '',
      category: '简历项目',
      title: '',
      keywords: '',
      quickCue: '',
      detail: '',
    };
    kbShowEditor = true;
  }

  function startEditKbCard(card: KbCard) {
    kbEditingId = card.id;
    kbForm = { ...card };
    kbShowEditor = true;
  }

  async function handleSaveKbCard() {
    if (!onUpsertKbCard) return;
    if (!kbForm.title.trim()) {
      kbStatus = '请先填写卡片标题';
      return;
    }
    try {
      await onUpsertKbCard({ ...kbForm });
      kbShowEditor = false;
      kbEditingId = null;
      kbStatus = '知识卡片已保存并刷新毫秒检索索引';
      setTimeout(() => {
        kbStatus = null;
      }, 2800);
    } catch (err) {
      kbStatus = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleRunKbTest() {
    if (!onTestKbSearch) return;
    const q = kbTestQuery.trim();
    if (!q) {
      kbTestHits = [];
      return;
    }
    kbTestHits = await onTestKbSearch(q);
  }

  async function handleImportKbMd() {
    if (!onImportKbMarkdown || !kbImportText.trim()) return;
    try {
      const added = await onImportKbMarkdown(kbImportText, kbImportCategory.trim() || '导入笔记');
      kbImportText = '';
      kbShowImport = false;
      kbStatus = `成功按标题拆解并导入 ${added} 张知识卡片`;
      setTimeout(() => {
        kbStatus = null;
      }, 3200);
    } catch (err) {
      kbStatus = err instanceof Error ? err.message : String(err);
    }
  }
  let logFilter = $state<'ALL' | 'ERROR' | 'WARN' | 'INFO'>('ALL');
  let openInfoKey = $state<string | null>(null);
  let resetBanner = $state<string | null>(null);
  let draft = $state<AppSettings>(untrack(() => clonePlain(settings)));

  function handleResetDefaults() {
    onResetDefaults?.();
    resetBanner = '所有设置已恢复为默认值（已保存的 API 密钥保持不变）。';
    setTimeout(() => {
      resetBanner = null;
    }, 3500);
  }

  function toggleInfo(key: string) {
    openInfoKey = openInfoKey === key ? null : key;
  }
  let profileDraft = $state<CandidateProfile>(untrack(() => clonePlain(profile)));
  let keyInputs = $state<Record<string, string>>({});
  let keyStatus = $state<string | null>(null);
  let keyStatusError = $state(false);
  let verifyingProvider = $state<string | null>(null);
  let lastSettingsJson = '';
  let lastProfileJson = '';
  let lastTabTick = 0;

  $effect(() => {
    if (requestedTab && requestedTab.tick !== lastTabTick) {
      lastTabTick = requestedTab.tick;
      activeTab = requestedTab.tab;
    }
  });

  function normalizeRoutes(routes: AppSettings['routes']): AppSettings['routes'] {
    const out = clonePlain(routes);
    for (const preset of PROVIDER_PRESETS) {
      if (!out.some((r) => r.provider === preset.id)) {
        out.push({
          provider: preset.id,
          model: preset.defaultModel,
          baseUrl: preset.defaultBaseUrl,
          enabled: false,
        });
      }
    }
    return out;
  }

  $effect(() => {
    const incoming = JSON.stringify(settings);
    if (incoming !== lastSettingsJson) {
      lastSettingsJson = incoming;
      const cloned = clonePlain(settings);
      cloned.routes = normalizeRoutes(cloned.routes);
      draft = cloned;
    }
  });

  $effect(() => {
    const incomingProfile = JSON.stringify(profile);
    if (incomingProfile !== lastProfileJson) {
      lastProfileJson = incomingProfile;
      profileDraft = clonePlain(profile);
    }
  });

  function saveKeyInput(provider: string, label: string) {
    const raw = (keyInputs[provider] ?? '').trim();
    if (!raw) {
      keyStatusError = true;
      keyStatus = `请先输入有效的 ${label} 密钥再点击保存`;
      return;
    }
    onSaveKey(provider, raw);
    keyInputs[provider] = '';
    keyStatusError = false;
    keyStatus = `已将 ${label} 密钥加密保存至 Windows 凭据管理器`;
    setTimeout(() => {
      keyStatus = null;
    }, 3200);
  }

  async function testKeyInput(provider: LlmProviderId, label: string, baseUrl?: string) {
    if (!onVerifyKey) return;
    verifyingProvider = provider;
    keyStatusError = false;
    keyStatus = `正在测试 ${label} 连通性...`;
    try {
      const typed = (keyInputs[provider] ?? '').trim() || undefined;
      const okMsg = await onVerifyKey(provider, typed, baseUrl);
      if (typed) {
        onSaveKey(provider, typed);
        keyInputs[provider] = '';
      }
      keyStatusError = false;
      keyStatus = okMsg;
    } catch (err) {
      keyStatusError = true;
      keyStatus = `${label}: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      verifyingProvider = null;
    }
  }

  const filteredLogs = $derived(
    logFilter === 'ALL' ? logs : logs.filter((entry) => entry.level === logFilter)
  );

  function commit(next: AppSettings) {
    draft = next;
    lastSettingsJson = JSON.stringify(next);
    onSave(clonePlain(next));
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') onClose();
  }}
/>

<div class="w-full h-full p-2">
  <div
    class="hud-surface w-full h-full rounded-2xl flex flex-col overflow-hidden text-slate-100 {draft.stealth.opaqueMode ? 'opaque-mode' : ''} {fileDragActive ? 'ring-1 ring-emerald-400/75' : ''}"
  >
    <!-- Header -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onmousedown={handleDragRegionMouseDown}
      class="px-4 py-3 border-b border-white/10 bg-white/[0.03] flex items-center justify-between select-none cursor-grab active:cursor-grabbing shrink-0"
    >
      <div class="flex items-center gap-2 min-w-0">
        <span class="h-2.5 w-2.5 rounded-full bg-emerald-400 shrink-0 pointer-events-none"></span>
        <h1 class="text-xs font-semibold tracking-wide uppercase text-slate-200 pointer-events-none shrink-0">
          偏好设置
        </h1>
        <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-white/10 text-slate-300 pointer-events-none shrink-0">
          {stealth.captureExcluded ? '共享屏幕已隐身' : '共享屏幕可见'}
        </span>
        <button
          type="button"
          onclick={() => onOpenUrl?.(githubStats?.repoUrl ?? 'https://github.com/TechyCSR/OpenCluely')}
          class="inline-flex items-center gap-1 rounded-full border border-amber-400/30 bg-amber-500/10 hover:bg-amber-500/20 px-2 py-0.5 text-[10px] font-mono text-amber-200 transition-colors cursor-pointer shrink-0"
          title="在 GitHub 上为 TechyCSR/OpenCluely 点赞"
        >
          <Star class="w-3 h-3 text-amber-300 fill-amber-300" />
          <span>{githubStats ? githubStats.stars.toLocaleString() : 'GitHub'}</span>
        </button>
      </div>

      <div class="flex items-center gap-1.5">
        {#if updateState?.status === 'available' && onInstallUpdate}
          <button
            type="button"
            onclick={() => onInstallUpdate?.()}
            class="inline-flex items-center gap-1 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/35 px-2 py-1 text-[10px] font-medium text-emerald-100 transition-colors cursor-pointer"
            title="发现新版本 — 点击下载、安装并重启"
          >
            <Download class="w-3 h-3 text-emerald-300" />
            <span>安装 v{updateState.availableVersion}</span>
          </button>
        {:else if updateState?.status === 'downloading'}
          <div class="inline-flex items-center gap-1 rounded-lg bg-emerald-500/15 border border-emerald-400/30 px-2 py-1 text-[10px] font-mono text-emerald-200">
            <span>正在更新 {updateState.percent}%</span>
            {#if updateState.canCancel && onCancelUpdate}
              <button
                type="button"
                onclick={() => onCancelUpdate?.()}
                class="rounded p-0.5 hover:bg-white/15 text-slate-300 hover:text-white cursor-pointer"
                title="取消更新下载"
              >
                <X class="w-3 h-3" />
              </button>
            {/if}
          </div>
        {:else if updateState?.status === 'installing'}
          <span class="inline-flex items-center rounded-lg bg-emerald-500/15 border border-emerald-400/30 px-2 py-1 text-[10px] font-mono text-emerald-200 shrink-0">
            正在安装...
          </span>
        {:else if onCheckForUpdate}
          <button
            type="button"
            disabled={updateState?.status === 'checking'}
            onclick={() => onCheckForUpdate?.()}
            class="inline-flex items-center gap-1 rounded-lg bg-white/10 hover:bg-white/20 disabled:opacity-50 px-2 py-1 text-[10px] font-medium text-slate-200 transition-colors cursor-pointer disabled:cursor-not-allowed shrink-0"
            title={updateState?.status === 'error'
              ? (updateState.error ?? '检查更新失败 — 点击重试')
              : updateState?.status === 'up_to_date'
                ? `已是最新版本（v${updateState.currentVersion}）— 点击再次检查`
                : '检查 OpenCluely 最新版本'}
          >
            <RefreshCw class="w-3 h-3 {updateState?.status === 'checking' ? 'animate-spin' : ''}" />
            <span>
              {#if updateState?.status === 'checking'}
                检查中...
              {:else if updateState?.status === 'up_to_date'}
                已是最新
              {:else}
                检查更新
              {/if}
            </span>
          </button>
        {/if}
        {#if onResetDefaults}
          <button
            type="button"
            onclick={handleResetDefaults}
            class="inline-flex items-center gap-1 rounded-lg bg-white/10 hover:bg-white/20 px-2 py-1 text-[10px] font-medium text-slate-200 transition-colors cursor-pointer"
            title="将所有偏好设置恢复为默认值"
          >
            <RotateCcw class="w-3 h-3" />
            <span>恢复默认</span>
          </button>
        {/if}
        <button
          type="button"
          onclick={onQuit}
          class="inline-flex items-center gap-1 rounded-lg bg-rose-500/20 hover:bg-rose-500/35 px-2.5 py-1 text-[11px] font-medium text-rose-200 transition-colors cursor-pointer"
        >
          <Power class="w-3 h-3" />
          退出
        </button>
        <button
          type="button"
          onclick={onClose}
          class="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white transition-colors cursor-pointer"
        >
          <X class="w-4 h-4" />
        </button>
      </div>
    </div>

    {#if resetBanner}
      <div class="px-4 py-1.5 bg-emerald-500/15 border-b border-emerald-400/30 text-[11px] text-emerald-200 flex items-center justify-between shrink-0">
        <span>{resetBanner}</span>
      </div>
    {:else if updateState?.status === 'error' && updateState.error && activeTab !== 'about'}
      <div class="px-4 py-1.5 bg-amber-500/10 border-b border-amber-400/25 text-[11px] text-amber-200 flex items-center justify-between gap-2 shrink-0">
        <span class="truncate" title={updateState.error}>{updateState.error}</span>
        <button
          type="button"
          onclick={() => (activeTab = 'about')}
          class="shrink-0 rounded bg-white/10 hover:bg-white/20 px-2 py-0.5 text-[10px] font-medium text-white cursor-pointer"
        >
          关于
        </button>
      </div>
    {/if}

    {#if fileDragActive}
      <div class="px-4 py-1.5 bg-emerald-500/15 border-b border-emerald-400/30 text-[11px] font-medium text-emerald-200 shrink-0">
        拖入 .txt / .md 文档以导入个人背景与汇报资料
      </div>
    {:else if dropFeedback}
      <div class="px-4 py-1.5 bg-emerald-500/10 border-b border-emerald-400/20 text-[11px] text-emerald-200 shrink-0">
        {dropFeedback}
      </div>
    {/if}

    <!-- Navigation Pills -->
    <div class="px-4 py-2 border-b border-white/10 flex items-center gap-1 overflow-x-auto shrink-0">
      {#each [
        { id: 'models', label: 'AI 模型', icon: Cpu },
        { id: 'voice', label: '语音与识别', icon: Mic },
        { id: 'skills', label: '模式与资料', icon: Keyboard },
        { id: 'kb', label: '测试知识库', icon: BookOpen },
        { id: 'mock', label: '模拟面试', icon: Sparkles },
        { id: 'stealth', label: '隐身与快捷键', icon: ShieldCheck },
        { id: 'logs', label: '指南与日志', icon: Info },
        { id: 'about', label: '关于', icon: Sparkles },
      ] as tab (tab.id)}
        {@const Icon = tab.icon}
        <button
          type="button"
          onclick={() => {
            activeTab = tab.id as typeof activeTab;
            if (tab.id === 'logs') onRefreshLogs?.();
          }}
          class="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[11px] font-medium transition-colors cursor-pointer shrink-0 {activeTab === tab.id
            ? 'bg-emerald-500/20 text-emerald-200 border border-emerald-400/30'
            : 'text-slate-400 hover:text-slate-100 hover:bg-white/5'}"
        >
          <Icon class="w-3.5 h-3.5" />
          {tab.label}
        </button>
      {/each}
    </div>

    <!-- Body -->
    <div class="flex-1 overflow-y-auto hud-scroll p-4 space-y-4 text-xs">
      {#if activeTab === 'models'}
        <div class="space-y-2.5">
          <div class="flex items-center justify-between gap-2">
            <p class="text-[11px] text-slate-400">
              可勾选启用多路备用模型（按顺序自动容灾）。密钥将直接加密保存在 Windows 凭据管理器中。
            </p>
            {#if keyStatus}
              <span class="text-[10px] font-medium truncate max-w-[320px] {keyStatusError ? 'text-rose-300' : 'text-emerald-300'}">{keyStatus}</span>
            {/if}
          </div>
          {#each draft.routes as route, idx (route.provider)}
            {@const preset = PROVIDER_PRESETS.find((p) => p.id === route.provider)}
            {@const hasStoredKey = apiKeysConfigured[route.provider] ?? false}
            <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3 flex flex-col gap-2">
              <div class="flex items-center justify-between">
                <div>
                  <div class="flex items-center gap-2">
                    <span class="font-medium text-slate-100">{preset?.name ?? route.provider}</span>
                    {#if hasStoredKey}
                      <span class="inline-flex items-center gap-1 text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                        <Check class="w-3 h-3" /> 已存密钥
                      </span>
                    {/if}
                  </div>
                  <p class="text-[10px] text-slate-400">{preset?.hint}</p>
                </div>
                <label class="inline-flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={route.enabled}
                    onchange={(e) => {
                      const next = clonePlain(draft);
                      next.routes[idx].enabled = e.currentTarget.checked;
                      commit(next);
                    }}
                    class="accent-emerald-400"
                  />
                  <span class="text-[11px] text-slate-300">启用</span>
                </label>
              </div>

              <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
                <input
                  type="text"
                  value={route.model}
                  onchange={(e) => {
                    const trimmed = e.currentTarget.value.trim();
                    if (!trimmed) {
                      e.currentTarget.value = route.model;
                      return;
                    }
                    const next = clonePlain(draft);
                    next.routes[idx].model = trimmed;
                    commit(next);
                  }}
                  placeholder="模型名称（如 deepseek-chat）"
                  class="rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-100 outline-none focus:border-emerald-400/50"
                />
                {#if route.provider === 'ollama' || route.provider === 'custom'}
                  <div class="flex items-center gap-1.5">
                    <input
                      type="text"
                      value={route.baseUrl ?? preset?.defaultBaseUrl ?? ''}
                      onchange={(e) => {
                        const next = clonePlain(draft);
                        next.routes[idx].baseUrl = e.currentTarget.value.trim();
                        commit(next);
                      }}
                      placeholder="接口地址 Base URL（如 https://api.deepseek.com/v1）"
                      class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-100 outline-none focus:border-emerald-400/50"
                    />
                    {#if route.provider === 'ollama' && onVerifyKey}
                      <button
                        type="button"
                        disabled={verifyingProvider === route.provider}
                        onclick={() => void testKeyInput(route.provider, preset?.name ?? route.provider, route.baseUrl)}
                        class="rounded-lg bg-white/10 hover:bg-cyan-500/25 disabled:opacity-40 px-2 py-1.5 text-[11px] text-slate-200 cursor-pointer"
                      >
                        {verifyingProvider === route.provider ? '...' : '测试'}
                      </button>
                    {/if}
                  </div>
                {:else}
                  <div class="flex items-center gap-1.5">
                    <input
                      type="password"
                      value={keyInputs[route.provider] ?? ''}
                      oninput={(e) => (keyInputs[route.provider] = e.currentTarget.value)}
                      onkeydown={(e) => {
                        if (e.key === 'Enter') saveKeyInput(route.provider, preset?.name ?? route.provider);
                      }}
                      placeholder={hasStoredKey ? '••••••••••••（输入新密钥以替换）' : '粘贴 API 密钥'}
                      class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                    />
                    <button
                      type="button"
                      onclick={() => saveKeyInput(route.provider, preset?.name ?? route.provider)}
                      class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                    >
                      保存
                    </button>
                    {#if onVerifyKey}
                      <button
                        type="button"
                        disabled={verifyingProvider === route.provider}
                        onclick={() => void testKeyInput(route.provider, preset?.name ?? route.provider, route.baseUrl)}
                        class="rounded-lg bg-white/10 hover:bg-cyan-500/25 disabled:opacity-40 px-2 py-1.5 text-[11px] text-slate-200 cursor-pointer"
                      >
                        {verifyingProvider === route.provider ? '...' : '测试'}
                      </button>
                    {/if}
                  </div>
                {/if}
              </div>
              {#if route.provider === 'custom'}
                <div class="flex items-center gap-1.5">
                  <input
                    type="password"
                    value={keyInputs.custom ?? ''}
                    oninput={(e) => (keyInputs.custom = e.currentTarget.value)}
                    onkeydown={(e) => {
                      if (e.key === 'Enter') saveKeyInput('custom', 'DeepSeek / 自定义接口');
                    }}
                    placeholder={hasStoredKey ? '••••••••••••（输入新密钥以替换）' : 'Bearer API 密钥（如 DeepSeek 密钥）'}
                    class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                  />
                  <button
                    type="button"
                    onclick={() => saveKeyInput('custom', 'DeepSeek / 自定义接口')}
                    class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                  >
                    保存
                  </button>
                  {#if onVerifyKey}
                    <button
                      type="button"
                      disabled={verifyingProvider === 'custom'}
                      onclick={() => void testKeyInput('custom', 'DeepSeek / 自定义接口', route.baseUrl)}
                      class="rounded-lg bg-white/10 hover:bg-cyan-500/25 disabled:opacity-40 px-2 py-1.5 text-[11px] text-slate-200 cursor-pointer"
                    >
                      {verifyingProvider === 'custom' ? '...' : '测试'}
                    </button>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {:else if activeTab === 'voice'}
        <div class="space-y-3 rounded-xl border border-white/10 bg-white/[0.03] p-3.5">
          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>语音识别引擎</span>
                  <button type="button" onclick={() => toggleInfo('sttEngine')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">免费本地离线转写，或接入云端语音接口</div>
              </div>
              <DropdownMenu
                compact={false}
                align="right"
                value={draft.sttEngine}
                options={[
                  { id: 'local_whisper', label: '本地离线语音（免密钥）' },
                  { id: 'custom_stt', label: '国内极速云端语音（硅基流动 / 自定义）' },
                  { id: 'groq_whisper', label: 'Groq 云端语音' },
                  { id: 'deepgram', label: 'Deepgram Nova-3' },
                  { id: 'azure_rest', label: 'Azure 语音服务' },
                ]}
                onSelect={(id) => {
                  const next = clonePlain(draft);
                  next.sttEngine = id as AppSettings['sttEngine'];
                  commit(next);
                }}
              />
            </div>
            {#if openInfoKey === 'sttEngine'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                选择“本地离线语音”可在你自己的电脑上私密完成语音转文字，零接口费用、不上传会议录音；也可以选用已有密钥的云端语音服务。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>语音识别语言</span>
                  <button type="button" onclick={() => toggleInfo('whisperLang')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">中文汇报请选“中文”并搭配 Small 或 Large 模型</div>
              </div>
              <DropdownMenu
                compact={false}
                align="right"
                value={draft.whisperLanguage}
                options={[
                  { id: 'zh', label: '中文 (zh)' },
                  { id: 'auto', label: '自动识别 (auto)' },
                  { id: 'en', label: '英语 (en)' },
                  { id: 'ja', label: '日语 (ja)' },
                  { id: 'ko', label: '韩语 (ko)' },
                ]}
                onSelect={(id) => {
                  const next = clonePlain(draft);
                  next.whisperLanguage = id;
                  commit(next);
                }}
              />
            </div>
            {#if openInfoKey === 'whisperLang'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                中文会议与汇报建议固定选择“中文 (zh)”以提升准确率，并下载下方的 small.q5_0 或 large-v3-turbo 多语言模型（base.en 仅支持英文）。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>音频采集来源</span>
                  <button type="button" onclick={() => toggleInfo('audioSource')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">选择监听麦克风、电脑系统声音或双路同时采集</div>
              </div>
              <DropdownMenu
                compact={false}
                align="right"
                value={draft.audioSourceMode}
                options={[
                  { id: 'dual', label: '双路（我方麦克风 + 对方声音）' },
                  { id: 'loopback', label: '仅电脑系统声音（会议对方）' },
                  { id: 'mic', label: '仅我的麦克风' },
                ]}
                onSelect={(id) => {
                  const next = clonePlain(draft);
                  next.audioSourceMode = id as AppSettings['audioSourceMode'];
                  commit(next);
                }}
              />
            </div>
            {#if openInfoKey === 'audioSource'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                线上汇报或面试推荐选“双路”或“仅电脑系统声音”，即可直接识别腾讯会议里对方的提问；纯语音输入追问可选“仅我的麦克风”。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>停顿断句等待时长（{draft.vadSilenceMs} ms）</span>
                  <button type="button" onclick={() => toggleInfo('vadSilence')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">对方说完话后等待多久判定为提问结束</div>
              </div>
              <input
                type="range"
                min="700"
                max="3200"
                step="100"
                value={draft.vadSilenceMs}
                oninput={(e) => {
                  const next = clonePlain(draft);
                  next.vadSilenceMs = Number(e.currentTarget.value);
                  commit(next);
                }}
                class="w-36 accent-emerald-400"
              />
            </div>
            {#if openInfoKey === 'vadSilence'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                数值越大，越能容忍对方说话时的自然停顿与换气，避免把一个完整问题截断成两半；数值越小则响应越快。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>对方说完自动实时解答</span>
                  <button type="button" onclick={() => toggleInfo('autoVoiceAnswer')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">识别到对方完整提问后自动发给 AI，并自动弹出回答面板</div>
              </div>
              <input
                type="checkbox"
                checked={draft.autoVoiceAnswer ?? true}
                onchange={(e) => {
                  const next = clonePlain(draft);
                  next.autoVoiceAnswer = e.currentTarget.checked;
                  commit(next);
                }}
                class="accent-emerald-400 cursor-pointer"
              />
            </div>
            {#if openInfoKey === 'autoVoiceAnswer'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                开启后会自动跳过“你好”“听得见吗”等短寒暄，仅在对方说完完整问题时立刻触发解答；也可在回答面板顶部随时一键开关。
              </p>
            {/if}
          </div>

          {#if draft.sttEngine === 'custom_stt'}
            <div class="pt-2 border-t border-white/10 space-y-2">
              <div class="flex items-center justify-between text-[11px]">
                <span class="font-medium">国内 / 自定义云端语音配置（OpenAI 兼容接口）</span>
                {#if apiKeysConfigured.custom_stt}
                  <span class="text-[10px] font-mono text-emerald-300">已存密钥</span>
                {/if}
              </div>
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-1.5">
                <input
                  type="text"
                  value={draft.sttBaseUrl ?? 'https://api.siliconflow.cn/v1/audio/transcriptions'}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.sttBaseUrl = e.currentTarget.value.trim();
                    commit(next);
                  }}
                  placeholder="语音接口 URL（默认硅基流动）"
                  class="rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-100 outline-none focus:border-emerald-400/50"
                />
                <input
                  type="text"
                  value={draft.sttModel ?? 'FunAudioLLM/SenseVoiceSmall'}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.sttModel = e.currentTarget.value.trim();
                    commit(next);
                  }}
                  placeholder="语音模型名（默认 FunAudioLLM/SenseVoiceSmall）"
                  class="rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-100 outline-none focus:border-emerald-400/50"
                />
              </div>
              <div class="flex items-center gap-1.5">
                <input
                  type="password"
                  value={keyInputs.custom_stt ?? ''}
                  oninput={(e) => (keyInputs.custom_stt = e.currentTarget.value)}
                  onkeydown={(e) => {
                    if (e.key === 'Enter') saveKeyInput('custom_stt', '云端语音');
                  }}
                  placeholder={apiKeysConfigured.custom_stt ? '••••••••••••（输入新密钥以替换）' : '粘贴硅基流动或自定义语音 API 密钥'}
                  class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                />
                <button
                  type="button"
                  onclick={() => saveKeyInput('custom_stt', '云端语音')}
                  class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                >
                  保存
                </button>
              </div>
              <p class="text-[10px] text-slate-400">
                推荐使用硅基流动（siliconflow.cn）免费的 <span class="font-mono text-slate-300">FunAudioLLM/SenseVoiceSmall</span>，国内直连约 0.5 秒出中文且不占电脑 CPU。
              </p>
            </div>
          {/if}

          {#if draft.sttEngine === 'deepgram' || draft.sttEngine === 'azure_rest'}
            <div class="pt-2 border-t border-white/10 space-y-2">
              <div class="flex items-center justify-between text-[11px]">
                <span class="font-medium">云端语音 API 密钥（{draft.sttEngine === 'deepgram' ? 'Deepgram' : 'Azure 语音'}）</span>
                {#if draft.sttEngine === 'deepgram'}
                  {#if apiKeysConfigured.deepgram}
                    <span class="text-[10px] font-mono text-emerald-300">已存密钥</span>
                  {/if}
                {:else}
                  <span class="text-[10px] font-mono {apiKeysConfigured.azure_speech && apiKeysConfigured.azure_region ? 'text-emerald-300' : 'text-amber-300'}">
                    {apiKeysConfigured.azure_speech && apiKeysConfigured.azure_region
                      ? '密钥与区域已保存'
                      : apiKeysConfigured.azure_speech
                        ? '已存密钥 · 缺少区域'
                        : apiKeysConfigured.azure_region
                          ? '已存区域 · 缺少密钥'
                          : '需要配置密钥与区域'}
                  </span>
                {/if}
              </div>
              {#if draft.sttEngine === 'deepgram'}
                <div class="flex items-center gap-1.5">
                  <input
                    type="password"
                    value={keyInputs.deepgram ?? ''}
                    oninput={(e) => (keyInputs.deepgram = e.currentTarget.value)}
                    placeholder="粘贴 Deepgram API 密钥"
                    class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                  />
                  <button
                    type="button"
                    onclick={() => saveKeyInput('deepgram', 'Deepgram')}
                    class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                  >
                    保存
                  </button>
                </div>
              {:else}
                <div class="grid grid-cols-1 sm:grid-cols-2 gap-1.5">
                  <div class="flex items-center gap-1.5">
                    <input
                      type="password"
                      value={keyInputs.azure_speech ?? ''}
                      oninput={(e) => (keyInputs.azure_speech = e.currentTarget.value)}
                      placeholder="Azure 语音密钥"
                      class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                    />
                    <button
                      type="button"
                      onclick={() => saveKeyInput('azure_speech', 'Azure 语音')}
                      class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                    >
                      保存
                    </button>
                  </div>
                  <div class="flex items-center gap-1.5">
                    <input
                      type="text"
                      value={keyInputs.azure_region ?? ''}
                      oninput={(e) => (keyInputs.azure_region = e.currentTarget.value)}
                      placeholder="区域代码（如 eastus）"
                      class="flex-1 rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] font-mono text-slate-200 outline-none focus:border-emerald-400/50"
                    />
                    <button
                      type="button"
                      onclick={() => saveKeyInput('azure_region', 'Azure 区域')}
                      class="rounded-lg bg-white/10 hover:bg-emerald-500/25 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
                    >
                      保存
                    </button>
                  </div>
                </div>
              {/if}
            </div>
          {/if}

          <div class="pt-2 border-t border-white/10 space-y-2">
            <div class="flex items-center gap-1.5 font-medium">
              <span>本地离线语音模型（免密钥）</span>
              <button type="button" onclick={() => toggleInfo('whisperModels')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                <Info class="w-3.5 h-3.5" />
              </button>
            </div>
            {#if openInfoKey === 'whisperModels'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                只需下载一次即可在电脑本地完成离线转写。中文推荐 Small（约 190 MB）或 Large v3 Turbo（约 574 MB，精度更高）；Base（约 60 MB）仅支持英语。
              </p>
            {/if}
            {#each whisperModels as model (model.id)}
              <div class="flex items-center justify-between rounded-lg border border-white/10 bg-black/25 px-3 py-2">
                <div>
                  <div class="font-mono text-[11px] text-slate-200">
                    {model.id} <span class="text-slate-400">· 约 {model.approxMb} MB</span>
                  </div>
                  <div class="text-[10px] text-slate-400">{model.filename}</div>
                </div>
                <div class="flex items-center gap-2">
                  <button
                    type="button"
                    onclick={() => {
                      const next = clonePlain(draft);
                      next.whisperModel = model.id;
                      commit(next);
                    }}
                    class="rounded px-2 py-1 text-[10px] font-medium cursor-pointer {draft.whisperModel === model.id
                      ? 'bg-emerald-500/25 text-emerald-200'
                      : 'bg-white/10 text-slate-300'}"
                  >
                    {draft.whisperModel === model.id ? '已选用' : '选用'}
                  </button>
                  {#if model.installed}
                    <span class="text-[10px] font-mono text-emerald-300">已就绪</span>
                  {:else}
                    <button
                      type="button"
                      disabled={Boolean(downloadProgress && !downloadProgress.done && downloadProgress.status === 'downloading')}
                      onclick={() => onDownloadWhisper(model.id)}
                      class="inline-flex items-center gap-1 rounded bg-cyan-500/20 hover:bg-cyan-500/35 disabled:opacity-45 px-2 py-1 text-[10px] font-medium text-cyan-200 cursor-pointer"
                    >
                      <Download class="w-3 h-3" />
                      下载
                    </button>
                  {/if}
                </div>
              </div>
            {/each}

            {#if downloadProgress && (!downloadProgress.done || downloadProgress.status === 'error' || downloadProgress.status === 'cancelled')}
              <div class="rounded-lg border border-white/10 bg-black/30 p-2.5 space-y-2">
                <div class="flex items-center justify-between gap-2 text-[10px] font-mono">
                  <span class={downloadProgress.status === 'error' ? 'text-rose-300' : downloadProgress.status === 'paused' ? 'text-amber-300' : 'text-cyan-300'}>
                    {#if downloadProgress.status === 'error'}
                      下载失败（{downloadProgress.modelId}）：{downloadProgress.error ?? '未知错误'}
                    {:else if downloadProgress.status === 'cancelled'}
                      已取消下载 {downloadProgress.modelId}
                    {:else if downloadProgress.status === 'paused'}
                      已暂停 {downloadProgress.modelId} · {downloadProgress.percent}%
                    {:else}
                      正在下载 {downloadProgress.modelId}... {downloadProgress.percent}%
                      {#if downloadProgress.totalBytes}
                        （{(downloadProgress.downloadedBytes / 1048576).toFixed(1)} / {(downloadProgress.totalBytes / 1048576).toFixed(1)} MB）
                      {/if}
                    {/if}
                  </span>

                  {#if !downloadProgress.done}
                    <div class="flex items-center gap-1 shrink-0">
                      {#if downloadProgress.status === 'paused'}
                        <button
                          type="button"
                          onclick={() => onResumeDownload?.()}
                          class="inline-flex items-center gap-1 rounded bg-emerald-500/20 hover:bg-emerald-500/35 px-2 py-0.5 text-emerald-200 cursor-pointer"
                        >
                          <Play class="w-3 h-3" /> 继续
                        </button>
                      {:else}
                        <button
                          type="button"
                          onclick={() => onPauseDownload?.()}
                          class="inline-flex items-center gap-1 rounded bg-amber-500/20 hover:bg-amber-500/35 px-2 py-0.5 text-amber-200 cursor-pointer"
                        >
                          <Pause class="w-3 h-3" /> 暂停
                        </button>
                      {/if}
                      <button
                        type="button"
                        onclick={() => onCancelDownload?.()}
                        class="inline-flex items-center gap-1 rounded bg-rose-500/20 hover:bg-rose-500/35 px-2 py-0.5 text-rose-200 cursor-pointer"
                      >
                        <X class="w-3 h-3" /> 取消
                      </button>
                    </div>
                  {/if}
                </div>
                {#if !downloadProgress.done}
                  <div class="h-1.5 w-full rounded-full bg-white/10 overflow-hidden">
                    <div class="h-full {downloadProgress.status === 'paused' ? 'bg-amber-400' : 'bg-cyan-400'} transition-all" style="width: {downloadProgress.percent}%"></div>
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        </div>
      {:else if activeTab === 'skills'}
        <div class="space-y-3 rounded-xl border border-white/10 bg-white/[0.03] p-3.5">
          <div class="flex items-center justify-between">
            <div>
              <div class="flex items-center gap-1.5 font-medium">
                <span>默认回答模式</span>
                <button type="button" onclick={() => toggleInfo('defaultSkill')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                  <Info class="w-3.5 h-3.5" />
                </button>
              </div>
              <div class="text-[11px] text-slate-400">决定 OpenCluely 生成回答的风格与结构</div>
            </div>
            <DropdownMenu
              compact={false}
              align="right"
              value={draft.activeSkill}
              options={BUILTIN_SKILLS.map((s) => ({ id: s.id, label: s.name }))}
              onSelect={(id) => {
                const next = clonePlain(draft);
                next.activeSkill = id;
                commit(next);
              }}
            />
          </div>
          {#if openInfoKey === 'defaultSkill'}
            <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
              用于设定默认回答风格（算法编程、系统设计、行为面试、选择题或通用汇报会议等），普通提问在任意模式下均可正常回答。
            </p>
          {/if}

          <div class="flex items-center justify-between">
            <div>
              <div class="flex items-center gap-1.5 font-medium">
                <span>首选编程语言</span>
                <button type="button" onclick={() => toggleInfo('codingLang')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                  <Info class="w-3.5 h-3.5" />
                </button>
              </div>
              <div class="text-[11px] text-slate-400">支持 14 种主流编程语言</div>
            </div>
            <DropdownMenu
              compact={false}
              align="right"
              value={draft.codingLanguage}
              options={CODING_LANGUAGES.map((l) => ({ id: l.id, label: l.label }))}
              onSelect={(id) => {
                const next = clonePlain(draft);
                next.codingLanguage = id;
                commit(next);
              }}
            />
          </div>
          {#if openInfoKey === 'codingLang'}
            <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
              当需要输出代码示例时默认使用的语言（若题目明确指定其他语言则以题目为准）。
            </p>
          {/if}

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-1.5">
                <div>
                  <div class="flex items-center gap-1.5 font-medium">
                    <span>本地极速屏幕文字识别 (OCR)</span>
                    <button type="button" onclick={() => toggleInfo('ocrFast')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                      <Info class="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <div class="text-[11px] text-slate-400">优先在本地（&lt;60ms）提取屏幕文字，减少上传图片</div>
                </div>
              </div>
              <input
                type="checkbox"
                checked={draft.ocrPreferTextFastPath}
                onchange={(e) => {
                  const next = clonePlain(draft);
                  next.ocrPreferTextFastPath = e.currentTarget.checked;
                  commit(next);
                }}
                class="accent-emerald-400 cursor-pointer"
              />
            </div>
            {#if openInfoKey === 'ocrFast'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                先在本地直接识别屏幕文字再发给 AI，速度更快且更省流量；关闭后将始终直接上传整张截图（适合图表丰富的 PPT）。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>自动监测屏幕变化</span>
                  <span class="rounded bg-amber-500/20 border border-amber-400/30 px-1.5 py-0.5 text-[9px] font-mono uppercase tracking-wider text-amber-200">
                    实验功能
                  </span>
                  <button type="button" onclick={() => toggleInfo('liveWatch')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看工作原理">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">定时检测画面变化并自动解答（精确控制建议用手动截屏/框选）</div>
              </div>
              <input
                type="checkbox"
                checked={draft.liveWatchEnabled}
                onchange={(e) => {
                  const next = clonePlain(draft);
                  next.liveWatchEnabled = e.currentTarget.checked;
                  commit(next);
                }}
                class="accent-emerald-400 cursor-pointer"
              />
            </div>
            {#if openInfoKey === 'liveWatch'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                原理说明：每 2.5 秒采样检测一次桌面像素变化，画面变动时自动触发识字与解答。切屏或闪烁也可能误触发，日常建议用手动截屏 (Ctrl+Shift+S) 或框选 (Ctrl+Shift+A)。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>自动输入速度（{draft.typerWpm} WPM）</span>
                  <button type="button" onclick={() => toggleInfo('typerWpm')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">控制模拟人工将代码输入到编辑器的打字速度</div>
              </div>
              <input
                type="range"
                min="40"
                max="180"
                step="4"
                value={draft.typerWpm}
                oninput={(e) => {
                  const next = clonePlain(draft);
                  next.typerWpm = Number(e.currentTarget.value);
                  commit(next);
                }}
                class="w-36 accent-emerald-400"
              />
            </div>
            {#if openInfoKey === 'typerWpm'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                控制点击“输入”按钮后的模拟打字速度，调低速度可使实时敲代码看起来更自然。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between gap-4">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>自动输入倒计时（{draft.typerDelaySecs === 0 ? '立即开始' : `${draft.typerDelaySecs}秒`}）</span>
                  <button type="button" onclick={() => toggleInfo('typerDelay')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">开始输入前的缓冲倒计时，方便你把光标切回编辑器</div>
              </div>
              <input
                type="range"
                min="0"
                max="15"
                step="1"
                value={draft.typerDelaySecs}
                oninput={(e) => {
                  const next = clonePlain(draft);
                  next.typerDelaySecs = Number(e.currentTarget.value);
                  commit(next);
                }}
                class="w-36 accent-emerald-400"
              />
            </div>
            {#if openInfoKey === 'typerDelay'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                点击“输入”后会在回答面板顶部显示倒计时（默认 5 秒），设为 0 秒则立即开始输入。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>适配编辑器自动缩进</span>
                  <button type="button" onclick={() => toggleInfo('trimIndent')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">避免自动输入到 IDE 时出现多余缩进空格</div>
              </div>
              <input
                type="checkbox"
                checked={draft.typerTrimIndent}
                onchange={(e) => {
                  const next = clonePlain(draft);
                  next.typerTrimIndent = e.currentTarget.checked;
                  commit(next);
                }}
                class="accent-emerald-400 cursor-pointer"
              />
            </div>
            {#if openInfoKey === 'trimIndent'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                VS Code、力扣等编辑器换行后会自动补空格。开启后，OpenCluely 会在每次换行时清除猜测缩进并输入精确空格，保证 Python 与花括号语言对齐无误。
              </p>
            {/if}
          </div>

          <div class="space-y-1.5 pt-1">
            <div class="flex items-center justify-between">
              <div>
                <div class="flex items-center gap-1.5 font-medium">
                  <span>按键逐字输入模式</span>
                  <span class="rounded bg-amber-500/20 border border-amber-400/30 px-1.5 py-0.5 text-[9px] font-mono uppercase tracking-wider text-amber-200">
                    实验功能
                  </span>
                  <button type="button" onclick={() => toggleInfo('tapType')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看工作原理">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <div class="text-[11px] text-slate-400">在代码侧栏显示“逐字”勾选框，你每按任意键即输出代码下一个字符</div>
              </div>
              <input
                type="checkbox"
                checked={draft.typerTapEnabled}
                onchange={(e) => {
                  const next = clonePlain(draft);
                  next.typerTapEnabled = e.currentTarget.checked;
                  commit(next);
                }}
                class="accent-emerald-400 cursor-pointer"
              />
            </div>
            {#if openInfoKey === 'tapType'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                原理说明：启用并在代码侧栏勾选“逐字”后，Windows 会临时拦截普通字母、数字和空格键（放行 Ctrl/Alt/Win 快捷键），每敲一下输出一个字符，完全跟随你的手速。按 Esc 或取消勾选即可随时停止。
              </p>
            {/if}
          </div>

          <div class="pt-3 border-t border-white/10 space-y-2">
            <div class="flex items-center gap-1.5 font-medium">
              <span>个人背景 / 汇报资料上下文（可选）</span>
              <button type="button" onclick={() => toggleInfo('profile')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                <Info class="w-3.5 h-3.5" />
              </button>
            </div>
            {#if openInfoKey === 'profile'}
              <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                仅保存在你自己的电脑上，供 AI 结合你的汇报内容、项目数据或个人履历生成贴合实际的回答。也可直接将 .txt / .md 文件拖入此窗口导入。
              </p>
            {/if}
            <input
              type="text"
              bind:value={profileDraft.targetRole}
              placeholder="汇报主题 / 角色定位（例如：Q4 产品增长项目汇报 / 架构评审）"
              class="w-full rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] text-slate-100 outline-none focus:border-emerald-400/50"
            />
            <textarea
              rows="3"
              bind:value={profileDraft.resumeSummary}
              placeholder="粘贴你的个人简历亮点、核心项目与技术栈（严格保存在本地）..."
              class="w-full rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] text-slate-100 outline-none focus:border-emerald-400/50 resize-none"
            ></textarea>
            <textarea
              rows="3"
              bind:value={profileDraft.jobDescription}
              placeholder="粘贴目标岗位 JD / 面试职责与技能要求（可选，帮助 AI 精准贴合岗位重点）..."
              class="w-full rounded-lg border border-white/10 bg-black/35 px-2.5 py-1.5 text-[11px] text-slate-100 outline-none focus:border-emerald-400/50 resize-none"
            ></textarea>
            <button
              type="button"
              onclick={() => onSaveProfile(clonePlain(profileDraft))}
              class="rounded-lg bg-emerald-500/20 hover:bg-emerald-500/35 px-3 py-1 text-[11px] font-medium text-emerald-200 cursor-pointer"
            >
              保存本地资料
            </button>
          </div>
        </div>
      {:else if activeTab === 'stealth'}
        <div class="space-y-3">
          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3.5 space-y-3">
            <div class="space-y-1.5">
              <div class="flex items-center justify-between">
                <div>
                  <div class="flex items-center gap-1.5 font-medium">
                    <span>共享屏幕与录屏隐身</span>
                    <button type="button" onclick={() => toggleInfo('hideShare')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                      <Info class="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <div class="text-[11px] text-slate-400">在腾讯会议、Zoom、Teams、Meet、Discord 与 OBS 中不可见</div>
                </div>
                <input
                  type="checkbox"
                  checked={draft.stealth.excludeFromCapture}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.stealth.excludeFromCapture = e.currentTarget.checked;
                    commit(next);
                  }}
                  class="accent-emerald-400 cursor-pointer"
                />
              </div>
              {#if openInfoKey === 'hideShare'}
                <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                  你自己在屏幕上可以正常看到 OpenCluely，而观看共享屏幕或录屏画面的人只能看到它后方的桌面和 PPT 内容。
                </p>
              {/if}
            </div>

            <div class="space-y-1.5">
              <div class="flex items-center justify-between">
                <div>
                  <div class="flex items-center gap-1.5 font-medium">
                    <span>纯色不透明背景（高兼容性）</span>
                    <button type="button" onclick={() => toggleInfo('solidMode')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                      <Info class="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <div class="text-[11px] text-slate-400">关闭半透明毛玻璃特效以获得更好的文字清晰度与兼容性</div>
                </div>
                <input
                  type="checkbox"
                  checked={draft.stealth.opaqueMode}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.stealth.opaqueMode = e.currentTarget.checked;
                    commit(next);
                  }}
                  class="accent-emerald-400 cursor-pointer"
                />
              </div>
              {#if openInfoKey === 'solidMode'}
                <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                  将半透明毛玻璃切换为深色纯色面板，文字对比度更高，同时继续保持共享屏幕隐身保护。
                </p>
              {/if}
            </div>

            <div class="space-y-1.5">
              <div class="flex items-center justify-between">
                <div>
                  <div class="flex items-center gap-1.5 font-medium">
                    <span>不抢占键盘与窗口焦点</span>
                    <button type="button" onclick={() => toggleInfo('keepFocus')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                      <Info class="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <div class="text-[11px] text-slate-400">点击悬浮条按钮时不会切走当前 PPT 或浏览器焦点</div>
                </div>
                <input
                  type="checkbox"
                  checked={draft.stealth.nonActivating}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.stealth.nonActivating = e.currentTarget.checked;
                    commit(next);
                  }}
                  class="accent-emerald-400 cursor-pointer"
                />
              </div>
              {#if openInfoKey === 'keepFocus'}
                <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                  点击工具栏按钮时保持当前演示文档、浏览器或编辑器处于激活状态，既不打断翻页也不会触发切屏提示。
                </p>
              {/if}
            </div>

            <div class="space-y-1.5">
              <div class="flex items-center justify-between">
                <div>
                  <div class="flex items-center gap-1.5 font-medium">
                    <span>鼠标穿透悬浮窗</span>
                    <button type="button" onclick={() => toggleInfo('clickThrough')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                      <Info class="w-3.5 h-3.5" />
                    </button>
                  </div>
                  <div class="text-[11px] text-slate-400">鼠标点击直接穿透悬浮条和回答面板操作底层窗口</div>
                </div>
                <input
                  type="checkbox"
                  checked={draft.stealth.clickThrough}
                  onchange={(e) => {
                    const next = clonePlain(draft);
                    next.stealth.clickThrough = e.currentTarget.checked;
                    commit(next);
                  }}
                  class="accent-amber-400 cursor-pointer"
                />
              </div>
              {#if openInfoKey === 'clickThrough'}
                <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                  开启后无需挪开悬浮窗即可直接点击其后方的 PPT 或网页按钮。随时按 Alt+A 可关闭穿透；设置窗口始终可点击。
                </p>
              {/if}
            </div>

            {#if !draft.stealth.opaqueMode}
              <div class="flex items-center justify-between gap-4">
                <div class="flex items-center gap-1.5">
                  <Eye class="w-3.5 h-3.5 text-slate-400" />
                  <span class="font-medium">窗口不透明度（{Math.round(draft.stealth.opacity * 100)}%）</span>
                  <button type="button" onclick={() => toggleInfo('opacity')} class="text-slate-400 hover:text-emerald-300 cursor-pointer" title="查看说明">
                    <Info class="w-3.5 h-3.5" />
                  </button>
                </div>
                <input
                  type="range"
                  min="0.35"
                  max="0.98"
                  step="0.03"
                  value={draft.stealth.opacity}
                  oninput={(e) => {
                    const next = clonePlain(draft);
                    next.stealth.opacity = Number(e.currentTarget.value);
                    commit(next);
                  }}
                  class="w-36 accent-emerald-400"
                />
              </div>
              {#if openInfoKey === 'opacity'}
                <p class="text-[10px] text-emerald-200/90 bg-emerald-500/10 rounded-lg px-2.5 py-1.5">
                  数值越低越透明，方便透视后方 PPT 内容；数值越高文字对比度更清晰，便于快速扫读答案。
                </p>
              {/if}
            {/if}
          </div>

          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3">
            <div class="text-[11px] font-semibold uppercase tracking-wider text-slate-400 mb-2">
              全局快捷键
            </div>
            <div class="grid grid-cols-2 gap-x-4 gap-y-1.5 text-[11px]">
              {#each GLOBAL_SHORTCUTS as sc (sc.keys)}
                <div class="flex items-center justify-between">
                  <span class="text-slate-300">{sc.action}</span>
                  <kbd class="font-mono text-[10px] px-1.5 py-0.5 rounded bg-white/10 text-emerald-200">{sc.keys}</kbd>
                </div>
              {/each}
            </div>
          </div>
        </div>
      {:else if activeTab === 'logs'}
        <div class="space-y-3">
          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3.5 space-y-2">
            <div class="text-[11px] font-semibold uppercase tracking-wider text-emerald-300">
              快速上手指南（从 0 到 10 使用流程）
            </div>
            <ol class="list-decimal list-inside space-y-1 text-[11px] text-slate-300 leading-relaxed">
              <li><strong class="text-white">配置 AI 模型</strong>：在<em>「AI 模型」</em>中填入 DeepSeek（兼容接口 <span class="font-mono">https://api.deepseek.com/v1</span>）、Gemini、OpenRouter 或本地 Ollama，并点击<strong class="text-white">测试</strong>。</li>
              <li><strong class="text-white">选择模式与拖拽定位</strong>：直接在悬浮条切换“通用与汇报会议”等模式；按住悬浮条空白处可自由拖到屏幕任意位置。</li>
              <li><strong class="text-white">全屏截屏 (<kbd class="font-mono">Ctrl+Shift+S</kbd>)</strong> 或 <strong class="text-white">区域框选 (<kbd class="font-mono">Ctrl+Shift+A</kbd>)</strong>：自动打开回答面板分析当前画面，纯净代码会单独归类在右侧代码侧栏。</li>
              <li><strong class="text-white">实时语音监听 (<kbd class="font-mono">Alt+R</kbd> 或点击麦克风图标)</strong>：同时监听会议声音与麦克风，在当前对话中实时显示字幕并生成回答。</li>
              <li><strong class="text-white">连续上下文对话</strong>：截屏、框选、语音、拖入文件和手动追问全部保留在当前对话中，可通过顶部 <strong class="text-white">&lt; &gt;</strong> 随时切换历史对话。</li>
              <li><strong class="text-white">代码自动输入</strong>：在右侧代码侧栏点击<strong class="text-white">输入</strong>，并可通过<strong class="text-white">开始 / 暂停 / 停止</strong>（或 <kbd class="font-mono">Esc</kbd>）随时控制。</li>
            </ol>
          </div>

          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3.5 flex items-center justify-between gap-3 flex-wrap">
            <div>
              <div class="text-xs font-medium text-slate-100">引导向导与恢复默认</div>
              <div class="text-[11px] text-slate-400">重新打开首次使用引导，或将全部应用偏好恢复为出厂默认值。</div>
            </div>
            <div class="flex items-center gap-2">
              {#if onRestartOnboarding}
                <button
                  type="button"
                  onclick={() => onRestartOnboarding?.()}
                  class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/30 px-2.5 py-1.5 text-[11px] font-medium text-emerald-100 cursor-pointer"
                >
                  <Sparkles class="w-3.5 h-3.5" />
                  重新打开引导页
                </button>
              {/if}
              {#if onResetDefaults}
                <button
                  type="button"
                  onclick={handleResetDefaults}
                  class="inline-flex items-center gap-1.5 rounded-lg bg-white/10 hover:bg-white/20 px-2.5 py-1.5 text-[11px] font-medium text-slate-100 cursor-pointer"
                >
                  <RotateCcw class="w-3.5 h-3.5" />
                  恢复全部默认设置
                </button>
              {/if}
            </div>
          </div>

          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3.5 space-y-2.5">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div class="text-[11px] font-semibold uppercase tracking-wider text-slate-300">
                运行诊断日志（{filteredLogs.length}）
              </div>
              <div class="flex items-center gap-1">
                {#each ['ALL', 'ERROR', 'WARN', 'INFO'] as lvl (lvl)}
                  <button
                    type="button"
                    onclick={() => (logFilter = lvl as typeof logFilter)}
                    class="rounded px-2 py-0.5 text-[10px] font-mono cursor-pointer {logFilter === lvl
                      ? 'bg-emerald-500/25 text-emerald-200'
                      : 'bg-white/5 text-slate-400 hover:text-slate-200'}"
                  >
                    {lvl}
                  </button>
                {/each}
                <button
                  type="button"
                  onclick={() => onRefreshLogs?.()}
                  class="rounded p-1 bg-white/5 hover:bg-white/15 text-slate-300 cursor-pointer"
                  title="刷新日志"
                >
                  <RefreshCw class="w-3 h-3" />
                </button>
                <button
                  type="button"
                  onclick={() => {
                    const dump = filteredLogs
                      .map((l) => `[${new Date(l.timestampMs).toISOString()}] [${l.level}] [${l.source}] ${l.message}`)
                      .join('\n');
                    onCopyText?.(dump || '暂无日志记录');
                  }}
                  class="rounded px-2 py-0.5 text-[10px] bg-white/5 hover:bg-white/15 text-slate-300 cursor-pointer"
                >
                  复制
                </button>
                <button
                  type="button"
                  onclick={() => onClearLogs?.()}
                  class="rounded p-1 bg-rose-500/15 hover:bg-rose-500/30 text-rose-300 cursor-pointer"
                  title="清空日志"
                >
                  <Trash2 class="w-3 h-3" />
                </button>
              </div>
            </div>

            <div class="max-h-52 overflow-y-auto hud-scroll rounded-lg border border-white/10 bg-black/45 p-2 font-mono text-[10px] space-y-1 select-text">
              {#if filteredLogs.length === 0}
                <div class="text-slate-500 py-4 text-center">当前筛选条件下暂无日志记录。</div>
              {:else}
                {#each filteredLogs.slice().reverse() as log (log.id)}
                  <div class="leading-snug break-all">
                    <span class="text-slate-500">{new Date(log.timestampMs).toLocaleTimeString()}</span>
                    <span class="mx-1 {log.level === 'ERROR' ? 'text-rose-400' : log.level === 'WARN' ? 'text-amber-300' : 'text-emerald-300'}">[{log.level}]</span>
                    <span class="text-slate-400">{log.source}:</span>
                    <span class="text-slate-200 ml-1">{log.message}</span>
                  </div>
                {/each}
              {/if}
            </div>
          </div>
        </div>
      {:else if activeTab === 'about'}
        <div class="space-y-3.5">
          <!-- @OpenCluely V2 App Card -->
          <div class="rounded-2xl border border-emerald-400/20 bg-gradient-to-br from-emerald-500/12 via-white/[0.02] to-cyan-500/10 p-4 space-y-3">
            <div class="flex items-start justify-between gap-3 flex-wrap">
              <div class="flex items-center gap-3">
                <div class="h-10 w-10 rounded-xl bg-emerald-500/20 border border-emerald-400/35 flex items-center justify-center shrink-0">
                  <Sparkles class="w-5 h-5 text-emerald-300" />
                </div>
                <div>
                  <div class="flex items-center gap-2">
                    <h2 class="text-sm font-semibold text-white">@OpenCluely V2 中文版</h2>
                    <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/20 text-emerald-200">
                      v{updateState?.currentVersion ?? '2.0.4'}
                    </span>
                    <span class="text-[10px] font-mono px-2 py-0.5 rounded-full bg-white/10 text-slate-300">
                      Windows x64
                    </span>
                  </div>
                  <p class="text-[11px] text-slate-300 mt-0.5">
                    100% 开源私密、共享屏幕隐身的桌面 AI 副驾驶，零遥测、免云端账号。
                  </p>
                </div>
              </div>

              {#if githubStats}
                <button
                  type="button"
                  onclick={() => onOpenUrl?.(githubStats.repoUrl)}
                  class="inline-flex items-center gap-2 rounded-full border border-white/15 bg-black/35 hover:bg-black/55 px-3 py-1 text-[10px] font-mono text-slate-200 cursor-pointer"
                >
                  <span class="inline-flex items-center gap-1 text-amber-300">
                    <Star class="w-3 h-3 fill-amber-300" />
                    {githubStats.stars.toLocaleString()} 星标
                  </span>
                  <span class="text-slate-600">·</span>
                  <span class="inline-flex items-center gap-1 text-emerald-300">
                    <Download class="w-3 h-3" />
                    {githubStats.downloads.toLocaleString()} 次下载
                  </span>
                </button>
              {/if}
            </div>

            <div class="grid grid-cols-2 gap-2 text-[11px] text-slate-300">
              <div class="rounded-lg border border-white/10 bg-black/25 px-3 py-2">
                <span class="font-medium text-white">防共享隐身悬浮窗：</span>在腾讯会议、Zoom、Meet、Teams、Discord 和 OBS 中自动隐藏且不抢占焦点。
              </div>
              <div class="rounded-lg border border-white/10 bg-black/25 px-3 py-2">
                <span class="font-medium text-white">离线语音与识屏：</span>本地 Whisper 双路语音识别 + 极速 Windows OCR + 独立代码侧栏与自动输入。
              </div>
            </div>
          </div>

          <!-- Software Updates -->
          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-4 space-y-2.5">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div>
                <div class="text-xs font-semibold text-white">软件更新</div>
                <div class="text-[11px] text-slate-400">
                  {#if updateState?.status === 'available'}
                    发现新版本 <span class="font-mono text-emerald-300">v{updateState.availableVersion}</span>，可立即安装。
                  {:else if updateState?.status === 'downloading'}
                    正在下载 <span class="font-mono text-emerald-300">v{updateState.availableVersion}</span>（{updateState.percent}% · {(updateState.downloadedBytes / (1024 * 1024)).toFixed(1)}{updateState.totalBytes ? ` / ${(updateState.totalBytes / (1024 * 1024)).toFixed(1)}` : ''} MB）
                  {:else if updateState?.status === 'installing'}
                    正在安装 <span class="font-mono text-emerald-300">v{updateState.availableVersion}</span> 并即将重启...
                  {:else if updateState?.status === 'up_to_date'}
                    当前已是最新版本（<span class="font-mono text-slate-200">v{updateState.currentVersion}</span>）。
                  {:else if updateState?.status === 'checking'}
                    正在检查 GitHub Releases 是否有新版本...
                  {:else if updateState?.status === 'error'}
                    <span class="text-rose-300">{updateState.error}</span>
                  {:else}
                    当前已安装版本：<span class="font-mono text-slate-200">v{updateState?.currentVersion ?? '2.0.4'}</span>。
                  {/if}
                </div>
              </div>

              <div class="flex items-center gap-2 shrink-0">
                {#if updateState?.status === 'available' && onInstallUpdate}
                  <button
                    type="button"
                    onclick={() => onInstallUpdate?.()}
                    class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/35 px-3 py-1.5 text-[11px] font-medium text-emerald-100 cursor-pointer"
                  >
                    <Download class="w-3.5 h-3.5 text-emerald-300" />
                    安装 v{updateState.availableVersion} 并重启
                  </button>
                {:else if updateState?.status === 'downloading' && updateState.canCancel && onCancelUpdate}
                  <button
                    type="button"
                    onclick={() => onCancelUpdate?.()}
                    class="inline-flex items-center gap-1.5 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/30 px-3 py-1.5 text-[11px] font-medium text-rose-200 cursor-pointer"
                  >
                    <X class="w-3.5 h-3.5" />
                    取消下载
                  </button>
                {/if}
                {#if onCheckForUpdate}
                  <button
                    type="button"
                    disabled={updateState?.status === 'checking' || updateState?.status === 'downloading' || updateState?.status === 'installing'}
                    onclick={() => onCheckForUpdate?.()}
                    class="inline-flex items-center gap-1.5 rounded-lg bg-white/10 hover:bg-white/20 disabled:opacity-50 px-3 py-1.5 text-[11px] font-medium text-slate-100 cursor-pointer disabled:cursor-not-allowed"
                  >
                    <RefreshCw class="w-3.5 h-3.5 {updateState?.status === 'checking' ? 'animate-spin' : ''}" />
                    {updateState?.status === 'checking' ? '检查中...' : '检查更新'}
                  </button>
                {/if}
              </div>
            </div>

            {#if updateState?.status === 'downloading'}
              <div class="h-1.5 w-full rounded-full bg-white/10 overflow-hidden">
                <div
                  class="h-full bg-emerald-400 transition-all duration-150"
                  style="width: {updateState.percent}%"
                ></div>
              </div>
            {/if}

            {#if updateState?.status === 'available' && updateState.releaseNotes}
              <div class="rounded-lg border border-white/10 bg-black/30 p-2.5 text-[11px] text-slate-300 whitespace-pre-wrap max-h-28 overflow-y-auto">
                {updateState.releaseNotes}
              </div>
            {/if}
          </div>

          <!-- Author Card (@TechyCSR) -->
          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-4 space-y-2.5">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div>
                <div class="text-[10px] font-mono uppercase tracking-wider text-emerald-300">原作者与维护者</div>
                <div class="text-sm font-semibold text-white mt-0.5">@TechyCSR</div>
              </div>
              <span class="text-[10px] font-mono px-2 py-0.5 rounded bg-white/10 text-slate-300">开源作者</span>
            </div>
            <p class="text-[11px] text-slate-300 leading-relaxed">
              由 <strong class="text-white">@TechyCSR</strong> 基于 Rust、Tauri 与 Svelte 打造和维护，专注轻量、私密、本地优先的桌面 AI 工具。
            </p>
            <div class="flex items-center gap-2 flex-wrap pt-0.5">
              <button
                type="button"
                onclick={() => onOpenUrl?.('https://techycsr.dev')}
                class="rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/30 px-3 py-1.5 text-[11px] font-medium text-emerald-100 cursor-pointer"
              >
                主页 · techycsr.dev
              </button>
              <button
                type="button"
                onclick={() => onOpenUrl?.('https://github.com/TechyCSR')}
                class="rounded-lg bg-white/10 hover:bg-white/20 px-3 py-1.5 text-[11px] font-medium text-slate-100 cursor-pointer"
              >
                GitHub · @TechyCSR
              </button>
              <button
                type="button"
                onclick={() => onOpenUrl?.('https://github.com/TechyCSR/OpenCluely')}
                class="rounded-lg bg-white/10 hover:bg-white/20 px-3 py-1.5 text-[11px] font-medium text-slate-100 cursor-pointer"
              >
                OpenCluely 仓库
              </button>
              <button
                type="button"
                onclick={() => onOpenUrl?.('https://x.com/OpenCluely')}
                class="rounded-lg bg-white/10 hover:bg-white/20 px-3 py-1.5 text-[11px] font-medium text-slate-100 cursor-pointer"
              >
                X · @OpenCluely
              </button>
            </div>
          </div>

          <!-- Windows Compatibility Notes -->
          <div class="rounded-xl border border-white/10 bg-white/[0.03] p-3.5 space-y-1.5 text-[11px] text-slate-400">
            <div class="text-[10px] font-semibold uppercase tracking-wider text-slate-300">Windows 使用说明</div>
            <p>
              <strong class="text-slate-200">管理员权限窗口：</strong>Windows 安全策略会阻止普通程序向管理员权限窗口模拟自动输入。若被拦截，OpenCluely 会自动将代码复制到剪贴板，直接按 <kbd class="font-mono text-slate-200">Ctrl+V</kbd> 粘贴即可。
            </p>
            <p>
              <strong class="text-slate-200">SmartScreen 提示：</strong>未购买商业代码签名的开源安装包首次运行时，Windows 可能会弹窗拦截，点击<em>“更多信息 → 仍要运行”</em>即可正常安装。
            </p>
          </div>
        </div>
      {:else if activeTab === 'kb'}
        <div class="space-y-3">
          <div class="rounded-xl border border-emerald-400/20 bg-emerald-500/[0.05] p-3 space-y-2.5">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <div>
                <div class="text-xs font-semibold text-emerald-100">
                  软件测试本地毫秒级知识库（共 {kbSnapshot.cards.length} 张卡片）
                </div>
                <p class="text-[11px] text-slate-300 mt-0.5">
                  面试官说话中即可 &lt;1ms 亮出记忆锚点，并把命中卡片注入 User Prompt（保持 System Prompt 静态吃满 DeepSeek 缓存）。内置测试术语同音纠偏。
                </p>
              </div>
              <div class="flex items-center gap-2 shrink-0">
                <label class="inline-flex items-center gap-1.5 text-[11px] text-slate-200 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={draft.kbEnabled ?? true}
                    onchange={(e) => {
                      draft.kbEnabled = e.currentTarget.checked;
                      onSave(clonePlain(draft));
                    }}
                    class="accent-emerald-400 cursor-pointer"
                  />
                  <span>启用知识库</span>
                </label>
                <button
                  type="button"
                  onclick={() => {
                    draft.answerStyle =
                      (draft.answerStyle ?? 'compact') === 'flashcard' ? 'compact' : 'flashcard';
                    onSave(clonePlain(draft));
                  }}
                  class="rounded-md border px-2 py-1 text-[10px] font-medium cursor-pointer {(draft.answerStyle ?? 'compact') === 'flashcard'
                    ? 'bg-amber-500/20 border-amber-400/35 text-amber-200'
                    : 'bg-white/10 border-white/15 text-slate-200 hover:bg-white/15'}"
                >
                  排版：{(draft.answerStyle ?? 'compact') === 'flashcard' ? '防扫眼极简闪卡' : '标准一屏口述'}
                </button>
              </div>
            </div>

            {#if kbSnapshot.warning}
              <div class="rounded-lg border border-amber-400/30 bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-200">
                {kbSnapshot.warning}
              </div>
            {/if}
            {#if kbStatus}
              <div class="rounded-lg border border-emerald-400/30 bg-emerald-500/15 px-2.5 py-1.5 text-[11px] text-emerald-100">
                {kbStatus}
              </div>
            {/if}

            <!-- Live <1ms Hit Tester -->
            <div class="flex items-center gap-1.5">
              <input
                type="text"
                bind:value={kbTestQuery}
                onkeydown={(e) => {
                  if (e.key === 'Enter') void handleRunKbTest();
                }}
                placeholder="输入问题或语音同音词测试毫秒命中（例如：派泰斯特 fixture / 买塞阔索引失效）..."
                class="flex-1 rounded-lg bg-black/40 border border-white/15 px-2.5 py-1.5 text-[11px] text-slate-100 placeholder:text-slate-500 outline-none focus:border-emerald-400/50"
              />
              <button
                type="button"
                onclick={() => void handleRunKbTest()}
                class="rounded-lg bg-emerald-500/25 hover:bg-emerald-500/35 border border-emerald-400/35 px-2.5 py-1.5 text-[11px] font-medium text-emerald-100 cursor-pointer shrink-0"
              >
                测试命中
              </button>
            </div>

            {#if kbTestHits.length > 0}
              <div class="space-y-1.5 pt-1">
                {#each kbTestHits as hit (hit.id)}
                  <div class="rounded-lg border border-cyan-400/25 bg-cyan-950/35 px-2.5 py-1.5 space-y-0.5">
                    <div class="flex items-center justify-between gap-2 text-[10px]">
                      <span class="font-semibold text-cyan-200">[{hit.category}] {hit.title}</span>
                      <span class="font-mono text-emerald-300 shrink-0">分值 {hit.score.toFixed(1)}</span>
                    </div>
                    <div class="text-[11px] text-slate-200">{hit.quickCue}</div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>

          <!-- Actions Bar -->
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <input
              type="text"
              bind:value={kbFilter}
              placeholder="筛选卡片标题 / 分类 / 关键词..."
              class="flex-1 min-w-[180px] rounded-lg bg-black/35 border border-white/15 px-2.5 py-1.5 text-[11px] text-slate-100 placeholder:text-slate-500 outline-none focus:border-emerald-400/50"
            />
            <div class="flex items-center gap-1.5 shrink-0">
              <button
                type="button"
                onclick={startNewKbCard}
                class="inline-flex items-center gap-1 rounded-lg bg-emerald-500/20 hover:bg-emerald-500/30 border border-emerald-400/30 px-2.5 py-1.5 text-[11px] font-medium text-emerald-100 cursor-pointer"
              >
                <Plus class="w-3.5 h-3.5" />
                <span>新建卡片</span>
              </button>
              <button
                type="button"
                onclick={() => (kbShowImport = !kbShowImport)}
                class="rounded-lg bg-white/10 hover:bg-white/15 border border-white/10 px-2.5 py-1.5 text-[11px] font-medium text-slate-200 cursor-pointer"
              >
                导入 Markdown
              </button>
              {#if onResetKbPresets}
                <button
                  type="button"
                  onclick={async () => {
                    await onResetKbPresets();
                    kbStatus = '已恢复软件测试 24 张默认预设卡片';
                    setTimeout(() => {
                      kbStatus = null;
                    }, 3000);
                  }}
                  class="rounded-lg bg-white/5 hover:bg-white/15 border border-white/10 px-2 py-1.5 text-[11px] text-slate-300 cursor-pointer"
                  title="恢复软件测试默认预设卡片"
                >
                  恢复默认预设
                </button>
              {/if}
            </div>
          </div>

          {#if kbShowImport}
            <div class="rounded-xl border border-cyan-400/25 bg-black/35 p-3 space-y-2">
              <div class="flex items-center justify-between gap-2">
                <span class="text-[11px] font-semibold text-cyan-200">按 Markdown ## / ### 标题批量导入笔记</span>
                <input
                  type="text"
                  bind:value={kbImportCategory}
                  placeholder="默认分类（如：简历项目）"
                  class="w-36 rounded bg-black/40 border border-white/15 px-2 py-1 text-[11px] text-slate-100 outline-none"
                />
              </div>
              <textarea
                bind:value={kbImportText}
                rows="5"
                placeholder="## 项目一：电商接口自动化&#10;负责订单和支付核心链路接口自动化，使用 Pytest + Allure..."
                class="w-full rounded-lg bg-black/45 border border-white/15 p-2 text-[11px] text-slate-100 placeholder:text-slate-500 outline-none focus:border-cyan-400/50"
              ></textarea>
              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  onclick={() => (kbShowImport = false)}
                  class="rounded-md bg-white/10 px-2.5 py-1 text-[11px] text-slate-300 cursor-pointer"
                >
                  取消
                </button>
                <button
                  type="button"
                  onclick={() => void handleImportKbMd()}
                  class="rounded-md bg-cyan-500/25 hover:bg-cyan-500/35 border border-cyan-400/35 px-3 py-1 text-[11px] font-medium text-cyan-100 cursor-pointer"
                >
                  确认导入
                </button>
              </div>
            </div>
          {/if}

          {#if kbShowEditor}
            <div class="rounded-xl border border-emerald-400/30 bg-black/40 p-3 space-y-2">
              <div class="text-[11px] font-semibold text-emerald-200">
                {kbEditingId ? '编辑知识卡片' : '新建软件测试 / 简历项目卡片'}
              </div>
              <div class="grid grid-cols-3 gap-2">
                <input
                  type="text"
                  bind:value={kbForm.category}
                  placeholder="分类（如：简历项目）"
                  class="rounded bg-black/45 border border-white/15 px-2 py-1.5 text-[11px] text-slate-100 outline-none"
                />
                <input
                  type="text"
                  bind:value={kbForm.title}
                  placeholder="卡片标题"
                  class="col-span-2 rounded bg-black/45 border border-white/15 px-2 py-1.5 text-[11px] text-slate-100 outline-none"
                />
              </div>
              <input
                type="text"
                bind:value={kbForm.keywords}
                placeholder="触发关键词（逗号分隔，可含语音同音词，如：pytest,派泰斯特,fixture,conftest）"
                class="w-full rounded bg-black/45 border border-white/15 px-2 py-1.5 text-[11px] text-slate-100 outline-none"
              />
              <input
                type="text"
                bind:value={kbForm.quickCue}
                placeholder="1~2 行记忆锚点（说话中 <1ms 立即显示在顶栏）"
                class="w-full rounded bg-black/45 border border-white/15 px-2 py-1.5 text-[11px] text-slate-100 outline-none"
              />
              <textarea
                bind:value={kbForm.detail}
                rows="4"
                placeholder="详细专业要点与个人真实项目数据（命中时注入给 DeepSeek 融合口述）"
                class="w-full rounded bg-black/45 border border-white/15 p-2 text-[11px] text-slate-100 outline-none"
              ></textarea>
              <div class="flex justify-end gap-2">
                <button
                  type="button"
                  onclick={() => (kbShowEditor = false)}
                  class="rounded-md bg-white/10 px-2.5 py-1 text-[11px] text-slate-300 cursor-pointer"
                >
                  取消
                </button>
                <button
                  type="button"
                  onclick={() => void handleSaveKbCard()}
                  class="rounded-md bg-emerald-500/25 hover:bg-emerald-500/35 border border-emerald-400/35 px-3 py-1 text-[11px] font-medium text-emerald-100 cursor-pointer"
                >
                  保存卡片
                </button>
              </div>
            </div>
          {/if}

          <!-- Card List -->
          <div class="space-y-1.5">
            {#each filteredKbCards as card (card.id)}
              <div class="rounded-xl border border-white/10 bg-white/[0.025] p-2.5 space-y-1">
                <div class="flex items-start justify-between gap-2">
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5 flex-wrap">
                      <span class="rounded bg-emerald-500/15 border border-emerald-400/25 px-1.5 py-0.5 text-[10px] text-emerald-200 shrink-0">
                        {card.category}
                      </span>
                      <span class="text-[12px] font-semibold text-slate-100 break-words">
                        {card.title}
                      </span>
                    </div>
                    <div class="text-[11px] text-cyan-200/90 mt-1">{card.quickCue}</div>
                  </div>
                  <div class="flex items-center gap-1 shrink-0">
                    <button
                      type="button"
                      onclick={() => startEditKbCard(card)}
                      class="rounded bg-white/10 hover:bg-white/20 px-2 py-0.5 text-[10px] text-slate-200 cursor-pointer"
                    >
                      编辑
                    </button>
                    {#if onDeleteKbCard}
                      <button
                        type="button"
                        onclick={() => void onDeleteKbCard(card.id)}
                        class="rounded bg-rose-500/15 hover:bg-rose-500/30 p-1 text-rose-200 cursor-pointer"
                        title="删除卡片"
                      >
                        <Trash2 class="w-3 h-3" />
                      </button>
                    {/if}
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {:else if activeTab === 'mock'}
        <MockInterviewStudio
          {mockSnapshot}
          listening={mockMicActive}
          {liveLoopbackActive}
          {liveTranscript}
          {mockStreamDelta}
          {onToggleMockMic}
          onStartLoopbackTest={onStartMockLoopbackTest}
          onSpeakNative={onSpeakMockQuestion}
          onStopNativeSpeech={onStopMockSpeech}
          onGradeAnswer={onGradeMockAnswer}
          onGenerateFollowup={onGenerateMockFollowup}
          onSavePractice={onSaveMockPractice}
          onDeletePractice={onDeleteMockPractice}
        />
      {/if}
    </div>

    <!-- Footer -->
    <div class="px-4 py-2 border-t border-white/10 bg-black/25 flex items-center justify-between text-[10px] text-slate-500 shrink-0">
      <span>@OpenCluely V2 中文版 · 100% 本地私密</span>
      <div class="flex items-center gap-3">
        <button
          type="button"
          onclick={() => onOpenUrl?.('https://techycsr.dev')}
          class="hover:text-emerald-300 transition-colors cursor-pointer"
        >
          @TechyCSR
        </button>
        <button
          type="button"
          onclick={() => onOpenUrl?.('https://x.com/OpenCluely')}
          class="hover:text-emerald-300 transition-colors cursor-pointer"
        >
          X @OpenCluely
        </button>
      </div>
    </div>
  </div>
</div>
