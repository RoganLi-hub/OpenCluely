import { describe, expect, it } from 'vitest';
import { formatVoiceLabel, prepareQuestionForSpeech, rankZhVoices } from './speechTts';

describe('speechTts helpers for mock interviewer audio', () => {
  it('normalizes markdown and question numbering for natural Mandarin speech', () => {
    expect(prepareQuestionForSpeech('Q1. 请做一下**个人介绍**')).toBe('请做一下个人介绍。');
    expect(prepareQuestionForSpeech('1、谈一谈对 `Modbus TCP` 协议的理解？')).toBe(
      '谈一谈对 Modbus TCP 协议的理解？'
    );
    expect(prepareQuestionForSpeech('   ')).toBe('');
  });

  it('ranks natural Chinese voices ahead of other locales and excludes non-Chinese voices', () => {
    const voices = [
      { name: 'Microsoft Zira Desktop', lang: 'en-US', voiceURI: 'zira' },
      { name: 'Microsoft Huihui - Chinese (Simplified, PRC)', lang: 'zh-CN', voiceURI: 'huihui' },
      { name: 'Microsoft Kangkang - Chinese (Simplified, PRC)', lang: 'zh-CN', voiceURI: 'kangkang' },
      { name: 'Microsoft Xiaoxiao Online (Natural) - Chinese (Mainland)', lang: 'zh-CN', voiceURI: 'xiaoxiao' },
    ];
    const ranked = rankZhVoices(voices);
    expect(ranked.map((v) => v.voiceURI)).toEqual(['xiaoxiao', 'kangkang', 'huihui']);
  });

  it('formats concise Chinese voice names', () => {
    expect(
      formatVoiceLabel({
        name: 'Microsoft Kangkang - Chinese (Simplified, PRC)',
        lang: 'zh-CN',
      })
    ).toBe('Microsoft Kangkang（中文男声）');
    expect(
      formatVoiceLabel({
        name: 'Microsoft Huihui - Chinese (Simplified, PRC)',
        lang: 'zh-CN',
      })
    ).toBe('Microsoft Huihui（中文女声）');
  });
});
