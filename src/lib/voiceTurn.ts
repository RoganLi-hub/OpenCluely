export const INCOMPLETE_SENTENCE_DELAY_MS = 1500;
export const PENDING_CONTEXT_TTL_MS = 15000;
export const EARLY_SUPERSEDE_WINDOW_MS = 4000;
export const EARLY_SUPERSEDE_MAX_CHARS = 30;

export type TurnIntent = 'ignore_noise' | 'context_lead_in' | 'actionable_question';

const PUNCT_REGEX = /[\s，。！？、,.!?;；:："'“”‘’()（）[\]【】\-—~～…·《》]/g;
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
  '嗯明白',
  '嗯了解',
  '哦',
  '哦哦',
  '噢',
  '啊',
  '呃',
  '额',
  '那个',
  '这个',
  '好',
  '好的',
  '好滴',
  '好哒',
  '好嘞',
  '行',
  '行行',
  '可以',
  '可以的',
  '行可以',
  '没问题',
  '没事',
  '没事儿',
  '对',
  '对对',
  '对的对的',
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
  '大概了解了',
  '懂了',
  '清楚了',
  '收到',
  '知道了',
  '谢谢',
  '感谢',
  '辛苦了',
  '不客气',
  '拜拜',
  '再见',
  '好的谢谢',
  '嗯谢谢',
  '好谢谢',
  '你继续',
  '请继续',
  '你继续说',
  '接着说',
  '好的你继续',
  '好的继续',
  '嗯你继续',
  '行你继续',
  '继续吧',
  '继续说',
  '稍等',
  '稍等一下',
  '等一下',
  '不好意思',
  '抱歉',
  '没事你慢慢说',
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

const PURE_LOGISTICS_PHRASES = [
  '听得见吗',
  '听得到吗',
  '能听到吗',
  '能听见吗',
  '能听清吗',
  '声音清晰吗',
  '听我说话',
  '看得到吗',
  '能看到吗',
  '看到屏幕吗',
  '能看到屏幕吗',
  '开下摄像头',
  '打开摄像头',
  '重新连一下',
  '声音有点小',
  '稍等一下',
  '等我一下',
  '我看一下简历',
  '我翻一下简历',
  '我看下你简历',
  '我打开一下',
  '可以开始了吗',
  '准备好没',
  '准备好了吗',
  '现在方便吗',
  '能看见我吗',
  '画面能看到吗',
];

const AMBIGUOUS_LOGISTICS_PHRASES = ['麦克风', '共享屏幕', '网络卡', '有点卡', '听不清'];

const TECH_PROBE_CUES = [
  '原理',
  '底层',
  '机制',
  '架构',
  '设计',
  '测试',
  '用例',
  '接口',
  '自动化',
  '性能',
  '压测',
  '抓包',
  '权限',
  '安全',
  '越权',
  '漏测',
  '排查',
  '定位',
  '实现',
  '代码',
  '算法',
  '协议',
  '并发',
  '索引',
  '事务',
  '内存',
  '锁',
  '优化',
  '缺陷',
  '禅道',
  '黑盒',
  '白盒',
  '实习',
  '项目',
  '简历',
  '海尔',
  'modbus',
  '莫德巴斯',
  'jetlinks',
  'wireshark',
  'jmeter',
  'postman',
  'python',
  'java',
  'pytest',
  'junit',
  'mysql',
  'linux',
  'sql',
  'http',
  'tcp',
  'bug',
];

const DECLARATIVE_ACK_REGEX =
  /^(?:嗯|哦|好(?:的)?|行|对(?:的)?|没错|了解(?:了)?|明白(?:了)?|清楚(?:了)?|收到|可以(?:的)?)(?:我看到|我看|我知道|挺好的|不错|没问题|那我们先这样|那这个先这样)/;

const COMPANY_INTRO_MARKERS = [
  '我们团队',
  '我们部门',
  '我们公司',
  '我们这边主要',
  '我们目前主要',
  '今天面试大概',
  '面试流程大概',
  '面试分为',
  '后续会有hr',
  'hr会联系你',
  '大概了解了',
  '我大概清楚了',
  '你刚刚说得挺',
  '行那这个先这样',
  '好的那我们看下一个',
];

const QUESTION_TRIGGERS = [
  // Direct interrogatives & natural spoken Chinese technical probes (even when ASR omits '?')
  '为什么',
  '为啥',
  '怎么',
  '咋办',
  '咋做',
  '如何',
  '什么是',
  '啥是',
  '是什么',
  '指什么',
  '什么意思',
  '什么区别',
  '有什么区别',
  '区别在哪',
  '区别是',
  '什么场景',
  '什么情况下',
  '什么原因',
  '什么方案',
  '什么框架',
  '什么工具',
  '什么数据库',
  '什么指标',
  '有什么不同',
  '有什么',
  '有哪些',
  '原理',
  '底层',
  '实现原理',
  '工作机制',
  '核心机制',
  '优缺点',
  '利弊',
  '对比',
  '区别',
  '怎么测',
  '怎么测试',
  '怎么设计',
  '怎么排查',
  '怎么定位',
  '怎么复现',
  '怎么解决',
  '怎么避免',
  '怎么优化',
  '怎么保证',
  '怎么处理',
  '怎么做',
  '怎么实现',
  '怎么管理',
  '怎么选型',
  '怎么评估',
  '怎么判断',
  '如何测',
  '如何测试',
  '如何设计',
  '如何保证',
  '如何避免',
  '如何优化',
  '如何解决',
  '如何排查',
  '如何定位',
  '会不会',
  '有没有',
  '能不能',
  '是不是',
  '是否',
  '哪些',
  '哪种',
  '哪个',
  '哪里',
  '多少',
  '复杂度',
  '瓶颈',
  '踩过什么坑',
  '遇到什么难点',
  '最大的难点',
  '为什么选',
  '为什么不用',
  '如果不',
  '如果线上',
  '如果出现',
  '如果挂了',
  '如果超时',
  '如果发生',
  '假如',
  '假设',
  '会怎么样',
  '怎么办',
  // Software testing high-frequency examination terms
  '测试用例',
  '设计用例',
  '用例要素',
  '等价类',
  '边界值',
  '判定表',
  '因果图',
  '正交法',
  '漏测',
  '偶现',
  '开发不认',
  '状态码',
  '抓包',
  '压测',
  '慢查询',
  '索引失效',
  '生命周期',
  '测试金字塔',
  '测试左移',
  'qps',
  'tps',
  'p90',
  // Short follow-ups, self-intro & closing probes
  '还有吗',
  '还有别的',
  '还有其他',
  '然后呢',
  '能优化吗',
  '自我介绍',
  '个人介绍',
  '介绍下自己',
  '介绍一下自己',
  '先介绍',
  '背景介绍',
  '做一个',
  '做个',
  '为什么离职',
  '职业规划',
  '反问',
  '还有什么问题想问',
  '有什么想问我',
  '了解多少',
  // Chinese interview imperative examination verbs & inquiry phrases
  '讲一下',
  '讲一讲',
  '讲下',
  '讲讲',
  '说一下',
  '说一说',
  '说下',
  '说说',
  '介绍一下',
  '介绍下',
  '聊一下',
  '聊一聊',
  '聊下',
  '聊聊',
  '谈谈',
  '谈一下',
  '谈一谈',
  '谈下',
  '解释一下',
  '描述一下',
  '说明一下',
  '阐述一下',
  '简述',
  '概述',
  '总结一下',
  '展开讲',
  '展开说',
  '展开',
  '具体说说',
  '具体讲讲',
  '具体怎么做',
  '细说',
  '补充一下',
  '深入一下',
  '举个例子',
  '举例说明',
  '举例',
  '请你',
  '请问',
  '请说',
  '请讲',
  '给我讲',
  '给我说',
  '怎么看',
  '什么叫',
  '写一下',
  '手写',
  '手撕',
  '算法题',
  '编程题',
  '代码题',
  '力扣',
  'leetcode',
  '写一个',
  '写个',
  '实现一个',
  '写段代码',
  '写sql',
  '写个sql',
  '写条sql',
  '设计一个',
  '设计一下',
  '请解释',
  '详细说',
  '复盘一下',
  '分析一下',
  '排查思路',
  '解决思路',
  '的认识',
  '的理解',
  '的看法',
  '的了解',
  '的要素',
  '的作用',
  '的流程',
  '的步骤',
  '的思路',
  '的方案',
  '你的理解',
  '怎么理解',
  '如何理解',
  '你的看法',
];

const CONTEXT_LEAD_IN_PHRASES = [
  '我看你简历',
  '看你简历',
  '你简历里',
  '你简历上',
  '你在简历里',
  '刚才你说',
  '你刚才说',
  '你刚才提到',
  '刚才你提到',
  '刚才提到',
  '刚刚你说',
  '你刚刚说',
  '你刚刚提到',
  '刚刚你提到',
  '你刚才讲',
  '刚才你讲',
  '前面你提到',
  '你前面说',
  '前面你说',
  '下一个问题',
  '下面问一个',
  '再问一个',
  '关于这个',
  '针对这个',
  '接下来聊聊',
  '我们聊聊你的',
  '关于你的项目',
  '你这个项目',
  '你测试的项目',
  '你实习的',
];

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
  '刚才你提到',
  '你刚刚说',
  '你刚刚提到',
  '你前面说',
  '前面你提到',
  '下一个问题',
  '还有一个问题',
  '再问一个问题',
];

