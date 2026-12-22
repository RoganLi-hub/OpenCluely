<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import {
    AudioLines,
    BookOpen,
    Check,
    ChevronLeft,
    ChevronRight,
    Loader2,
    Mic,
    MicOff,
    RefreshCw,
    RotateCcw,
    Sparkles,
    Square,
    Trash2,
    Volume2,
  } from 'lucide-svelte';
  import { renderAssistantMarkdown } from '../lib/markdown';
  import {
    listSpeechVoiceOptions,
    speakQuestionAudio,
    stopAllSpeech,
    type SpeechVoiceOption,
  } from '../lib/speechTts';
  import type {
    MockBankQuestion,
    MockFollowUpHint,
    MockGradeResult,
    MockPracticeEntry,
    MockRubricItem,
    MockSnapshot,
    StreamDelta,
    TranscriptLine,
  } from '../lib/types';

  interface Props {
    mockSnapshot: MockSnapshot;
    listening?: boolean;
    liveLoopbackActive?: boolean;
    liveTranscript?: TranscriptLine | null;
    mockStreamDelta?: StreamDelta | null;
    onToggleMockMic?: () => Promise<void> | void;
    onStartLoopbackTest?: () => Promise<void> | void;
    onSpeakNative?: (text: string, rate: number) => Promise<void>;
    onStopNativeSpeech?: () => Promise<void>;
    onGradeAnswer?: (params: {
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
    onGenerateFollowup?: (params: {
      requestId: string;
      question: string;
      userAnswer: string;
      followUpHints: MockFollowUpHint[];
      pressure: boolean;
    }) => Promise<string>;
    onSavePractice?: (entry: MockPracticeEntry) => Promise<void> | void;
    onDeletePractice?: (id: string) => Promise<void> | void;
  }

  let {
    mockSnapshot,
    listening = false,
    liveLoopbackActive = false,
    liveTranscript = null,
    mockStreamDelta = null,
    onToggleMockMic,
    onStartLoopbackTest,
    onSpeakNative,
    onStopNativeSpeech,
    onGradeAnswer,
    onGenerateFollowup,
    onSavePractice,
    onDeletePractice,
  }: Props = $props();

  let selectedGroup = $state('ALL');
  let questionIndex = $state(0);
  let pressureMode = $state(false);
  let showHints = $state(false);
  let showPracticeList = $state(false);

  // Interviewer TTS voice playback state
  let voiceOptions = $state<SpeechVoiceOption[]>([]);
  let selectedVoiceId = $state('');
  let speechRate = $state(1.0);
  let autoSpeakQuestion = $state(false);
  let speaking = $state(false);
  let startingLoopbackTest = $state(false);
  let loopbackLaunchTimer: ReturnType<typeof setTimeout> | null = null;

  let activeFollowupText = $state<string | null>(null);
  let followUpDepth = $state(0);
  let attempts = $state(0);

  let userAnswer = $state('');
  let spokenSeconds = $state(0);
  let micTimer: ReturnType<typeof setInterval> | null = null;
  let lastTranscriptId = '';

  let activeRequestId = $state('');
  let grading = $state(false);
  let generatingFollowup = $state(false);
  let streamPreview = $state('');
  let gradeResult = $state<MockGradeResult | null>(null);
  let mockError = $state<string | null>(null);
  let savedNotice = $state<string | null>(null);

  const groups = $derived.by(() => {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const q of mockSnapshot.bank.questions) {
      if (!seen.has(q.group)) {
        seen.add(q.group);
        out.push(q.group);
      }
    }
    return out;
  });

  const filteredQuestions = $derived.by(() => {
    const all = mockSnapshot.bank.questions;
    if (selectedGroup === 'ALL') return all;
    return all.filter((q) => q.group === selectedGroup);
  });

  const currentQuestion = $derived<MockBankQuestion | null>(
    filteredQuestions[questionIndex] ?? filteredQuestions[0] ?? null
  );

  const displayedQuestionText = $derived(
    activeFollowupText ?? currentQuestion?.question ?? '正在加载软件测试面试题库...'
  );

  const answerChars = $derived(userAnswer.trim().length);
  const charsPerMin = $derived(
    spokenSeconds >= 5 && answerChars >= 10
      ? Math.round((answerChars * 60) / spokenSeconds)
      : 0
  );

  function stripVerdictPreview(raw: string): string {
    const start = raw.indexOf('<verdict>');
    if (start === -1) return raw;
    const end = raw.indexOf('</verdict>', start);
    if (end === -1) {
      return raw.slice(0, start).trim();
    }
    return `${raw.slice(0, start)}${raw.slice(end + '</verdict>'.length)}`.trim();
  }

  const renderedFeedbackHtml = $derived.by(() => {
    const md = gradeResult
      ? gradeResult.rawMarkdown
      : grading
        ? stripVerdictPreview(streamPreview)
        : '';
    if (!md.trim()) return '';
    return renderAssistantMarkdown(md, { stripCodeBlocksToSidebar: false }).html;
  });

  // Track speaking timer while mock mic is active.
  $effect(() => {
    if (listening) {
      if (!micTimer) {
        micTimer = setInterval(() => {
          spokenSeconds += 1;
        }, 1000);
      }
    } else if (micTimer) {
      clearInterval(micTimer);
      micTimer = null;
    }
  });

  // Append finalized microphone speech directly into the mock answer box (only during mock mic recording).
  $effect(() => {
    const line = liveTranscript;
    if (!listening) return;
    if (!line || !line.isFinal || line.speaker !== 'you') return;
    if (line.id === lastTranscriptId) return;
    lastTranscriptId = line.id;
    const text = line.text.trim();
    if (!text) return;
    if (
      text.startsWith('正在接收语音') ||
      text.startsWith('正在转写语音') ||
      text.startsWith('正在识别')
    ) {
      return;
    }
    userAnswer = userAnswer.trim() ? `${userAnswer.trim()} ${text}` : text;
  });

  // Stream AI coach deltas into live preview.
  $effect(() => {
    const d = mockStreamDelta;
    if (!d || !activeRequestId || d.requestId !== activeRequestId) return;
    if (d.kind === 'chunk' && d.text) {
      streamPreview += d.text;
    }
  });

  function refreshVoiceList() {
    const list = listSpeechVoiceOptions();
    voiceOptions = list;
    if (!selectedVoiceId || !list.some((v) => v.id === selectedVoiceId)) {
      selectedVoiceId = list[0]?.id ?? '';
    }
  }

  onMount(() => {
    refreshVoiceList();
    if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
      const synth = window.speechSynthesis;
      const onVoicesChanged = () => refreshVoiceList();
      synth.addEventListener?.('voiceschanged', onVoicesChanged);
      return () => {
        synth.removeEventListener?.('voiceschanged', onVoicesChanged);
      };
    }
  });

  function stopSpeaking() {
    if (loopbackLaunchTimer) {
      clearTimeout(loopbackLaunchTimer);
      loopbackLaunchTimer = null;
    }
    startingLoopbackTest = false;
    speaking = false;
    stopAllSpeech(onStopNativeSpeech);
  }

  async function speakText(rawText: string) {
    const text = rawText.trim();
    if (!text) return;
    mockError = null;
    // Pause mock mic before speaking so the user's microphone won't capture interviewer TTS.
    if (listening && onToggleMockMic) {
      await onToggleMockMic();
    }
    speakQuestionAudio({
      text,
      voiceId: selectedVoiceId || undefined,
      rate: speechRate,
      nativeSpeak: onSpeakNative,
      nativeStop: onStopNativeSpeech,
      onStart: () => {
        speaking = true;
      },
      onEnd: () => {
        speaking = false;
      },
      onError: (msg) => {
        speaking = false;
        mockError = msg;
      },
    });
  }

  async function handleToggleSpeakQuestion() {
    if (speaking || startingLoopbackTest) {
      stopSpeaking();
      return;
    }
    await speakText(displayedQuestionText);
  }

  async function handleSpeakAndTestSystemRecognition() {
    if (speaking || startingLoopbackTest) {
      stopSpeaking();
      return;
    }
    const text = displayedQuestionText.trim();
    if (!text) return;
    mockError = null;
    startingLoopbackTest = true;
    try {
      if (onStartLoopbackTest) {
        await onStartLoopbackTest();
      }
      // Give WASAPI loopback 450ms to warm up so the first syllable is never clipped.
      loopbackLaunchTimer = setTimeout(() => {
        loopbackLaunchTimer = null;
        startingLoopbackTest = false;
        void speakText(text);
      }, 450);
    } catch (err) {
      startingLoopbackTest = false;
      mockError = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleToggleMic() {
    stopSpeaking();
    if (onToggleMockMic) {
      await onToggleMockMic();
    }
  }

  onDestroy(() => {
    stopSpeaking();
    if (micTimer) {
      clearInterval(micTimer);
      micTimer = null;
    }
  });

  function resetQuestionState(keepGroup = true) {
    stopSpeaking();
    if (!keepGroup) selectedGroup = 'ALL';
    activeFollowupText = null;
    followUpDepth = 0;
    attempts = 0;
    userAnswer = '';
    spokenSeconds = 0;
    streamPreview = '';
    gradeResult = null;
    mockError = null;
    savedNotice = null;
    showHints = false;
  }

  function selectQuestionAt(idx: number) {
    if (filteredQuestions.length === 0) return;
    questionIndex = ((idx % filteredQuestions.length) + filteredQuestions.length) % filteredQuestions.length;
    resetQuestionState();
    const nextQ = filteredQuestions[questionIndex]?.question;
    if (autoSpeakQuestion && nextQ) {
      void speakText(nextQ);
    }
  }

  function pickRandomQuestion() {
    if (filteredQuestions.length <= 1) return;
    let next = questionIndex;
    for (let i = 0; i < 6 && next === questionIndex; i++) {
      next = Math.floor(Math.random() * filteredQuestions.length);
    }
    selectQuestionAt(next);
  }

  async function handleSubmitGrade() {
    if (!onGradeAnswer || !currentQuestion) return;
    const answer = userAnswer.trim();
    if (!answer) {
      mockError = '请先语音开口作答或输入你的回答，再点击 AI 打分。';
      return;
    }
    if (listening && onToggleMockMic) {
      await onToggleMockMic();
    }
    const reqId = crypto.randomUUID();
    activeRequestId = reqId;
    grading = true;
    streamPreview = '';
    gradeResult = null;
    mockError = null;
    savedNotice = null;
    attempts += 1;

    try {
      const res = await onGradeAnswer({
        requestId: reqId,
        question: displayedQuestionText,
        rubric: currentQuestion.rubric,
        avoid: currentQuestion.avoid,
        referenceAnswer: currentQuestion.answer,
        userAnswer: answer,
        spokenSeconds,
        followUpDepth,
        attempts,
      });
      gradeResult = res;
    } catch (err) {
      mockError = err instanceof Error ? err.message : String(err);
    } finally {
      grading = false;
    }
  }

  async function handleFollowup() {
    if (!onGenerateFollowup || !currentQuestion) return;
    const answer = userAnswer.trim();
    if (!answer) {
      mockError = '请先回答当前问题后再生成追问。';
      return;
    }
    const reqId = crypto.randomUUID();
    activeRequestId = reqId;
    generatingFollowup = true;
    streamPreview = '';
    mockError = null;
    savedNotice = null;

    try {
      const nextQ = await onGenerateFollowup({
        requestId: reqId,
        question: displayedQuestionText,
        userAnswer: answer,
        followUpHints: currentQuestion.followUps,
        pressure: pressureMode,
      });
      if (nextQ.trim()) {
        activeFollowupText = nextQ.trim();
        followUpDepth += 1;
        userAnswer = '';
        spokenSeconds = 0;
        gradeResult = null;
        streamPreview = '';
        showHints = false;
        if (autoSpeakQuestion) {
          void speakText(nextQ.trim());
        }
      }
    } catch (err) {
      mockError = err instanceof Error ? err.message : String(err);
    } finally {
      generatingFollowup = false;
    }
  }

  async function handleSaveToKb() {
    if (!onSavePractice || !currentQuestion || !gradeResult) return;
    const better = gradeResult.betterAnswer.trim() || currentQuestion.answer;
    const takeaway =
      gradeResult.takeaway.trim() ||
      (currentQuestion.steps.length > 0 ? currentQuestion.steps.join(' → ') : currentQuestion.probe);
    try {
      await onSavePractice({
        id: '',
        timestampMs: Date.now(),
        category: currentQuestion.group,
        question: displayedQuestionText,
        userAnswer: userAnswer.trim(),
        betterAnswer: better,
        takeaway,
        score: gradeResult.score?.total ?? null,
        mustHit: gradeResult.score?.mustHit ?? 0,
        mustTotal: gradeResult.score?.mustTotal ?? 0,
      });
      savedNotice = '✓ 已沉淀至实战知识库（真面试被问到时将 <1ms 优先召回）';
    } catch (err) {
      mockError = err instanceof Error ? err.message : String(err);
    }
  }

  function formatTimer(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  }

  function scoreColorClass(total: number): string {
    if (total >= 80) return 'bg-emerald-500/20 text-emerald-200 border-emerald-400/40';
    if (total >= 60) return 'bg-amber-500/20 text-amber-200 border-amber-400/40';
    return 'bg-rose-500/20 text-rose-200 border-rose-400/40';
  }
</script>

<div class="space-y-3">
  <!-- Top Controls -->
  <div class="rounded-xl border border-emerald-400/20 bg-emerald-500/[0.05] p-3 space-y-2.5">
    <div class="flex items-center justify-between gap-2 flex-wrap">
      <div>
        <div class="text-xs font-semibold text-emerald-100">
          {mockSnapshot.bank.name}（共 {mockSnapshot.bank.questions.length} 题）
        </div>
        <p class="text-[11px] text-slate-300 mt-0.5">
          AI 扮面试官语音发问（可直连系统声音识别实测主面板）→ 开口或打字作答 → 按细则打分并一键沉淀进实战知识库。
        </p>
      </div>
      <button
        type="button"
        onclick={() => (showPracticeList = !showPracticeList)}
        class="inline-flex items-center gap-1 rounded-lg border border-cyan-400/30 bg-cyan-500/15 hover:bg-cyan-500/25 px-2.5 py-1 text-[10.5px] font-medium text-cyan-100 cursor-pointer shrink-0"
      >
        <BookOpen class="w-3.5 h-3.5" />
        <span>已沉淀 {mockSnapshot.practiceHistory.length} 题</span>
      </button>
    </div>

    <div class="flex items-center justify-between gap-2 flex-wrap">
      <div class="flex items-center gap-1.5 flex-wrap">
        <select
          value={selectedGroup}
          onchange={(e) => {
            selectedGroup = e.currentTarget.value;
            questionIndex = 0;
            resetQuestionState();
          }}
          class="rounded-lg bg-black/45 border border-white/15 px-2 py-1 text-[11px] text-slate-100 outline-none cursor-pointer"
        >
          <option value="ALL">全部模块（{mockSnapshot.bank.questions.length} 题）</option>
          {#each groups as g (g)}
            <option value={g}>{g}</option>
          {/each}
        </select>

        <div class="inline-flex items-center rounded-lg border border-white/15 bg-black/35 overflow-hidden">
          <button
            type="button"
            onclick={() => selectQuestionAt(questionIndex - 1)}
            class="px-1.5 py-1 text-slate-300 hover:bg-white/10 hover:text-white cursor-pointer"
            title="上一题"
          >
            <ChevronLeft class="w-3.5 h-3.5" />
          </button>
          <span class="px-2 text-[10.5px] font-mono text-slate-200">
            {filteredQuestions.length > 0 ? questionIndex + 1 : 0}/{filteredQuestions.length}
          </span>
          <button
            type="button"
            onclick={() => selectQuestionAt(questionIndex + 1)}
            class="px-1.5 py-1 text-slate-300 hover:bg-white/10 hover:text-white cursor-pointer"
            title="下一题"
          >
            <ChevronRight class="w-3.5 h-3.5" />
          </button>
        </div>

        <button
          type="button"
          onclick={pickRandomQuestion}
          class="inline-flex items-center gap-1 rounded-lg border border-white/15 bg-white/5 hover:bg-white/15 px-2 py-1 text-[11px] text-slate-200 cursor-pointer"
        >
          <RefreshCw class="w-3 h-3" />
          <span>随机抽题</span>
        </button>
      </div>

      <div class="flex items-center gap-3 flex-wrap">
        <label class="inline-flex items-center gap-1.5 text-[11px] text-slate-200 cursor-pointer">
          <input
            type="checkbox"
            bind:checked={autoSpeakQuestion}
            class="accent-cyan-400 cursor-pointer"
          />
          <span>切题/追问自动朗读</span>
        </label>
        <label class="inline-flex items-center gap-1.5 text-[11px] text-slate-200 cursor-pointer">
          <input
            type="checkbox"
            bind:checked={pressureMode}
            class="accent-rose-400 cursor-pointer"
          />
          <span>压力追问模式</span>
        </label>
      </div>
    </div>

    <!-- Interviewer Voice Controls -->
    <div class="flex items-center justify-between gap-2 flex-wrap pt-1.5 border-t border-white/10">
      <div class="flex items-center gap-1.5 flex-wrap">
        <span class="text-[10.5px] text-slate-400">面试官音色：</span>
        <select
          bind:value={selectedVoiceId}
          class="rounded-lg bg-black/45 border border-white/15 px-2 py-1 text-[10.5px] text-slate-100 outline-none cursor-pointer max-w-[230px]"
        >
          {#each voiceOptions as vo (vo.id)}
            <option value={vo.id}>{vo.label}</option>
          {/each}
        </select>
        <select
          value={String(speechRate)}
          onchange={(e) => {
            speechRate = Number(e.currentTarget.value) || 1.0;
          }}
          class="rounded-lg bg-black/45 border border-white/15 px-1.5 py-1 text-[10.5px] text-slate-100 outline-none cursor-pointer"
          title="朗读语速（1.0x 系统语音识别率最高）"
        >
          <option value="0.9">0.9x 慢速</option>
          <option value="1">1.0x 标准</option>
          <option value="1.15">1.15x 较快</option>
        </select>
      </div>
      {#if liveLoopbackActive}
        <span class="inline-flex items-center gap-1 rounded-full border border-emerald-400/35 bg-emerald-500/15 px-2 py-0.5 text-[10px] text-emerald-200">
          <AudioLines class="w-3 h-3" />
          <span>主面板系统声音监听中</span>
        </span>
      {/if}
    </div>
  </div>

  <!-- Saved Practice History Collapsible -->
  {#if showPracticeList}
    <div class="rounded-xl border border-cyan-400/25 bg-black/35 p-3 space-y-2">
      <div class="flex items-center justify-between">
        <span class="text-[11px] font-semibold text-cyan-200">
          已沉淀练题库（真面试自动接入 &lt;1ms 优先召回）
        </span>
        <button
          type="button"
          onclick={() => (showPracticeList = false)}
          class="text-[10px] text-slate-400 hover:text-white cursor-pointer"
        >
          收起
        </button>
      </div>
      {#if mockSnapshot.practiceHistory.length === 0}
        <p class="text-[11px] text-slate-400">
          还没有沉淀记录。完成一道模拟题评分后，点击「存入实战知识库」即可在此积累个人高分话术。
        </p>
      {:else}
        <div class="space-y-1.5 max-h-48 overflow-y-auto hud-scroll">
          {#each mockSnapshot.practiceHistory as item (item.id)}
            <div class="rounded-lg border border-white/10 bg-white/[0.03] p-2 flex items-start justify-between gap-2">
              <div class="min-w-0 flex-1 space-y-0.5">
                <div class="flex items-center gap-1.5 flex-wrap">
                  <span class="rounded bg-cyan-500/20 px-1.5 py-0.5 text-[10px] text-cyan-200">{item.category}</span>
                  {#if item.score !== null && item.score !== undefined}
                    <span class="rounded border px-1.5 py-0.5 text-[10px] font-mono {scoreColorClass(item.score)}">
                      {item.score} 分
                    </span>
                  {/if}
                  <span class="text-[11.5px] font-medium text-slate-100">{item.question}</span>
                </div>
                <p class="text-[11px] text-emerald-200/90 line-clamp-2">{item.takeaway || item.betterAnswer}</p>
              </div>
              {#if onDeletePractice}
                <button
                  type="button"
                  onclick={() => void onDeletePractice(item.id)}
                  class="rounded bg-rose-500/15 hover:bg-rose-500/30 p-1 text-rose-200 cursor-pointer shrink-0"
                  title="删除沉淀"
                >
                  <Trash2 class="w-3 h-3" />
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <!-- Current Question Card -->
  {#if currentQuestion}
    <div class="rounded-xl border border-white/15 bg-white/[0.04] p-3.5 space-y-2.5">
      <div class="flex items-center justify-between gap-2 flex-wrap">
        <div class="flex items-center gap-1.5">
          <span class="rounded bg-emerald-500/20 border border-emerald-400/30 px-2 py-0.5 text-[10px] font-medium text-emerald-200">
            {currentQuestion.group}
          </span>
          {#if activeFollowupText}
            <span class="rounded bg-rose-500/20 border border-rose-400/35 px-2 py-0.5 text-[10px] font-medium text-rose-200">
              面试官追问 #{followUpDepth}
            </span>
            <button
              type="button"
              onclick={() => {
                activeFollowupText = null;
                gradeResult = null;
              }}
              class="text-[10.5px] text-slate-400 hover:text-white underline cursor-pointer"
            >
              回到原题
            </button>
          {/if}
        </div>
        <button
          type="button"
          onclick={() => (showHints = !showHints)}
          class="text-[10.5px] text-cyan-300 hover:text-cyan-100 cursor-pointer"
        >
          {showHints ? '隐藏考点与示范' : '偷看考点 / 避坑 / 参考示范'}
        </button>
      </div>

      <div class="text-[14.5px] font-semibold text-white leading-relaxed select-text">
        {displayedQuestionText}
      </div>

      <div class="flex items-center gap-2 flex-wrap pt-0.5">
        <button
          type="button"
          onclick={() => void handleToggleSpeakQuestion()}
          class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer {speaking
            ? 'bg-amber-500/25 border-amber-400/45 text-amber-100'
            : 'bg-white/5 border-white/15 text-slate-100 hover:bg-white/15'}"
          title="由模拟面试官通过系统扬声器朗读当前问题（若主面板已开启系统声音监听，将自动识别）"
        >
          {#if speaking}
            <Square class="w-3 h-3 fill-current" />
            <span>停止朗读</span>
          {:else}
            <Volume2 class="w-3.5 h-3.5 text-cyan-300" />
            <span>面试官朗读本题</span>
          {/if}
        </button>

        {#if onStartLoopbackTest}
          <button
            type="button"
            onclick={() => void handleSpeakAndTestSystemRecognition()}
            class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer {startingLoopbackTest || (speaking && liveLoopbackActive)
              ? 'bg-emerald-500/25 border-emerald-400/45 text-emerald-100'
              : 'bg-cyan-500/15 border-cyan-400/35 text-cyan-100 hover:bg-cyan-500/25'}"
            title="一键开启主面板「系统声音」监听并朗读本题，直接实测语音转写、知识库召回与自动作答"
          >
            {#if startingLoopbackTest}
              <Loader2 class="w-3.5 h-3.5 animate-spin" />
              <span>启动系统监听中...</span>
            {:else}
              <AudioLines class="w-3.5 h-3.5" />
              <span>语音发问并实测主面板识别</span>
            {/if}
          </button>
        {/if}
      </div>

      {#if liveLoopbackActive && liveTranscript && liveTranscript.speaker === 'interviewer' && liveTranscript.text.trim()}
        <div class="rounded-lg border border-cyan-400/25 bg-cyan-500/[0.08] px-2.5 py-1.5 text-[11px] text-cyan-100 flex items-center gap-1.5">
          <AudioLines class="w-3.5 h-3.5 text-cyan-300 shrink-0" />
          <span class="truncate">
            系统声音{liveTranscript.isFinal ? '已识别' : '识别中'}：{liveTranscript.text}
          </span>
        </div>
      {/if}

      {#if showHints}
        <div class="rounded-lg border border-white/10 bg-black/35 p-2.5 space-y-2 text-[11px]">
          <div>
            <span class="text-emerald-300 font-semibold">考察点：</span>
            <span class="text-slate-200">{currentQuestion.probe}</span>
          </div>
          {#if currentQuestion.steps.length > 0}
            <div>
              <span class="text-cyan-300 font-semibold">推荐顺序：</span>
              <span class="text-slate-200">{currentQuestion.steps.join(' → ')}</span>
            </div>
          {/if}
          {#if currentQuestion.avoid.length > 0}
            <div>
              <span class="text-rose-300 font-semibold">避坑红线：</span>
              <span class="text-rose-200/90">{currentQuestion.avoid.join('；')}</span>
            </div>
          {/if}
          <div class="pt-1 border-t border-white/10">
            <div class="text-amber-300 font-semibold mb-1">高分参考口述：</div>
            <p class="text-slate-200 leading-relaxed select-text">{currentQuestion.answer}</p>
          </div>
        </div>
      {/if}
    </div>

    <!-- Answer Box + Mic Controls -->
    <div class="rounded-xl border border-white/12 bg-black/30 p-3 space-y-2">
      <div class="flex items-center justify-between gap-2 flex-wrap">
        <div class="flex items-center gap-2">
          {#if onToggleMockMic}
            <button
              type="button"
              onclick={() => void handleToggleMic()}
              class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] font-medium transition-colors cursor-pointer {listening
                ? 'bg-rose-500/25 border-rose-400/45 text-rose-100 led-pulse'
                : 'bg-cyan-500/20 border-cyan-400/35 text-cyan-100 hover:bg-cyan-500/30'}"
            >
              {#if listening}
                <Mic class="w-3.5 h-3.5 text-rose-200" />
                <span>录音中 {formatTimer(spokenSeconds)}（点击停止）</span>
              {:else}
                <MicOff class="w-3.5 h-3.5" />
                <span>语音开口作答</span>
              {/if}
            </button>
          {/if}
          <span class="text-[10.5px] font-mono text-slate-400">
            {answerChars} 字{#if charsPerMin > 0} · {charsPerMin} 字/分{/if}
          </span>
        </div>

        <div class="flex items-center gap-1.5">
          <button
            type="button"
            disabled={!userAnswer.trim() || grading}
            onclick={() => {
              userAnswer = '';
              spokenSeconds = 0;
            }}
            class="rounded-lg bg-white/5 hover:bg-white/15 disabled:opacity-30 px-2 py-1 text-[11px] text-slate-300 cursor-pointer"
          >
            清空
          </button>
          <button
            type="button"
            disabled={!userAnswer.trim() || grading || generatingFollowup}
            onclick={() => void handleSubmitGrade()}
            class="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500/25 hover:bg-emerald-500/35 border border-emerald-400/40 disabled:opacity-40 px-3 py-1 text-[11px] font-semibold text-emerald-100 cursor-pointer"
          >
            {#if grading}
              <Loader2 class="w-3.5 h-3.5 animate-spin" />
              <span>AI 批改打分中...</span>
            {:else}
              <Sparkles class="w-3.5 h-3.5" />
              <span>提交并 AI 打分</span>
            {/if}
          </button>
        </div>
      </div>

      <textarea
        bind:value={userAnswer}
        rows="5"
        placeholder="点击上方「语音开口作答」直接说话（自动转文字填入），或直接打字组织你的回答..."
        class="w-full rounded-lg bg-black/45 border border-white/15 p-2.5 text-[12.5px] leading-relaxed text-slate-100 placeholder:text-slate-500 outline-none focus:border-emerald-400/50 select-text"
      ></textarea>

      {#if listening && liveTranscript && !liveTranscript.isFinal}
        <div class="text-[11px] text-cyan-200/90 px-1 truncate">
          正在识别：{liveTranscript.text}
        </div>
      {/if}
    </div>

    {#if mockError}
      <div class="rounded-lg border border-rose-400/35 bg-rose-500/15 px-3 py-2 text-[11px] text-rose-200">
        {mockError}
      </div>
    {/if}

    {#if savedNotice}
      <div class="rounded-lg border border-emerald-400/35 bg-emerald-500/15 px-3 py-2 text-[11px] text-emerald-100">
        {savedNotice}
      </div>
    {/if}

    <!-- Coach Verdict & Review Panel -->
    {#if grading || gradeResult}
      <div class="rounded-xl border border-white/15 bg-white/[0.03] p-3.5 space-y-3">
        {#if gradeResult?.score}
          <div class="flex items-center justify-between gap-2 flex-wrap pb-2 border-b border-white/10">
            <div class="flex items-center gap-2">
              <span class="rounded-lg border px-2.5 py-1 text-sm font-bold font-mono {scoreColorClass(gradeResult.score.total)}">
                {gradeResult.score.total} 分
              </span>
              <span class="text-[11px] text-slate-300">
                必答命中 <strong class="text-white">{gradeResult.score.mustHit}/{gradeResult.score.mustTotal}</strong>
                {#if gradeResult.score.majorError}
                  <span class="ml-1.5 text-rose-300 font-medium">· 含硬伤/踩红线</span>
                {/if}
              </span>
            </div>

            <div class="flex items-center gap-1.5 flex-wrap">
              {#if onSavePractice}
                <button
                  type="button"
                  onclick={() => void handleSaveToKb()}
                  class="inline-flex items-center gap-1 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/35 border border-cyan-400/35 px-2.5 py-1 text-[11px] font-medium text-cyan-100 cursor-pointer"
                >
                  <Check class="w-3.5 h-3.5" />
                  <span>存入实战知识库</span>
                </button>
              {/if}
              <button
                type="button"
                onclick={() => {
                  userAnswer = '';
                  spokenSeconds = 0;
                  gradeResult = null;
                  savedNotice = null;
                }}
                class="inline-flex items-center gap-1 rounded-lg border px-2 py-1 text-[11px] cursor-pointer {gradeResult.score.recommendedNext === 'retry'
                  ? 'bg-amber-500/25 border-amber-400/45 text-amber-100 font-semibold'
                  : 'bg-white/5 border-white/15 text-slate-200 hover:bg-white/15'}"
              >
                <RotateCcw class="w-3 h-3" />
                <span>重答一遍</span>
              </button>
              {#if onGenerateFollowup}
                <button
                  type="button"
                  disabled={generatingFollowup}
                  onclick={() => void handleFollowup()}
                  class="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-[11px] cursor-pointer {gradeResult.score.recommendedNext === 'follow_up'
                    ? 'bg-emerald-500/25 border-emerald-400/45 text-emerald-100 font-semibold'
                    : 'bg-white/5 border-white/15 text-slate-200 hover:bg-white/15'}"
                >
                  {#if generatingFollowup}
                    <Loader2 class="w-3 h-3 animate-spin" />
                    <span>生成追问中...</span>
                  {:else}
                    <span>面试官继续追问</span>
                  {/if}
                </button>
              {/if}
              <button
                type="button"
                onclick={() => selectQuestionAt(questionIndex + 1)}
                class="rounded-lg border px-2.5 py-1 text-[11px] cursor-pointer {gradeResult.score.recommendedNext === 'next_question'
                  ? 'bg-emerald-500/25 border-emerald-400/45 text-emerald-100 font-semibold'
                  : 'bg-white/5 border-white/15 text-slate-200 hover:bg-white/15'}"
              >
                下一题 →
              </button>
            </div>
          </div>

          <!-- Rubric Hit Checklist -->
          <div class="grid grid-cols-1 gap-1">
            {#each currentQuestion.rubric as rItem, rIdx (rIdx)}
              {@const verdict = gradeResult.score.items[rIdx] ?? 'miss'}
              <div class="flex items-start gap-2 text-[11px] rounded-md px-2 py-1 bg-black/25">
                <span class="shrink-0 font-mono text-[10px] px-1.5 py-0.5 rounded {verdict === 'hit'
                  ? 'bg-emerald-500/20 text-emerald-200'
                  : verdict === 'partial'
                    ? 'bg-amber-500/20 text-amber-200'
                    : 'bg-rose-500/20 text-rose-200'}">
                  {verdict === 'hit' ? '✓ 命中' : verdict === 'partial' ? '△ 偏浅' : '✗ 遗漏'}
                </span>
                <span class="shrink-0 text-[10px] px-1 py-0.5 rounded {rItem.must ? 'bg-white/10 text-slate-200' : 'bg-cyan-500/15 text-cyan-200'}">
                  {rItem.must ? '必答' : '加分'}
                </span>
                <span class="text-slate-200 leading-snug">{rItem.text}</span>
              </div>
            {/each}
          </div>
        {/if}

        {#if renderedFeedbackHtml}
          <div class="prose-hud text-[12.5px] leading-relaxed select-text space-y-2">
            {@html renderedFeedbackHtml}
          </div>
        {:else if grading}
          <div class="inline-flex items-center gap-2 text-xs text-emerald-200">
            <Loader2 class="w-3.5 h-3.5 animate-spin" />
            <span>正在逐条对照软件测试评分细则批改...</span>
          </div>
        {/if}
      </div>
    {/if}
  {/if}
</div>
