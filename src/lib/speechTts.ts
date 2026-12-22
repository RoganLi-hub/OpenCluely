export interface SpeechVoiceOption {
  id: string;
  label: string;
  lang: string;
  isNativeFallback?: boolean;
}

export const NATIVE_SAPI_VOICE_ID = '__native_windows_sapi__';

/**
 * Cleans Markdown / numbering artifacts from a mock interview question so TTS reads it
 * smoothly and system speech recognition (SenseVoice / Whisper) transcribes it accurately.
 */
export function prepareQuestionForSpeech(raw: string): string {
  const cleaned = raw
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/\*\*([^*]+)\*\*/g, '$1')
    .replace(/__([^_]+)__/g, '$1')
    .replace(/^\s*(?:Q\d+|第\s*\d+\s*题|\d+)\s*[.、:：)\]]\s*/i, '')
    .replace(/[#>*_~]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();

  if (!cleaned) return '';
  if (/[。！？?!]$/.test(cleaned)) {
    return cleaned;
  }
  return `${cleaned}。`;
}

function voiceScore(v: Pick<SpeechSynthesisVoice, 'name' | 'lang'>): number {
  const lang = (v.lang || '').toLowerCase();
  const name = (v.name || '').toLowerCase();
  let score = 0;

  if (lang === 'zh-cn' || lang === 'zh_cn') score += 100;
  else if (lang.startsWith('zh')) score += 60;
  else return -1;

  if (name.includes('natural') || name.includes('online')) score += 40;
  if (name.includes('yunxi') || name.includes('xiaoxiao')) score += 35;
  if (name.includes('kangkang')) score += 28;
  if (name.includes('yaoyao')) score += 25;
  if (name.includes('huihui')) score += 20;
  if (name.includes('microsoft')) score += 10;

  return score;
}

/**
 * Ranks available Chinese SpeechSynthesis voices with natural Mandarin interviewer voices first.
 */
export function rankZhVoices<T extends Pick<SpeechSynthesisVoice, 'name' | 'lang' | 'voiceURI'>>(
  voices: readonly T[]
): T[] {
  return voices
    .filter((v) => voiceScore(v) >= 0)
    .sort((a, b) => voiceScore(b) - voiceScore(a) || a.name.localeCompare(b.name));
}

/**
 * Formats a concise Chinese label for voice picker dropdowns.
 */
export function formatVoiceLabel(v: Pick<SpeechSynthesisVoice, 'name' | 'lang'>): string {
  const name = (v.name || '').trim();
  const lower = name.toLowerCase();
  if (lower.includes('yunxi')) return '云希（自然男声）';
  if (lower.includes('xiaoxiao')) return '晓晓（自然女声）';
  if (lower.includes('kangkang')) return 'Microsoft Kangkang（中文男声）';
  if (lower.includes('yaoyao')) return 'Microsoft Yaoyao（中文女声）';
  if (lower.includes('huihui')) return 'Microsoft Huihui（中文女声）';
  return name.replace(/\s*-\s*Chinese.*$/i, '').trim() || v.lang || '中文语音';
}

export function listSpeechVoiceOptions(): SpeechVoiceOption[] {
  const options: SpeechVoiceOption[] = [];
  if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
    const ranked = rankZhVoices(window.speechSynthesis.getVoices());
    for (const v of ranked) {
      options.push({
        id: v.voiceURI,
        label: formatVoiceLabel(v),
        lang: v.lang,
      });
    }
  }
  options.push({
    id: NATIVE_SAPI_VOICE_ID,
    label: 'Windows 系统原生朗读（SAPI 保底）',
    lang: 'zh-CN',
    isNativeFallback: true,
  });
  return options;
}

export interface SpeakQuestionOptions {
  text: string;
  voiceId?: string;
  rate?: number;
  nativeSpeak?: (text: string, rate: number) => Promise<void>;
  nativeStop?: () => Promise<void>;
  onStart?: () => void;
  onEnd?: () => void;
  onError?: (message: string) => void;
}

let activeSpeakSeq = 0;
let activeWatchdog: ReturnType<typeof setTimeout> | null = null;

function clearWatchdog() {
  if (activeWatchdog) {
    clearTimeout(activeWatchdog);
    activeWatchdog = null;
  }
}

