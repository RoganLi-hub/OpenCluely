<script lang="ts">
  import { untrack } from 'svelte';
  import {
    AlertCircle,
    BookOpen,
    Camera,
    ChevronLeft,
    ChevronRight,
    Clipboard,
    Code2,
    CornerDownLeft,
    GripHorizontal,
    Keyboard,
    Loader2,
    Mic,
    MicOff,
    PanelRightClose,
    PanelRightOpen,
    Pause,
    Play,
    Plus,
    Settings,
    Sparkles,
    Square,
    Trash2,
    X,
  } from 'lucide-svelte';
  import { findSkill } from '../lib/catalog';
  import { handleDragRegionMouseDown } from '../lib/drag';
  import { renderAssistantMarkdown } from '../lib/markdown';
  import { errorNeedsSettingsAction } from '../lib/readiness';
  import { stripReasoningTags } from '../lib/sanitizer';
  import type {
    AnswerEntry,
    AppSettings,
    ChatSession,
    KbSearchHit,
    TranscriptLine,
    TyperStatusPayload,
  } from '../lib/types';

  interface Props {
    settings: AppSettings;
    sessions?: ChatSession[];
    activeSessionId?: string;
    entries: AnswerEntry[];
    activeIndex: number;
    liveTranscript: TranscriptLine | null;
    liveKbHits?: KbSearchHit[];
    webcamSnapped?: boolean;
    scrollCommand?: { dir: 'up' | 'down'; tick: number } | null;
    listening?: boolean;
    voiceBlockedReason?: string | null;
    aiBlockedReason?: string | null;
    typerStatus?: TyperStatusPayload;
    focusFollowupTick?: number;
    panicWipeTick?: number;
    fileDragActive?: boolean;
    dropFeedback?: string | null;
    onDismissFeedback?: () => void;
    onSelectSession?: (sessionId: string) => void;
    onCreateSession?: () => void;
    onDeleteSession?: (sessionId: string) => void;
    onChangeIndex: (index: number) => void;
    onSubmitFollowUp: (prompt: string) => void;
    onSolveTranscript: (text: string) => void;
    onQuickFollowup?: (slot: 1 | 2 | 3 | 4) => void;
    onSnapToWebcam?: () => void;
    onOpenMockInterview?: () => void;
    onToggleAnswerStyle?: () => void;
    onToggleAutoAnswer?: () => void;
    onToggleMic?: () => void;
    onOpenSettings?: () => void;
    onOpenUrl?: (url: string) => void;
    onCopyText: (text: string) => void;
    onAutoTypeText: (text: string) => void;
    onStartTapType?: (text: string) => void;
    onPauseAutoType?: () => void;
    onResumeAutoType?: () => void;
    onStopAutoType?: () => void;
    onClearHistory: () => void;
    onClose: () => void;
    onInputFocusChange: (focused: boolean) => void;
  }

  let {
    settings,
    sessions = [],
    activeSessionId = '',
    entries,
    activeIndex,
    liveTranscript,
    liveKbHits = [],
    webcamSnapped = false,
    scrollCommand = null,
    listening = false,
    voiceBlockedReason = null,
    aiBlockedReason = null,
    typerStatus = { state: 'idle', typedChars: 0, totalChars: 0 },
    focusFollowupTick = 0,
    panicWipeTick = 0,
    fileDragActive = false,
    dropFeedback = null,
    onDismissFeedback = () => {},
    onSelectSession,
    onCreateSession,
    onDeleteSession,
    onChangeIndex,
    onSubmitFollowUp,
    onSolveTranscript,
    onQuickFollowup,
    onSnapToWebcam,
    onOpenMockInterview,
    onToggleAnswerStyle,
    onToggleAutoAnswer,
    onToggleMic,
    onOpenSettings,
    onOpenUrl,
    onCopyText,
    onAutoTypeText,
    onStartTapType,
    onPauseAutoType,
    onResumeAutoType,
    onStopAutoType,
    onClearHistory,
    onClose,
    onInputFocusChange,
  }: Props = $props();

  let followUp = $state('');
  let copiedFeedback = $state(false);
  let sidebarCopied = $state(false);
  let showCodeSidebar = $state(false);
  let fontScale = $state<0 | 1 | 2>(1);
  let userScrolledUp = $state(false);
  let selectedSnippetIndex = $state(0);
  let tapSnippetKey = $state<string | null>(null);
  let followUpInput = $state<HTMLInputElement | null>(null);
  let scrollContainer = $state<HTMLDivElement | null>(null);
  let lastDictatedId = '';
  let lastSnippetCount = 0;
  let lastFocusTick = 0;
  let lastPanicTick = 0;
  let lastScrollTick = 0;

  const effectiveSessions = $derived(
    sessions.length > 0
      ? sessions
      : [{ id: activeSessionId || 'default-chat', title: '对话 1', createdAt: 0, updatedAt: 0, entries }]
  );
  const activeSessionIndex = $derived.by(() => {
    const idx = effectiveSessions.findIndex((s) => s.id === activeSessionId);
    return idx >= 0 ? idx : Math.max(0, effectiveSessions.length - 1);
  });
  const activeChat = $derived(effectiveSessions[activeSessionIndex] ?? effectiveSessions[0]);

  const latestEntry = $derived(entries[activeIndex] ?? entries[entries.length - 1] ?? null);
  const renderedEntries = $derived(
    entries.map((entry) => {
      const cleanedText = stripReasoningTags(entry.content);
      return {
        entry,
        cleanedText,
        rendered: renderAssistantMarkdown(cleanedText, {
          stripCodeBlocksToSidebar: showCodeSidebar,
        }),
      };
    })
  );
  const latestRendered = $derived(renderedEntries[renderedEntries.length - 1] ?? null);

  const allCodeSnippets = $derived.by(() => {
    const out: { key: string; index: number; language: string; code: string; source: AnswerEntry['source'] }[] = [];
    for (let eIdx = 0; eIdx < renderedEntries.length; eIdx++) {
      const item = renderedEntries[eIdx];
      for (let bIdx = 0; bIdx < item.rendered.codeBlocks.length; bIdx++) {
        const block = item.rendered.codeBlocks[bIdx];
        out.push({
          key: `${item.entry.id}-${bIdx}`,
          index: out.length,
          language: block.language || settings.codingLanguage || 'code',
          code: block.code,
          source: item.entry.source,
        });
      }
    }
    return out;
  });

  const activeSnippet = $derived(
    allCodeSnippets[selectedSnippetIndex] ?? allCodeSnippets[allCodeSnippets.length - 1] ?? null
  );

  const fontSizeClass = $derived(
    fontScale === 0 ? 'text-[12.5px]' : fontScale === 2 ? 'text-[16px]' : 'text-[14px]'
  );
  const questionSizeClass = $derived(
    fontScale === 0 ? 'text-[14px]' : fontScale === 2 ? 'text-[18px]' : 'text-[16px]'
  );
  const liveCaptionSizeClass = $derived(
    fontScale === 0 ? 'text-[13.5px]' : fontScale === 2 ? 'text-[17.5px]' : 'text-[15.5px]'
  );
  const isLivePlaceholder = $derived(
    !liveTranscript ||
      liveTranscript.text.startsWith('正在接收语音') ||
      liveTranscript.text.startsWith('正在转写语音') ||
      liveTranscript.text.startsWith('正在识别')
  );

  // Auto-select latest snippet index without forcibly opening the Code Sidebar.
  $effect(() => {
    const count = allCodeSnippets.length;
    if (count > lastSnippetCount) {
      if (typerStatus.state !== 'tap') {
        selectedSnippetIndex = count - 1;
      }
    } else if (selectedSnippetIndex >= count && count > 0) {
      selectedSnippetIndex = count - 1;
    }
    lastSnippetCount = count;
  });

  $effect(() => {
    if (typerStatus.state !== 'tap') {
      tapSnippetKey = null;
    } else if (tapSnippetKey === null && activeSnippet) {
      tapSnippetKey = activeSnippet.key;
    }
  });

  $effect(() => {
    if (focusFollowupTick > lastFocusTick) {
      lastFocusTick = focusFollowupTick;
      followUpInput?.focus();
    }
  });

  $effect(() => {
    if (panicWipeTick > lastPanicTick) {
      lastPanicTick = panicWipeTick;
      followUp = '';
      tapSnippetKey = null;
      selectedSnippetIndex = 0;
    }
  });

  $effect(() => {
    if (scrollCommand && scrollCommand.tick > lastScrollTick) {
      lastScrollTick = scrollCommand.tick;
      if (scrollContainer) {
        const delta = scrollCommand.dir === 'up' ? -150 : 150;
        scrollContainer.scrollBy({ top: delta, behavior: 'smooth' });
      }
    }
  });

  const surfaceStyle = $derived(
    settings.stealth.opaqueMode
      ? ''
      : `background: rgba(11, 13, 18, ${Math.max(0.35, Math.min(0.98, settings.stealth.opacity)).toFixed(2)});`
  );

  // Append finalized microphone speech into the chat input box for effortless voice follow-ups.
  $effect(() => {
    const line = liveTranscript;
    if (!line || !line.isFinal || line.speaker !== 'you') return;
    if (line.id === lastDictatedId) return;
    lastDictatedId = line.id;
    const spoken = line.text.trim();
    if (!spoken) return;
    followUp = followUp.trim() ? `${followUp.trim()} ${spoken}` : spoken;
  });

  // Smart auto-scroll: follow stream only when user has not scrolled up to read earlier text.
  $effect(() => {
    void entries.length;
    void latestEntry?.content.length;
    if (scrollContainer && !untrack(() => userScrolledUp)) {
      scrollContainer.scrollTop = scrollContainer.scrollHeight;
    }
  });

  function handleAnswerScroll() {
    if (!scrollContainer) return;
    const distanceFromBottom =
      scrollContainer.scrollHeight - scrollContainer.scrollTop - scrollContainer.clientHeight;
    userScrolledUp = distanceFromBottom > 48;
  }

  function scrollToBottom() {
    userScrolledUp = false;
    if (scrollContainer) {
      scrollContainer.scrollTop = scrollContainer.scrollHeight;
    }
  }

  function handleBodyClick(event: MouseEvent) {
    const target = event.target as HTMLElement | null;
    const btn = target?.closest('button[data-action]') as HTMLButtonElement | null;
    if (!btn) return;

    const action = btn.dataset.action;
    const idx = Number(btn.dataset.codeIndex ?? '-1');
    const turnAttr = btn.closest('[data-entry-idx]')?.getAttribute('data-entry-idx');
    const entryIdx = turnAttr !== null && turnAttr !== undefined ? Number(turnAttr) : renderedEntries.length - 1;
    const item = renderedEntries[entryIdx] ?? latestRendered;
    const block = item?.rendered.codeBlocks[idx];
    if (!block) return;

    if (action === 'copy-code') {
      onCopyText(block.code);
      btn.textContent = '已复制';
      setTimeout(() => {
        btn.textContent = '复制';
      }, 1200);
    } else if (action === 'type-code') {
      onAutoTypeText(block.code);
    }
  }

  function handleCopyLatest() {
    const text = latestRendered?.cleanedText;
    if (!text) return;
    onCopyText(text);
    copiedFeedback = true;
    setTimeout(() => {
      copiedFeedback = false;
    }, 1200);
  }

  function handleCopySidebarSnippet() {
    if (!activeSnippet) return;
    onCopyText(activeSnippet.code);
    sidebarCopied = true;
    setTimeout(() => {
      sidebarCopied = false;
    }, 1200);
  }

  function submitFollowUp() {
    const text = followUp.trim();
    if (!text) return;
    if (aiBlockedReason) {
      onSubmitFollowUp(text);
      return;
    }
    followUp = '';
    onSubmitFollowUp(text);
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      submitFollowUp();
    }
  }

  function sourceBadgeLabel(source: AnswerEntry['source']): string {
    switch (source) {
      case 'snip':
        return '框选';
      case 'screen':
        return '截屏';
      case 'voice':
        return '语音';
      default:
        return '对话';
    }
  }

  function errorNeedsSettings(err: string): boolean {
    return errorNeedsSettingsAction(err);
  }
