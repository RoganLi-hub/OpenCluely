import { describe, expect, it } from 'vitest';
import {
  classifyInterviewerTurn,
  computeAutoFlushDelayMs,
  isBackchannelOrFiller,
  isPureLeadInWithoutTopic,
  looksIncompleteSentence,
  looksLikeCodingQuestion,
  mergeSpeechFragments,
} from './voiceTurn';

describe('voiceTurn 3-tier interviewer speech classifier & buffering', () => {
  it('filters polite backchannels, mic checks, company intros, and declarative noise', () => {
    expect(isBackchannelOrFiller('好的，你继续')).toBe(true);
    expect(isBackchannelOrFiller('嗯，没错')).toBe(true);
    expect(isBackchannelOrFiller('嗯好的谢谢')).toBe(true);
    expect(isBackchannelOrFiller('了解了，挺好的')).toBe(true);
    expect(isBackchannelOrFiller('听得见吗？')).toBe(true);
    expect(isBackchannelOrFiller('我看一下简历，稍等一下')).toBe(true);
    expect(isBackchannelOrFiller('可以的')).toBe(true);
    expect(isBackchannelOrFiller('OK')).toBe(true);

    expect(classifyInterviewerTurn('我们团队目前主要做电商中台业务')).toBe('ignore_noise');
    expect(classifyInterviewerTurn('好的我看到你用过Python和Java')).toBe('ignore_noise');
    expect(classifyInterviewerTurn('好的我看到你做过软件测试')).toBe('ignore_noise');
  });

  it('keeps real software testing interview questions as actionable_question', () => {
    expect(classifyInterviewerTurn('Python 的列表和元组有什么区别')).toBe('actionable_question');
    expect(classifyInterviewerTurn('说说等价类划分和边界值')).toBe('actionable_question');
    expect(classifyInterviewerTurn('HTTP 401 和 403 区别？')).toBe('actionable_question');
    expect(classifyInterviewerTurn('给你一个微信发红包功能你怎么测')).toBe('actionable_question');
    expect(classifyInterviewerTurn('如果线上出现了漏测故障你怎么复盘')).toBe('actionable_question');
    expect(classifyInterviewerTurn('浏览器共享屏幕的权限怎么测试')).toBe('actionable_question');
    expect(classifyInterviewerTurn('先做一个简单的个人介绍。')).toBe('actionable_question');
    expect(classifyInterviewerTurn('好的，接下来谈一谈对软件测试的认识和理解。')).toBe(
      'actionable_question'
    );
    expect(classifyInterviewerTurn('你为什么投递咱们海尔的软件测试岗位？')).toBe(
      'actionable_question'
    );
    expect(classifyInterviewerTurn('聊一下你暑期实习做的 Modbus TCP 项目。')).toBe(
      'actionable_question'
    );
    expect(classifyInterviewerTurn('黑盒测试和白盒测试。')).toBe('actionable_question');
  });

  it('classifies resume lead-ins and unfinished connectors as context_lead_in', () => {
    expect(classifyInterviewerTurn('我想问一下')).toBe('context_lead_in');
    expect(classifyInterviewerTurn('请问')).toBe('context_lead_in');
    expect(classifyInterviewerTurn('刚才你说用过 pytest，然后')).toBe('context_lead_in');
    expect(classifyInterviewerTurn('我看你简历里写了接口自动化测试')).toBe('context_lead_in');
    expect(classifyInterviewerTurn('我看你简历里写过软件测试和黑盒测试')).toBe('context_lead_in');
    expect(classifyInterviewerTurn('你在简历里写了自动化测试，')).toBe('context_lead_in');
    expect(looksIncompleteSentence('If we have high traffic and')).toBe(true);
  });

  it('does not unnecessarily delay complete questions and uses crisp tiered debounce', () => {
    expect(looksIncompleteSentence('Python 里的装饰器是什么？')).toBe(false);
    expect(looksIncompleteSentence('Python 的列表和元组有什么区别')).toBe(false);
    expect(computeAutoFlushDelayMs('Python 里的装饰器是什么？', 'Python 里的装饰器是什么？', 1)).toBe(220);
    expect(computeAutoFlushDelayMs('请做一个简短的个人自我介绍。', '请做一个简短的个人自我介绍。', 1)).toBe(220);
    expect(computeAutoFlushDelayMs('说说等价类', '说说等价类', 1)).toBe(650);
    expect(computeAutoFlushDelayMs('a b c', 'c', 3)).toBe(220);
  });

  it('detects coding & SQL prompts accurately', () => {
    expect(looksLikeCodingQuestion('手写一个 Python 装饰器统计耗时')).toBe(true);
    expect(looksLikeCodingQuestion('帮我写个 SQL 查每个部门薪资前两名')).toBe(true);
    expect(looksLikeCodingQuestion('HTTP 401 和 403 有什么区别')).toBe(false);
  });

  it('identifies pure lead-ins without topic for safe timeout discard', () => {
    expect(isPureLeadInWithoutTopic('我想问一下')).toBe(true);
    expect(isPureLeadInWithoutTopic('好的，那我想问一下')).toBe(true);
    expect(isPureLeadInWithoutTopic('下一个问题，')).toBe(true);
    expect(isPureLeadInWithoutTopic('你在简历里写了自动化测试，')).toBe(false);
  });

  it('merges Chinese and mixed speech fragments cleanly', () => {
    expect(
      mergeSpeechFragments('你在简历里写了自动化测试，', '你是怎么设计框架的？')
    ).toBe('你在简历里写了自动化测试，你是怎么设计框架的？');
    expect(mergeSpeechFragments('什么是等价类划分', '能结合登录举个例子吗')).toBe(
      '什么是等价类划分，能结合登录举个例子吗'
    );
    expect(mergeSpeechFragments('我想问一下', 'Python GIL 是什么')).toBe(
      '我想问一下 Python GIL 是什么'
    );
  });
});