export function stopAllSpeech(nativeStop?: () => Promise<void>) {
  activeSpeakSeq += 1;
  clearWatchdog();
  if (typeof window !== 'undefined' && 'speechSynthesis' in window) {
    try {
      window.speechSynthesis.cancel();
    } catch {
      // Ignore WebView2 cancel errors when queue is empty
    }
  }
  if (nativeStop) {
    void nativeStop().catch(() => {});
  }
}

/**
 * Speaks an interviewer question through the default Windows audio output device so BOTH
 * the candidate's ears and WASAPI system loopback speech recognition hear it clearly.
 * Uses WebView2 speechSynthesis first (OneCore / Edge Chinese voices) and automatically
 * falls back to native Windows SAPI if WebView2 speech fails or stalls.
 */
export function speakQuestionAudio(opts: SpeakQuestionOptions): void {
  const prepared = prepareQuestionForSpeech(opts.text);
  if (!prepared) {
    opts.onEnd?.();
    return;
  }

  stopAllSpeech(opts.nativeStop);
  const seq = activeSpeakSeq;
  const clampedRate = Math.min(1.5, Math.max(0.75, opts.rate ?? 1.0));

  const runNativeFallback = () => {
    if (seq !== activeSpeakSeq) return;
    if (!opts.nativeSpeak) {
      opts.onError?.('当前环境不支持语音朗读，请检查系统语音包。');
      opts.onEnd?.();
      return;
    }
    opts.onStart?.();
    void opts
      .nativeSpeak(prepared, clampedRate)
      .then(() => {
        if (seq === activeSpeakSeq) {
          opts.onEnd?.();
        }
      })
      .catch((err: unknown) => {
        if (seq === activeSpeakSeq) {
          opts.onError?.(err instanceof Error ? err.message : String(err));
          opts.onEnd?.();
        }
      });
  };

  const forceNative = opts.voiceId === NATIVE_SAPI_VOICE_ID;
  const hasWebSpeech =
    !forceNative &&
    typeof window !== 'undefined' &&
    'speechSynthesis' in window &&
    typeof SpeechSynthesisUtterance !== 'undefined';

  if (!hasWebSpeech) {
    runNativeFallback();
    return;
  }

  try {
    const synth = window.speechSynthesis;
    const voices = rankZhVoices(synth.getVoices());
    const chosen =
      (opts.voiceId ? voices.find((v) => v.voiceURI === opts.voiceId) : null) ?? voices[0] ?? null;

    if (!chosen && opts.nativeSpeak) {
      runNativeFallback();
      return;
    }

    const utterance = new SpeechSynthesisUtterance(prepared);
    utterance.lang = chosen?.lang || 'zh-CN';
    if (chosen) utterance.voice = chosen;
    utterance.rate = clampedRate;
    utterance.volume = 1.0;

    let started = false;
    let settled = false;

    const finish = () => {
      if (settled) return;
      settled = true;
      clearWatchdog();
      if (seq === activeSpeakSeq) {
        opts.onEnd?.();
      }
    };

    utterance.onstart = () => {
      if (seq !== activeSpeakSeq) return;
      started = true;
      clearWatchdog();
      opts.onStart?.();
    };

    utterance.onend = () => {
      finish();
    };

    utterance.onerror = (ev) => {
      clearWatchdog();
      if (seq !== activeSpeakSeq || settled) return;
      if (ev.error === 'interrupted' || ev.error === 'canceled') {
        finish();
        return;
      }
      if (!started && opts.nativeSpeak) {
        settled = true;
        try {
          synth.cancel();
        } catch {
          // Ignore
        }
        runNativeFallback();
        return;
      }
      opts.onError?.(`语音朗读失败（${ev.error}），可切换为 Windows 原生朗读重试。`);
      finish();
    };

    // Guard against WebView2 silently dropping utterance events without throwing.
    activeWatchdog = setTimeout(() => {
      if (seq === activeSpeakSeq && !started && !settled) {
        settled = true;
        try {
          synth.cancel();
        } catch {
          // Ignore
        }
        runNativeFallback();
      }
    }, 1100);

    synth.speak(utterance);
  } catch {
    runNativeFallback();
  }
}