</script>

<div class="w-full h-full p-1">
  <div
    class="hud-surface relative w-full h-full rounded-2xl flex flex-col overflow-hidden text-slate-100 {settings.stealth.opaqueMode ? 'opaque-mode' : ''} {fileDragActive ? 'ring-1 ring-emerald-400/75' : ''}"
    style={surfaceStyle}
  >
    <!-- Header -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onmousedown={handleDragRegionMouseDown}
      class="h-9 px-3 border-b border-white/10 bg-white/[0.03] flex items-center justify-between gap-2 shrink-0 select-none cursor-grab active:cursor-grabbing"
    >
      <div class="flex items-center gap-2 min-w-0">
        <GripHorizontal class="w-3.5 h-3.5 text-slate-500 shrink-0 pointer-events-none" />
        <Sparkles class="w-3.5 h-3.5 text-emerald-400 shrink-0 pointer-events-none" />

        <div class="flex items-center gap-0.5 rounded-md border border-white/10 bg-black/30 px-1 py-0.5 shrink-0">
          <button
            type="button"
            disabled={activeSessionIndex <= 0}
            onclick={() => {
              const prev = effectiveSessions[activeSessionIndex - 1];
              if (prev) {
                selectedSnippetIndex = 0;
                onSelectSession?.(prev.id);
              }
            }}
            class="rounded p-0.5 text-slate-300 hover:bg-white/10 hover:text-white disabled:opacity-25 cursor-pointer"
            title="上一个对话"
          >
            <ChevronLeft class="w-3 h-3" />
          </button>
          <span
            class="px-1.5 text-[10px] font-mono text-slate-200 max-w-[115px] truncate"
            title={`${activeChat?.title ?? '对话'}（第 ${activeSessionIndex + 1} / 共 ${effectiveSessions.length} 个）`}
          >
            {activeSessionIndex + 1}/{effectiveSessions.length} · {activeChat?.title ?? '对话'}
          </span>
          <button
            type="button"
            disabled={activeSessionIndex >= effectiveSessions.length - 1}
            onclick={() => {
              const next = effectiveSessions[activeSessionIndex + 1];
              if (next) {
                selectedSnippetIndex = 0;
                onSelectSession?.(next.id);
              }
            }}
            class="rounded p-0.5 text-slate-300 hover:bg-white/10 hover:text-white disabled:opacity-25 cursor-pointer"
            title="下一个对话"
          >
            <ChevronRight class="w-3 h-3" />
          </button>
        </div>

        <span class="text-[11px] font-medium truncate text-slate-400 pointer-events-none hidden sm:inline">
          {#if latestEntry}
            {latestEntry.model ?? latestEntry.provider ?? '处理中...'}
            {#if latestEntry.latencyMs}
              <span class="font-mono"> · {latestEntry.latencyMs}ms</span>
            {/if}
            {#if latestEntry.ocrElapsedMs}
              <span class="text-emerald-300/80 font-mono"> · 识字 {latestEntry.ocrElapsedMs}ms</span>
            {/if}
          {/if}
        </span>
      </div>

      <div class="flex items-center gap-1 shrink-0">
        {#if onToggleAnswerStyle}
          <button
            type="button"
            onclick={onToggleAnswerStyle}
            class="rounded-md px-1.5 py-0.5 text-[10px] font-medium border transition-colors cursor-pointer {(settings.answerStyle ?? 'compact') === 'flashcard'
              ? 'bg-amber-500/20 text-amber-200 border-amber-400/35'
              : 'bg-white/[0.05] text-slate-300 border-white/10 hover:text-white'}"
            title="切换回答排版：标准一屏口述 / 防扫眼极简闪卡（≤110字）"
          >
            {(settings.answerStyle ?? 'compact') === 'flashcard' ? '闪卡' : '标准'}
          </button>
        {/if}

        {#if onSnapToWebcam}
          <button
            type="button"
            onclick={onSnapToWebcam}
            class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] font-medium border transition-colors cursor-pointer {webcamSnapped
              ? 'bg-cyan-500/25 text-cyan-100 border-cyan-400/40'
              : 'bg-white/[0.05] text-slate-300 border-white/10 hover:text-white'}"
            title="一键贴齐摄像头窄栏 / 恢复标准宽栏 (Alt+T)"
          >
            <Camera class="w-3 h-3" />
            <span class="hidden sm:inline">贴镜头</span>
          </button>
        {/if}

        {#if onOpenMockInterview}
          <button
            type="button"
            onclick={onOpenMockInterview}
            class="rounded-md px-1.5 py-0.5 text-[10px] font-medium border border-white/10 bg-white/[0.05] text-slate-300 hover:text-emerald-200 hover:border-emerald-400/35 transition-colors cursor-pointer"
            title="打开软件测试模拟面试教练（练题沉淀自动反哺实战知识库）"
          >
            模拟
          </button>
        {/if}

        <div class="inline-flex items-center rounded-md border border-white/10 bg-black/25 overflow-hidden">
          <button
            type="button"
            disabled={fontScale === 0}
            onclick={() => {
              if (fontScale > 0) fontScale = (fontScale - 1) as 0 | 1 | 2;
            }}
            class="px-1.5 py-0.5 text-[10px] font-mono text-slate-300 hover:bg-white/10 disabled:opacity-30 cursor-pointer"
            title="缩小问题与回答字号"
          >
            A-
          </button>
          <button
            type="button"
            disabled={fontScale === 2}
            onclick={() => {
              if (fontScale < 2) fontScale = (fontScale + 1) as 0 | 1 | 2;
            }}
            class="px-1.5 py-0.5 text-[10px] font-mono text-slate-300 hover:bg-white/10 disabled:opacity-30 border-l border-white/10 cursor-pointer"
            title="放大问题与回答字号"
          >
            A+
          </button>
        </div>

        {#if allCodeSnippets.length > 0}
          <button
            type="button"
            onclick={() => (showCodeSidebar = !showCodeSidebar)}
            class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] font-medium transition-colors cursor-pointer {showCodeSidebar
              ? 'bg-emerald-500/20 text-emerald-200 border border-emerald-400/30'
              : 'bg-white/[0.06] text-slate-300 hover:text-white'}"
            title="显示 / 隐藏右侧代码侧栏"
          >
            {#if showCodeSidebar}
              <PanelRightClose class="w-3 h-3" />
            {:else}
              <PanelRightOpen class="w-3 h-3" />
            {/if}
            <span>代码 ({allCodeSnippets.length})</span>
          </button>
        {/if}

        <button
          type="button"
          onclick={handleCopyLatest}
          disabled={!latestRendered?.cleanedText}
          class="rounded-md px-1.5 py-1 text-[11px] text-slate-300 hover:bg-white/10 hover:text-white disabled:opacity-30 transition-colors cursor-pointer"
          title="复制最新完整回答"
        >
          {#if copiedFeedback}
            <span class="text-emerald-300 font-mono text-[10px]">已复制</span>
          {:else}
            <Clipboard class="w-3.5 h-3.5" />
          {/if}
        </button>

        {#if typerStatus.state === 'countdown' || typerStatus.state === 'typing' || typerStatus.state === 'paused' || typerStatus.state === 'tap'}
          <div class="flex items-center gap-0.5 rounded-md border px-1.5 py-0.5 {typerStatus.state === 'countdown'
            ? 'border-cyan-400/35 bg-cyan-500/15'
            : typerStatus.state === 'tap'
              ? 'border-amber-400/35 bg-amber-500/15'
              : 'border-emerald-400/30 bg-emerald-500/15'}">
            <span class="text-[10px] font-mono px-1 {typerStatus.state === 'countdown'
              ? 'text-cyan-200 led-pulse'
              : typerStatus.state === 'tap'
                ? 'text-amber-200'
                : 'text-emerald-200'}">
              {typerStatus.state === 'countdown'
                ? `${typerStatus.remainingSecs ?? 0}秒后开始`
                : typerStatus.state === 'tap'
                  ? `逐字 ${typerStatus.typedChars}/${typerStatus.totalChars}`
                  : typerStatus.state === 'paused'
                    ? '已暂停'
                    : `${typerStatus.typedChars}/${typerStatus.totalChars}`}
            </span>
            {#if typerStatus.state === 'countdown'}
              <button
                type="button"
                onclick={() => onResumeAutoType?.()}
                class="rounded p-0.5 text-emerald-300 hover:bg-emerald-500/25 cursor-pointer"
                title="立即开始自动输入"
              >
                <Play class="w-3.5 h-3.5" />
              </button>
            {:else if typerStatus.state === 'paused'}
              <button
                type="button"
                onclick={() => onResumeAutoType?.()}
                class="rounded p-0.5 text-emerald-300 hover:bg-emerald-500/25 cursor-pointer"
                title="继续自动输入"
              >
                <Play class="w-3.5 h-3.5" />
              </button>
            {:else if typerStatus.state === 'typing'}
              <button
                type="button"
                onclick={() => onPauseAutoType?.()}
                class="rounded p-0.5 text-amber-300 hover:bg-amber-500/25 cursor-pointer"
                title="暂停自动输入"
              >
                <Pause class="w-3.5 h-3.5" />
              </button>
            {/if}
            <button
              type="button"
              onclick={() => onStopAutoType?.()}
              class="rounded p-0.5 text-rose-300 hover:bg-rose-500/25 cursor-pointer"
              title="停止自动输入 (Esc)"
            >
              <Square class="w-3 h-3" />
            </button>
          </div>
        {:else if activeSnippet}
          <button
            type="button"
            onclick={() => onAutoTypeText(activeSnippet.code)}
            class="rounded-md p-1 text-emerald-300 hover:bg-emerald-500/20 transition-colors cursor-pointer"
            title={settings.typerDelaySecs > 0
              ? `倒计时 ${settings.typerDelaySecs} 秒后自动输入选中代码（按 Esc 取消）`
              : '立即将选中代码自动输入到当前编辑器（按 Esc 停止）'}
          >
            <Keyboard class="w-3.5 h-3.5" />
          </button>
        {/if}

        <button
          type="button"
          onclick={() => {
            onChangeIndex(0);
            selectedSnippetIndex = 0;
            if (onCreateSession) {
              onCreateSession();
            } else {
              onClearHistory();
            }
          }}
          class="inline-flex items-center gap-1 rounded-md px-1.5 py-1 text-[10px] font-medium text-emerald-200 bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-400/25 transition-colors cursor-pointer"
          title="新建对话（历史对话仍可通过 < > 切换查看）"
        >
          <Plus class="w-3 h-3" />
          <span class="hidden sm:inline">新建对话</span>
        </button>

        <button
          type="button"
          disabled={effectiveSessions.length <= 1 && entries.length === 0}
          onclick={() => {
            onChangeIndex(0);
            selectedSnippetIndex = 0;
            if (onDeleteSession && activeChat) {
              onDeleteSession(activeChat.id);
            } else {
              onClearHistory();
            }
          }}
          class="rounded-md p-1 text-slate-400 hover:bg-rose-500/20 hover:text-rose-200 disabled:opacity-25 transition-colors cursor-pointer"
          title="删除当前对话"
        >
          <Trash2 class="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onclick={onClose}
          class="rounded-md p-1 text-slate-400 hover:bg-rose-500/25 hover:text-rose-200 transition-colors cursor-pointer"
          title="收起回答面板"
        >
          <X class="w-3.5 h-3.5" />
        </button>
      </div>
    </div>

    {#if fileDragActive}
      <div class="px-3 py-1.5 bg-emerald-500/15 border-b border-emerald-400/30 text-[11px] font-medium text-emerald-200 text-center shrink-0">
        拖入图片、文本或代码文件，即可在当前对话中分析解答
      </div>
    {:else if dropFeedback}
      <div
        role="alert"
        class="px-3 py-1.5 bg-rose-500/15 border-b border-rose-400/30 text-[11px] text-rose-200 flex items-center justify-between gap-2 shrink-0"
      >
        <div class="flex items-center gap-1.5 min-w-0">
          <AlertCircle class="w-3.5 h-3.5 text-rose-300 shrink-0" />
          <span class="truncate" title={dropFeedback}>{dropFeedback}</span>
        </div>
        <div class="flex items-center gap-1.5 shrink-0">
          {#if onOpenSettings && errorNeedsSettings(dropFeedback)}
            <button
              type="button"
              onclick={() => {
                onDismissFeedback();
                onOpenSettings();
              }}
              class="rounded bg-white/15 hover:bg-white/25 px-2 py-0.5 text-[10px] font-medium text-white cursor-pointer"
            >
              去设置中配置
            </button>
          {/if}
          <button
            type="button"
            onclick={onDismissFeedback}
            class="rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
            title="关闭提示"
          >
            <X class="w-3 h-3" />
          </button>
        </div>
      </div>
    {/if}

    <!-- Live Voice Captions Ticker -->
    {#if listening || liveTranscript}
      <div class="px-3.5 py-2 border-b border-cyan-400/20 bg-cyan-950/45 flex items-start justify-between gap-2.5 shrink-0">
        <div class="flex items-start gap-2.5 min-w-0 flex-1">
          <span class="font-mono uppercase text-[10.5px] px-1.5 py-0.5 rounded bg-cyan-500/25 text-cyan-100 border border-cyan-400/30 shrink-0 mt-0.5 {listening ? 'led-pulse' : ''}">
            {liveTranscript
              ? liveTranscript.speaker === 'you'
                ? liveTranscript.isFinal || isLivePlaceholder
                  ? '我'
                  : '我 · 识别中'
                : liveTranscript.isFinal || isLivePlaceholder
                  ? '对方'
                  : '对方 · 识别中'
              : `语音 · ${settings.audioSourceMode === 'dual' ? '双路' : settings.audioSourceMode === 'loopback' ? '系统' : '麦克风'}`}
          </span>
          <div class="max-h-32 overflow-y-auto hud-scroll flex-1 min-w-0 {liveCaptionSizeClass} leading-snug break-words {isLivePlaceholder ? 'text-slate-300 font-normal' : 'text-cyan-50 font-medium'}">
            {#if liveTranscript}
              <span>{liveTranscript.text}</span>{#if !liveTranscript.isFinal && !isLivePlaceholder}<span class="inline-block w-1.5 h-4 ml-1 align-middle bg-cyan-300/90 led-pulse rounded-[1px]"></span>{/if}
            {:else}
              正在监听语音... 请说话或播放会议声音
            {/if}
          </div>
        </div>
        <div class="flex items-center gap-1 shrink-0 mt-0.5">
          {#if onToggleAutoAnswer}
            <button
              type="button"
              onclick={onToggleAutoAnswer}
              class="rounded px-1.5 py-0.5 text-[10px] font-medium border transition-colors cursor-pointer {(settings.autoVoiceAnswer ?? true)
                ? 'bg-emerald-500/20 border-emerald-400/35 text-emerald-200 hover:bg-emerald-500/30'
                : 'bg-white/5 border-white/10 text-slate-400 hover:text-slate-200'}"
              title="开启后，对方说完有效提问将自动发送给 AI 解答"
            >
              自动解答：{(settings.autoVoiceAnswer ?? true) ? '开' : '关'}
            </button>
          {/if}
          {#if liveTranscript && !isLivePlaceholder && liveTranscript.text.trim()}
            <button
              type="button"
              aria-disabled={Boolean(aiBlockedReason)}
              onclick={() => {
                if (liveTranscript) onSolveTranscript(liveTranscript.text);
              }}
              class="shrink-0 rounded px-2 py-0.5 text-[10px] font-medium {aiBlockedReason
                ? 'bg-rose-500/20 text-rose-200 opacity-65 cursor-not-allowed'
                : 'bg-cyan-500/25 hover:bg-cyan-500/40 text-cyan-100 cursor-pointer'}"
              title={aiBlockedReason ?? '立即将当前识别到的提问发送给 AI 解答'}
            >
              AI 回答
            </button>
          {/if}
        </div>
      </div>
    {/if}

    <!-- Live <1ms Local KB Preview Bar while interviewer is still speaking -->
    {#if liveKbHits.length > 0 && settings.kbEnabled !== false}
      <div class="px-3.5 py-1.5 border-b border-emerald-400/25 bg-emerald-950/50 flex items-start gap-2 shrink-0">
        <span class="inline-flex items-center gap-1 font-mono text-[10px] px-1.5 py-0.5 rounded border shrink-0 mt-0.5 {liveKbHits[0].source === 'practice'
          ? 'bg-amber-500/25 text-amber-100 border-amber-400/35'
          : 'bg-emerald-500/25 text-emerald-100 border-emerald-400/30'}">
          <BookOpen class="w-3 h-3" />
          <span>{liveKbHits[0].source === 'practice' ? '练题沉淀' : liveKbHits[0].source === 'bank' ? '题库秒命' : `秒命 · ${liveKbHits[0].category}`}</span>
        </span>
        <div class="text-[13px] leading-snug text-emerald-50 font-medium break-words flex-1 min-w-0 line-clamp-2">
          {liveKbHits[0].quickCue}
        </div>
      </div>
    {/if}

    <!-- Split Workspace: Main Session Thread (Left) + Extracted Code Snippets Sidebar (Right) -->
    <div class="relative flex-1 min-h-0 flex overflow-hidden">
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        bind:this={scrollContainer}
        onscroll={handleAnswerScroll}
        onclick={handleBodyClick}
        class="flex-1 min-w-0 overflow-y-auto hud-scroll px-4 py-3 {fontSizeClass} leading-relaxed select-text space-y-4"
      >
        {#if renderedEntries.length === 0}
          <div class="h-full flex flex-col items-center justify-center text-center gap-2 text-slate-400">
            <p class="text-xs font-medium text-slate-300">{activeChat?.title ?? '对话'} 已就绪</p>
            <p class="text-[11px] max-w-sm text-slate-400 leading-relaxed">
              对话记录会保存在本地，随时可用顶部 <span class="font-mono text-slate-200">&lt; &gt;</span> 切换。截屏、框选、语音识别、拖入文件及手动追问都会汇总在当前对话中。
            </p>
          </div>
        {:else}
          {#each renderedEntries as item, idx (item.entry.id)}
            <div data-entry-idx={idx} class="space-y-2 {idx > 0 ? 'pt-3 border-t border-white/10' : ''}">
              <div class="rounded-xl border border-emerald-400/20 bg-white/[0.045] px-3 py-2 flex items-start gap-2.5">
                <span class="text-[10px] font-mono uppercase tracking-wider px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-200 border border-emerald-400/25 shrink-0 mt-0.5">
                  {sourceBadgeLabel(item.entry.source)}
                </span>
                {#if item.entry.prompt}
                  <div class="{questionSizeClass} font-semibold text-white/95 leading-snug break-words flex-1 min-w-0">
                    {item.entry.prompt}
                  </div>
                {/if}
              </div>

              {#if item.entry.kbHits && item.entry.kbHits.length > 0}
                <div class="rounded-lg border border-emerald-400/20 bg-emerald-500/[0.07] px-2.5 py-1.5 flex items-start gap-2">
                  <span class="text-[10px] font-mono px-1.5 py-0.5 rounded shrink-0 mt-0.5 {item.entry.kbHits[0].source === 'practice'
                    ? 'bg-amber-500/25 text-amber-100'
                    : 'bg-emerald-500/20 text-emerald-200'}">
                    {item.entry.kbHits[0].source === 'practice'
                      ? '练题沉淀'
                      : item.entry.kbHits[0].source === 'bank'
                        ? '岗位题库'
                        : `知识库 · ${item.entry.kbHits[0].category}`}
                  </span>
                  <div class="text-[12.5px] leading-snug text-emerald-100/95 font-medium break-words flex-1 min-w-0">
                    {item.entry.kbHits[0].quickCue}
                  </div>
                </div>
              {/if}

              {#if item.entry.error}
                <div class="rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-200 space-y-2">
                  <div>{item.entry.error}</div>
                  {#if onOpenSettings && errorNeedsSettings(item.entry.error)}
                    <button
                      type="button"
                      onclick={onOpenSettings}
                      class="inline-flex items-center gap-1.5 rounded-lg bg-white/10 hover:bg-white/20 px-2.5 py-1 text-[11px] font-medium text-white cursor-pointer"
                    >
                      <Settings class="w-3 h-3" />
                      打开 AI 模型与密钥设置
                    </button>
                  {/if}
                </div>
              {:else if item.entry.streaming && !item.cleanedText}
                <div class="rounded-xl border border-emerald-400/20 bg-emerald-500/[0.06] px-3 py-2.5 inline-flex items-center gap-2 text-xs text-emerald-200">
                  <Loader2 class="w-3.5 h-3.5 animate-spin text-emerald-300" />
                  <span>正在分析上下文并生成回答...</span>
                </div>
              {:else}
                {#if item.rendered.html.trim()}
                  <div class="prose-hud space-y-2.5">
                    {@html item.rendered.html}
                  </div>
                {/if}

                {#if showCodeSidebar && item.rendered.codeBlocks.length > 0}
                  <button
                    type="button"
                    onclick={() => {
                      const firstForTurn = allCodeSnippets.find((s) => s.key === `${item.entry.id}-0`);
                      if (firstForTurn) selectedSnippetIndex = firstForTurn.index;
                    }}
                    class="inline-flex items-center gap-1.5 rounded-lg border border-emerald-400/25 bg-emerald-500/[0.08] hover:bg-emerald-500/15 px-2.5 py-1 text-[11px] text-emerald-200 transition-colors cursor-pointer"
                  >
                    <Code2 class="w-3.5 h-3.5" />
                    <span>
                      {item.rendered.codeBlocks.length === 1
                        ? `${item.rendered.codeBlocks[0].language} 代码片段已展示在右侧代码侧栏 →`
                        : `${item.rendered.codeBlocks.length} 段代码已展示在右侧代码侧栏 →`}
                    </span>
                  </button>
                {/if}

                {#if item.entry.streaming}
                  <div class="mt-1 inline-flex items-center gap-1.5 text-[11px] text-emerald-300 font-mono">
                    <span class="h-1.5 w-1.5 rounded-full bg-emerald-400 led-pulse"></span>
                    <span>生成中</span>
                  </div>
                {/if}
              {/if}
            </div>
          {/each}
        {/if}
      </div>

      {#if userScrolledUp && entries.length > 0}
        <button
          type="button"
          onclick={scrollToBottom}
          class="absolute bottom-3 right-4 z-20 rounded-full border border-emerald-400/40 bg-[#0d1118]/95 hover:bg-emerald-500/25 px-2.5 py-1 text-[10px] font-medium text-emerald-200 shadow-lg cursor-pointer"
        >
          ↓ 回到底部
        </button>
      {/if}

      {#if showCodeSidebar && allCodeSnippets.length > 0 && activeSnippet}
        <aside class="w-[265px] shrink-0 border-l border-white/10 bg-black/30 flex flex-col min-h-0">
          <div class="px-2.5 py-2 border-b border-white/10 flex items-center justify-between gap-1.5 shrink-0">
            <div class="inline-flex items-center gap-1.5 text-[11px] font-medium text-emerald-300">
              <Code2 class="w-3.5 h-3.5" />
              <span>代码侧栏</span>
            </div>
            <div class="flex items-center gap-1">
              <button
                type="button"
                onclick={handleCopySidebarSnippet}
                class="rounded px-2 py-0.5 text-[10px] bg-white/10 hover:bg-white/20 text-slate-200 cursor-pointer"
                title="复制代码到剪贴板"
              >
                {sidebarCopied ? '已复制' : '复制'}
              </button>
              <button
                type="button"
                disabled={typerStatus.state !== 'idle'}
                onclick={() => onAutoTypeText(activeSnippet.code)}
                class="rounded px-2 py-0.5 text-[10px] bg-emerald-500/20 hover:bg-emerald-500/35 disabled:opacity-50 text-emerald-200 cursor-pointer"
                title={settings.typerDelaySecs > 0
                  ? `倒计时 ${settings.typerDelaySecs} 秒后自动输入此代码`
                  : '将此代码自动输入到编辑器'}
              >
                {typerStatus.state === 'countdown'
                  ? `${typerStatus.remainingSecs ?? 0}s`
                  : typerStatus.state === 'typing'
                    ? '输入中'
                    : '输入'}
              </button>
              {#if settings.typerTapEnabled}
                <label
                  class="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] border cursor-pointer select-none transition-colors {typerStatus.state === 'tap' && tapSnippetKey === activeSnippet.key
                    ? 'bg-amber-500/20 border-amber-400/40 text-amber-200'
                    : 'bg-white/5 border-white/10 text-slate-300 hover:bg-white/10'}"
                  title="按键逐字输入：勾选后每按任意键输出一个字符（按 Esc 停止）"
                >
                  <input
                    type="checkbox"
                    checked={typerStatus.state === 'tap' && tapSnippetKey === activeSnippet.key}
                    disabled={typerStatus.state === 'countdown' || typerStatus.state === 'typing' || typerStatus.state === 'paused'}
                    onchange={(e) => {
                      if (e.currentTarget.checked) {
                        tapSnippetKey = activeSnippet.key;
                        onStartTapType?.(activeSnippet.code);
                      } else {
                        tapSnippetKey = null;
                        onStopAutoType?.();
                      }
                    }}
                    class="w-3 h-3 accent-amber-400 cursor-pointer"
                  />
                  <span>逐字</span>
                </label>
              {/if}
            </div>
          </div>

          {#if allCodeSnippets.length > 1}
            <div class="px-2 py-1.5 border-b border-white/10 flex items-center gap-1 overflow-x-auto shrink-0">
              {#each allCodeSnippets as snip (snip.key)}
                <button
                  type="button"
                  onclick={() => (selectedSnippetIndex = snip.index)}
                  class="rounded px-1.5 py-0.5 text-[10px] font-mono shrink-0 cursor-pointer {activeSnippet.index === snip.index
                    ? 'bg-emerald-500/25 text-emerald-200 border border-emerald-400/30'
                    : 'bg-white/5 text-slate-400 hover:text-slate-200'}"
                >
                  #{snip.index + 1} · {snip.language}
                </button>
              {/each}
            </div>
          {/if}

          <div class="flex-1 overflow-auto hud-scroll p-2.5 select-text">
            <div class="text-[9px] font-mono uppercase tracking-wider text-slate-400 mb-1.5">
              {activeSnippet.language} · 无注释纯净代码
            </div>
            <pre class="text-[11px] leading-relaxed font-mono text-emerald-100 whitespace-pre overflow-x-auto"><code>{activeSnippet.code}</code></pre>
          </div>
        </aside>
      {/if}
    </div>

    <!-- Bottom Follow-Up Drawer with Voice Input & Clean Attribution -->
    <div class="px-3 py-2 border-t border-white/10 bg-black/30 shrink-0 space-y-1.5">
      {#if entries.length > 0 && onQuickFollowup}
        <div class="flex items-center gap-1 flex-wrap">
          {#each [
            { slot: 1 as const, label: 'Alt+1 更简短', tip: '压成 10 秒防扫眼极简版' },
            { slot: 2 as const, label: 'Alt+2 深挖原理', tip: '不重复表层，直接下潜底层原理与边界' },
            { slot: 3 as const, label: 'Alt+3 用例·项目', tip: '补高频测试点或测试项目落地案例' },
            { slot: 4 as const, label: 'Alt+4 极简代码', tip: '直接给可手写运行的核心代码与边界用例' },
          ] as btn (btn.slot)}
            <button
              type="button"
              disabled={Boolean(aiBlockedReason)}
              onclick={() => onQuickFollowup(btn.slot)}
              class="rounded-md border border-white/10 bg-white/[0.04] hover:bg-emerald-500/20 hover:border-emerald-400/35 hover:text-emerald-100 disabled:opacity-40 px-2 py-0.5 text-[10px] font-medium text-slate-300 transition-colors cursor-pointer"
              title={aiBlockedReason ?? btn.tip}
            >
              {btn.label}
            </button>
          {/each}
        </div>
      {/if}
      <div class="flex items-center gap-1.5 rounded-xl border border-white/12 bg-white/[0.04] px-2 py-1 focus-within:border-emerald-400/50 transition-colors">
        <button
          type="button"
          aria-disabled={Boolean(!listening && voiceBlockedReason)}
          onclick={() => onToggleMic?.()}
          class="rounded-lg p-1.5 transition-colors {listening
            ? 'bg-cyan-500/25 text-cyan-200 led-pulse cursor-pointer'
            : voiceBlockedReason
              ? 'opacity-55 bg-rose-500/10 text-rose-300 border border-rose-400/25 hover:bg-rose-500/20 cursor-not-allowed'
              : 'text-slate-400 hover:bg-white/10 hover:text-slate-200 cursor-pointer'}"
          title={!listening && voiceBlockedReason
            ? voiceBlockedReason
            : listening
              ? '停止语音监听 (Alt+R)'
              : '语音输入到当前对话 (Alt+R)'}
        >
          {#if listening}
            <Mic class="w-3.5 h-3.5 text-cyan-300" />
          {:else}
            <MicOff class="w-3.5 h-3.5" />
          {/if}
        </button>

        <input
          bind:this={followUpInput}
          type="text"
          bind:value={followUp}
          onkeydown={handleKeyDown}
          onfocus={() => onInputFocusChange(true)}
          onblur={() => onInputFocusChange(false)}
          placeholder={aiBlockedReason
            ? '尚未配置 AI 密钥 — 请点击设置图标进行配置...'
            : listening
              ? '正在监听... 可直接说话或输入文字追问...'
              : '在当前对话中继续追问（支持文字或语音）...'}
          class="flex-1 bg-transparent text-xs text-slate-100 placeholder:text-slate-500 outline-none select-text"
        />

        <button
          type="button"
          aria-disabled={Boolean(aiBlockedReason)}
          disabled={!followUp.trim()}
          onclick={submitFollowUp}
          class="rounded-lg p-1.5 transition-colors disabled:opacity-30 {aiBlockedReason
            ? 'bg-rose-500/15 text-rose-200 opacity-60 cursor-not-allowed'
            : 'bg-emerald-500/20 text-emerald-200 hover:bg-emerald-500/35 cursor-pointer'}"
          title={aiBlockedReason ?? '发送追问'}
        >
          <CornerDownLeft class="w-3.5 h-3.5" />
        </button>
      </div>

      <div class="flex items-center justify-between px-1 text-[10px] text-slate-500">
        <span>当前模式：<span class="text-slate-400">{findSkill(settings.activeSkill).name}</span></span>
        <div class="flex items-center gap-2.5">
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
</div>