const INCOMPLETE_EN_SUFFIX_REGEX =
  /\b(?:and|but|so|because|if|like|for example|about|regarding|actually|basically)$/i;

const CODING_SIGNALS = [
  '手撕',
  '手写',
  '算法题',
  '编程题',
  '代码题',
  '力扣',
  'leetcode',
  '写一段代码',
  '写段代码',
  '写一下代码',
  '写代码',
  '写一个函数',
  '写个函数',
  '实现一个',
  '写个sql',
  '写条sql',
  '写sql',
  'sql语句',
  '手写sql',
  '反转链表',
  '合并两个有序',
  'lru缓存',
  '快排',
  '快速排序',
  '归并排序',
  '冒泡排序',
  '二分查找',
  '滑动窗口',
  '生产者消费者',
  '交替打印',
  '单例模式代码',
  '给出代码',
  '极简代码',
];

export function stripVoicePunctuation(text: string): string {
  return text.replace(PUNCT_REGEX, '');
}

function isDeviceOrLogisticsCheck(stripped: string): boolean {
  if (PURE_LOGISTICS_PHRASES.some((p) => stripped.includes(p))) {
    return true;
  }
  if (AMBIGUOUS_LOGISTICS_PHRASES.some((p) => stripped.includes(p))) {
    const lower = stripped.toLowerCase();
    if (stripped.length <= 16 && !TECH_PROBE_CUES.some((cue) => lower.includes(cue))) {
      return true;
    }
  }
  return false;
}

