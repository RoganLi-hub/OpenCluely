export const INCOMPLETE_SENTENCE_DELAY_MS = 1500;
export const EARLY_SUPERSEDE_WINDOW_MS = 4000;
export const EARLY_SUPERSEDE_MAX_CHARS = 30;

const PUNCT_REGEX = /[\s，。！？、,.!?;；:："'“”‘’()（）[\]【】\-—~～…·]/g;
const TRAILING_WEAK_PUNCT_REGEX = /[，,、：:;；….\-—~～\s]+$/;
const TRAILING_PAUSE_PUNCT_REGEX = /(?:[，,、：:]|\.{2,}|…+)$/;

const EXACT_BACKCHANNELS = new Set([
  '你好',
  '您好',
  '喂',
  '喂喂',
  '哈喽',
  '嗯',
  '嗯嗯',
  '嗯好',
  '嗯好的',
  '嗯对',
  '嗯没错',
  '嗯可以',
  '嗯行',
  '哦',
  '哦哦',
  '噢',
  '啊',
  '呃',
  '额',
  '好',
  '好的',
  '好滴',
  '好哒',
  '好嘞',
  '行',
  '行行',
  '可以',
  '可以的',
  '没问题',
  '没事',
  '没事儿',
  '对',
  '对对',
  '对的',
  '没错',
  '是的',
  '是的是的',
  '挺好的',
  '不错',
  '挺不错',
  '很好',
  '明白',
  '明白了',
  '了解',
  '了解了',
  '懂了',
  '清楚了',
  '收到',
  '知道了',
  '谢谢',
  '感谢',
  '辛苦了',
  '不客气',
  '好的谢谢',
  '嗯谢谢',
  '好谢谢',
  '你继续',
  '请继续',
  '你继续说',
  '好的你继续',
  '好的继续',
  '嗯你继续',
  '行你继续',
  '继续吧',
  '继续说',
  '听得见吗',
  '听得到吗',
  '能听到吗',
  '能听见吗',
  '能听清吗',
  '声音清晰吗',
  '看得到吗',
  '能看到屏幕吗',
  '稍等',
  '稍等一下',
  '等一下',
  '不好意思',
  '抱歉',
  'ok',
  'okay',
  'yes',
  'yeah',
  'yep',
  'sure',
  'right',
  'gotit',
  'isee',
  'thanks',
  'thankyou',
  'goahead',
  'continue',
  'hello',
  'hi',
  'uhhuh',
  'mmhmm',
]);

const COMPOSITE_BACKCHANNEL_REGEX =
  /^(?:嗯+|哦+|噢+|啊+|好(?:的|滴|哒|嘞)?|行|对(?:的)?|没错|是的|可以(?:的)?|明白(?:了)?|了解(?:了)?|懂了|清楚(?:了)?|收到|知道了|没问题|挺好的|挺不错|不错|很好|谢谢|感谢|辛苦了|那|你?请?继续(?:说|吧)?){1,4}$/;

const PURE_LEAD_INS = new Set([
  '我想问',
  '我想问一下',
  '想问一下',
  '想了解一下',
  '请问一下',
  '请问',
  '再问一下',
  '顺便问一下',
  '这里问一下',
  '主要想问',
  '那我想问一下',
  '那我问一下',
  '我问一下',
  '下一个问题',
  '那下一个问题',
  '还有一个问题',
  '再问一个问题',
  '再问一个',
  '关于这个',
  '针对这个',
  '对于这个',
  '就是说',
  '就是',
  '然后',
  '但是',
  '不过',
  '如果',
  '比如',
  '比如说',
]);

const INCOMPLETE_ZH_SUFFIXES = [
  '就是说',
  '也就是说',
  '还有就是',
  '主要是',
  '就是',
  '然后',
  '但是',
  '不过',
  '而且',
  '并且',
  '或者',
  '另外',
  '此外',
  '如果',
  '假如',
  '要是',
  '因为',
  '所以',
  '虽然',
  '既然',
  '那么',
  '比如说',
  '比如',
  '例如',
  '关于这个',
  '针对这个',
  '对于这个',
  '关于',
  '我想问一下',
  '想问一下',
  '想了解一下',
  '请问一下',
  '再问一下',
  '顺便问一下',
  '这里问一下',
  '主要想问',
  '我想问',
  '我问一下',
  '你在简历里',
  '你简历里',
  '你简历上',
  '我看你简历',
  '刚才你说',
  '你刚才说',
  '你刚才提到',
  '你前面说',
  '前面你提到',
  '下一个问题',
  '还有一个问题',
  '再问一个问题',
];

const INCOMPLETE_EN_SUFFIX_REGEX =
  /\b(?:and|but|so|because|if|like|for example|about|regarding|actually|basically)$/i;

export function stripVoicePunctuation(text: string): string {
  return text.replace(PUNCT_REGEX, '');
}

/**
 * Returns true for polite interviewer backchannels, mic checks, and tiny noise fragments
 * that should never interrupt or clutter the Answer Deck.
 */
export function isBackchannelOrFiller(text: string): boolean {
  const stripped = stripVoicePunctuation(text.trim());
  if (!stripped) return true;
  const lower = stripped.toLowerCase();
  if (EXACT_BACKCHANNELS.has(lower)) return true;
  if (COMPOSITE_BACKCHANNEL_REGEX.test(stripped)) return true;
  if (stripped.length <= 3) return true;
  return false;
}

/**
 * Returns true if the buffered phrase is ONLY a conversational lead-in with no real topic
 * (e.g. "我想问一下"), so a timeout flush won't waste an AI call on an empty opener.
 */
export function isPureLeadInWithoutTopic(text: string): boolean {
  const stripped = stripVoicePunctuation(text.trim());
  if (!stripped) return true;
  if (PURE_LEAD_INS.has(stripped)) return true;
  const withoutPrefix = stripped.replace(/^(?:嗯+|哦+|好(?:的|吧)?|行|对(?:的)?|那)+/, '');
  return !withoutPrefix || PURE_LEAD_INS.has(withoutPrefix);
}

/**
 * Detects unfinished sentences (trailing connectors, lead-ins, or short pause-comma clauses)
 * so the HUD buffers them briefly (1.5s) to merge with the next speech fragment.
 */
export function looksIncompleteSentence(text: string): boolean {
  const trimmed = text.trim();
  if (!trimmed) return false;

  // An explicit question mark means the utterance is already a complete question.
  if (/[?？]$/.test(trimmed)) return false;

  const core = trimmed.replace(TRAILING_WEAK_PUNCT_REGEX, '');
  if (!core) return false;

  if (INCOMPLETE_ZH_SUFFIXES.some((suffix) => core.endsWith(suffix))) {
    return true;
  }

  if (INCOMPLETE_EN_SUFFIX_REGEX.test(core)) {
    return true;
  }

  // Trailing comma/colon/ellipsis on a short clause usually signals a mid-question pause.
  const strippedLen = stripVoicePunctuation(core).length;
  if (TRAILING_PAUSE_PUNCT_REGEX.test(trimmed) && strippedLen <= 22) {
    return true;
  }

  return false;
}

/**
 * Merges two adjacent speech fragments naturally (avoiding awkward spaces inside Chinese text).
 */
export function mergeSpeechFragments(first: string, second: string): string {
  const a = first.trim();
  const b = second.trim();
  if (!a) return b;
  if (!b) return a;

  const endsWithPunct = /[，,。！？?!：:;；、….\-—]$/.test(a);
  const aEndsCjk = /[\u4e00-\u9fff]$/.test(a);
  const bStartsCjk = /^[\u4e00-\u9fff]/.test(b);

  if (endsWithPunct) {
    return aEndsCjk || bStartsCjk || /[，。！？：；、…—]$/.test(a) ? `${a}${b}` : `${a} ${b}`;
  }
  if (aEndsCjk && bStartsCjk) {
    return `${a}，${b}`;
  }
  return `${a} ${b}`;
}
