import { describe, expect, it } from 'vitest';
import {
  isBackchannelOrFiller,
  isPureLeadInWithoutTopic,
  looksIncompleteSentence,
  mergeSpeechFragments,
} from './voiceTurn';

describe('voiceTurn smart interviewer speech filtering & buffering', () => {
  it('filters polite backchannels, mic checks, and tiny noise fragments', () => {
    expect(isBackchannelOrFiller('好的，你继续')).toBe(true);
    expect(isBackchannelOrFiller('嗯，没错')).toBe(true);
    expect(isBackchannelOrFiller('嗯好的谢谢')).toBe(true);
    expect(isBackchannelOrFiller('了解了，挺好的')).toBe(true);
    expect(isBackchannelOrFiller('听得见吗？')).toBe(true);
    expect(isBackchannelOrFiller('可以的')).toBe(true);
    expect(isBackchannelOrFiller('OK')).toBe(true);
    expect(isBackchannelOrFiller('嗯')).toBe(true);
  });

  it('keeps real technical interview questions', () => {
    expect(isBackchannelOrFiller('Python 的列表和元组有什么区别')).toBe(false);
    expect(isBackchannelOrFiller('说说等价类划分和边界值')).toBe(false);
    expect(isBackchannelOrFiller('HTTP 401 和 403 区别？')).toBe(false);
    expect(isBackchannelOrFiller('接口自动化怎么管理测试数据')).toBe(false);
  });

  it('defers unfinished connectors, lead-ins, and short trailing-comma pauses', () => {
    expect(looksIncompleteSentence('我想问一下')).toBe(true);
    expect(looksIncompleteSentence('刚才你说用过 pytest，然后')).toBe(true);
    expect(looksIncompleteSentence('关于这个接口测试，就是')).toBe(true);
    expect(looksIncompleteSentence('你在简历里写了自动化测试，')).toBe(true);
    expect(looksIncompleteSentence('下一个问题')).toBe(true);
    expect(looksIncompleteSentence('If we have high traffic and')).toBe(true);
  });

  it('does not unnecessarily delay complete questions', () => {
    expect(looksIncompleteSentence('Python 里的装饰器是什么？')).toBe(false);
    expect(looksIncompleteSentence('Python 的列表和元组有什么区别')).toBe(false);
    expect(looksIncompleteSentence('说说等价类划分和边界值分析')).toBe(false);
    expect(looksIncompleteSentence('你在简历里写了自动化测试，你是怎么设计框架的？')).toBe(false);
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