function hasStrongQuestionIntent(trimmed: string, stripped: string): boolean {
  if (isDeviceOrLogisticsCheck(stripped)) return false;
  if (/[?？]$/.test(trimmed)) return true;

  const lower = stripped.toLowerCase();
  if (QUESTION_TRIGGERS.some((trigger) => lower.includes(trigger))) {
    return true;
  }

  // Spoken Chinese "什么 + ..." while excluding negated "没什么/不算什么/谈不上什么"
  let pos = 0;
  while (true) {
    const idx = stripped.indexOf('什么', pos);
    if (idx === -1) break;
    const before1 = idx >= 1 ? stripped.slice(idx - 1, idx) : '';
    const before2 = idx >= 2 ? stripped.slice(idx - 2, idx) : '';
    const before3 = idx >= 3 ? stripped.slice(idx - 3, idx) : '';
    const negated = before1 === '没' || before2 === '不算' || before3 === '谈不上';
    if (!negated) return true;
    pos = idx + 2;
  }

  return false;
}

function isCompanyIntroOrChitchat(stripped: string): boolean {
  const lower = stripped.toLowerCase();
  return COMPANY_INTRO_MARKERS.some((marker) => lower.includes(marker));
}

function isContextLeadInPhrase(trimmed: string, stripped: string): boolean {
  if (looksIncompleteSentence(trimmed)) return true;
  return CONTEXT_LEAD_IN_PHRASES.some((phrase) => stripped.includes(phrase));
}

/**
 * Returns true for polite interviewer backchannels, mic checks, and tiny noise fragments
 * that should never interrupt or clutter the Answer Deck.
 */
export function isBackchannelOrFiller(text: string): boolean {
  const trimmed = text.trim();
  const stripped = stripVoicePunctuation(trimmed);
  if (!stripped) return true;
  const lower = stripped.toLowerCase();
  if (EXACT_BACKCHANNELS.has(lower)) return true;
  if (COMPOSITE_BACKCHANNEL_REGEX.test(stripped)) return true;
  if (isDeviceOrLogisticsCheck(stripped)) return true;
  if (hasStrongQuestionIntent(trimmed, stripped)) return false;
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
 * so the HUD buffers them briefly to merge with the next speech fragment.
 */
export function looksIncompleteSentence(text: string): boolean {
  const trimmed = text.trim();
  if (!trimmed) return false;
  if (/[?？]$/.test(trimmed)) return false;

  const core = trimmed.replace(TRAILING_WEAK_PUNCT_REGEX, '');
  if (!core) return false;

  if (INCOMPLETE_ZH_SUFFIXES.some((suffix) => core.endsWith(suffix))) {
    return true;
  }
  if (INCOMPLETE_EN_SUFFIX_REGEX.test(core)) {
    return true;
  }

  const strippedLen = stripVoicePunctuation(core).length;
  if (TRAILING_PAUSE_PUNCT_REGEX.test(trimmed) && strippedLen <= 22) {
    return true;
  }

  return false;
}

export function looksLikeCodingQuestion(text: string): boolean {
  const lower = stripVoicePunctuation(text).toLowerCase();
  if (!lower) return false;
  return CODING_SIGNALS.some((sig) => lower.includes(sig));
}

/**
 * Strict 3-tier interviewer turn intent classifier (1 Question = 1 Card):
 * - `ignore_noise`: fillers, mic/device checks, company intros, pure declarative remarks
 * - `context_lead_in`: background setup / unfinished clause buffered up to 15s for merging
 * - `actionable_question`: genuine technical/testing/behavioral question ready for AI answer
 */
export function classifyInterviewerTurn(text: string): TurnIntent {
  const trimmed = text.trim();
  if (!trimmed) return 'ignore_noise';

  const stripped = stripVoicePunctuation(trimmed);
  if (!stripped) return 'ignore_noise';

  if (isBackchannelOrFiller(trimmed)) {
    return 'ignore_noise';
  }

  const isQuestion = hasStrongQuestionIntent(trimmed, stripped);

  if (!isQuestion && isCompanyIntroOrChitchat(stripped)) {
    return 'ignore_noise';
  }

  if (isPureLeadInWithoutTopic(trimmed)) {
    return 'context_lead_in';
  }

  if (looksIncompleteSentence(trimmed)) {
    return 'context_lead_in';
  }

  if (isQuestion) {
    return 'actionable_question';
  }

  if (isContextLeadInPhrase(trimmed, stripped)) {
    return 'context_lead_in';
  }

  // Short declarative confirmations ("好的我看到你用了Python") stay ignored,
  // while direct substantive technical/testing topic prompts auto-trigger cleanly.
  if (DECLARATIVE_ACK_REGEX.test(stripped)) {
    return 'ignore_noise';
  }
  const lower = stripped.toLowerCase();
  if (stripped.length >= 5 && TECH_PROBE_CUES.some((cue) => lower.includes(cue))) {
    return 'actionable_question';
  }

  return 'ignore_noise';
}

/**
 * Smart tiered auto-flush delay: fast 220ms for crisp complete questions (including `。`/`？`),
 * 650ms for short/unpunctuated fragments, and 220ms once 3+ fragments have already accumulated.
 */
export function computeAutoFlushDelayMs(
  combinedText: string,
  latestFragment: string,
  partsCount: number
): number {
  if (partsCount >= 3) return 220;
  const trimmed = latestFragment.trim();
  const coreChars = stripVoicePunctuation(combinedText).length;
  const endsTerminal = /[?？。!！]$/.test(trimmed);
  const isCrispComplete =
    !looksIncompleteSentence(trimmed) && ((endsTerminal && coreChars >= 8) || coreChars >= 16);
  return isCrispComplete ? 220 : 650;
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
