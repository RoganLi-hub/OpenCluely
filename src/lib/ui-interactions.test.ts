// @vitest-environment jsdom
import { flushSync, mount, unmount } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import { defaultSettings } from '../stores/app.svelte';
import AnswerDeck from '../windows/AnswerDeck.svelte';
import CommandPill from '../windows/CommandPill.svelte';
import Onboarding from '../windows/Onboarding.svelte';
import SettingsDrawer from '../windows/SettingsDrawer.svelte';

describe('DropdownMenu & CommandPill interactive flow', () => {
  it('can reopen dropdowns and pick options after auto-collapse signal', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSelectSkill = vi.fn();
    const onPopoverStateChange = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        collapsePopoversTick: 1,
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onSelectSkill,
        onSelectLanguage: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onHideAll: vi.fn(),
        onPopoverStateChange,
      },
    });
    flushSync();

    const getSkillTrigger = () =>
      Array.from(target.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('算法')
      ) as HTMLButtonElement;

    // 1. Open skill dropdown and pick an option even when collapsePopoversTick > 0!
    getSkillTrigger().click();
    flushSync();
    expect(target.querySelector('[role="listbox"]')).not.toBeNull();

    const sysDesignOpt = Array.from(target.querySelectorAll('[role="option"]')).find((b) =>
      b.textContent?.includes('系统设计')
    ) as HTMLButtonElement;
    sysDesignOpt.click();
    flushSync();
    expect(onSelectSkill).toHaveBeenCalledWith('system_design');
    expect(target.querySelector('[role="listbox"]')).toBeNull();

    // 2. Reopening dropdown immediately afterwards MUST keep it open!
    getSkillTrigger().click();
    flushSync();
    expect(target.querySelector('[role="listbox"]')).not.toBeNull();

    unmount(instance);
    target.remove();
  });
});

describe('SettingsDrawer tabs & API key UI', () => {
  it('switches across all settings tabs and saves API keys', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSaveKey = vi.fn();
    const instance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave: vi.fn(),
        onSaveKey,
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const findTab = (label: string) =>
      Array.from(target.querySelectorAll('button')).find((b) =>
        b.textContent?.includes(label)
      ) as HTMLButtonElement;

    findTab('语音与识别').click();
    flushSync();
    expect(target.textContent).toContain('语音识别引擎');

    findTab('模式与资料').click();
    flushSync();
    expect(target.textContent).toContain('个人背景 / 汇报资料上下文');

    findTab('隐身与快捷键').click();
    flushSync();
    expect(target.textContent).toContain('全局快捷键');

    findTab('AI 模型').click();
    flushSync();
    expect(target.textContent).toContain('Google Gemini');
    expect(target.textContent).toContain('OpenAI');
    expect(target.textContent).toContain('Anthropic Claude');

    const geminiInput = target.querySelector('input[type="password"]') as HTMLInputElement;
    geminiInput.value = 'test-gemini-key';
    geminiInput.dispatchEvent(new Event('input', { bubbles: true }));
    const saveBtn = Array.from(target.querySelectorAll('button')).find(
      (b) => b.textContent?.trim() === '保存'
    ) as HTMLButtonElement;
    saveBtn.click();
    flushSync();
    expect(onSaveKey).toHaveBeenCalledWith('gemini', 'test-gemini-key');

    unmount(instance);
    target.remove();
  });
});

describe('Onboarding Step 2 API key setup', () => {
  it('allows selecting provider and saving API key directly in onboarding', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onSaveKey = vi.fn();
    const onOpenUrl = vi.fn();
    const instance = mount(Onboarding, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        githubStats: {
          stars: 1229,
          downloads: 10626,
          forks: 289,
          repoUrl: 'https://github.com/TechyCSR/OpenCluely',
        },
        onSaveKey,
        onOpenUrl,
        onFinish: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('@OpenCluely V2');
    expect(target.querySelector('.opaque-mode')).not.toBeNull();
    expect(target.textContent).toContain('正在初始化隐形 AI 副驾驶');
    expect(target.textContent).toContain('1,229 星标');
    expect(target.textContent).toContain('10,626 次下载');
    const skipBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('跳过')
    ) as HTMLButtonElement;
    skipBtn.click();
    flushSync();
    expect(target.textContent).toContain('共享屏幕完全隐身');
    expect(target.textContent).toContain('离线双路语音');
    expect(target.textContent).toContain('防录屏与防切屏');
    expect(target.textContent).toContain('识图与自动输入');

    const repoBadge = target.querySelector('button[title="在 GitHub 上打开 TechyCSR/OpenCluely"]') as HTMLButtonElement;
    expect(repoBadge.textContent).toContain('1,229');
    expect(repoBadge.textContent).toContain('10,626');
    repoBadge.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/TechyCSR/OpenCluely');

    const continueBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('下一步')
    ) as HTMLButtonElement;
    continueBtn.click();
    flushSync();

    expect(target.textContent).toContain('gemini API 密钥');
    const keyInput = target.querySelector('input[type="password"]') as HTMLInputElement;
    keyInput.value = 'AIza-demo-test-key';
    keyInput.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();

    const saveKeyBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('保存密钥')
    ) as HTMLButtonElement;
    saveKeyBtn.click();
    flushSync();

    expect(onSaveKey).toHaveBeenCalledWith('gemini', 'AIza-demo-test-key');

    unmount(instance);
    target.remove();
  });
});

describe('AnswerDeck auto-type Play/Pause/End & Pill settings click', () => {
  it('renders Pause/Play/End buttons during auto-type and dispatches callbacks', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onPauseAutoType = vi.fn();
    const onStopAutoType = vi.fn();
    const instance = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [
          {
            id: '1',
            prompt: 'solve',
            source: 'screen',
            skillId: 'dsa',
            content: '```cpp\nint x = 1;\n```',
            streaming: false,
            createdAt: Date.now(),
          },
        ],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'typing', typedChars: 4, totalChars: 10 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onPauseAutoType,
        onResumeAutoType: vi.fn(),
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('4/10');
    const pauseBtn = target.querySelector('button[title="暂停自动输入"]') as HTMLButtonElement;
    const stopBtn = target.querySelector('button[title="停止自动输入 (Esc)"]') as HTMLButtonElement;
    expect(pauseBtn).not.toBeNull();
    expect(stopBtn).not.toBeNull();
    pauseBtn.click();
    stopBtn.click();
    expect(onPauseAutoType).toHaveBeenCalledTimes(1);
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();

    // Verify Play (Resume) button when paused
    const pausedTarget = document.createElement('div');
    document.body.appendChild(pausedTarget);
    const onResumeAutoType = vi.fn();
    const pausedInstance = mount(AnswerDeck, {
      target: pausedTarget,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'paused', typedChars: 4, totalChars: 10 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onPauseAutoType: vi.fn(),
        onResumeAutoType,
        onStopAutoType: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(pausedTarget.textContent).toContain('已暂停');
    const playBtn = pausedTarget.querySelector('button[title="继续自动输入"]') as HTMLButtonElement;
    expect(playBtn).not.toBeNull();
    playBtn.click();
    expect(onResumeAutoType).toHaveBeenCalledTimes(1);

    unmount(pausedInstance);
    pausedTarget.remove();
  });

  it('triggers Settings and Snip buttons cleanly and collapses open menus', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onOpenSettings = vi.fn();
    const onSnip = vi.fn();
    const onPopoverStateChange = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        collapsePopoversTick: 0,
        onSnap: vi.fn(),
        onSnip,
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onSelectSkill: vi.fn(),
        onSelectLanguage: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings,
        onHideAll: vi.fn(),
        onPopoverStateChange,
      },
    });
    flushSync();

    const skillBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('算法')
    ) as HTMLButtonElement;
    skillBtn.click();
    flushSync();
    expect(target.querySelector('[role="listbox"]')).not.toBeNull();

    const settingsBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.title.includes('偏好设置与 API 密钥')
    ) as HTMLButtonElement;
    settingsBtn.click();
    flushSync();
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
    expect(target.querySelector('[role="listbox"]')).toBeNull();

    const snipBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.title.includes('框选区域并解答')
    ) as HTMLButtonElement;
    snipBtn.click();
    flushSync();
    expect(onSnip).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });
});

describe('Single-session AnswerDeck, Voice Input, Guide & Logs, and Whisper controls', () => {
  it('renders single-session multi-source turns, loading state, voice button, New Session, and @TechyCSR link', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onToggleMic = vi.fn();
    const onClearHistory = vi.fn();
    const onOpenUrl = vi.fn();
    const onCopyText = vi.fn();
    const onAutoTypeText = vi.fn();
    const onSelectSession = vi.fn();
    const onCreateSession = vi.fn();
    const onDeleteSession = vi.fn();
    const sessionEntries = [
      {
        id: 't1',
        prompt: 'Screen problem',
        source: 'screen' as const,
        skillId: 'dsa',
        content: 'Use two pointers.\n\n```python\ndef two_sum(nums, target):\n    return [0, 1]\n```',
        streaming: false,
        createdAt: Date.now() - 1000,
      },
      {
        id: 't2',
        prompt: 'Capturing selected region and analyzing...',
        source: 'snip' as const,
        skillId: 'dsa',
        content: '',
        streaming: true,
        createdAt: Date.now(),
      },
    ];
    const instance = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        sessions: [
          { id: 'c1', title: 'Chat 1', createdAt: 1, updatedAt: 1, entries: [] },
          { id: 'c2', title: 'Chat 2', createdAt: 2, updatedAt: 2, entries: sessionEntries },
        ],
        activeSessionId: 'c2',
        entries: sessionEntries,
        activeIndex: 1,
        liveTranscript: null,
        listening: false,
        onSelectSession,
        onCreateSession,
        onDeleteSession,
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onToggleMic,
        onOpenUrl,
        onCopyText,
        onAutoTypeText,
        onClearHistory,
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('Use two pointers.');
    expect(target.textContent).toContain('框选');
    expect(target.textContent).toContain('正在分析上下文并生成回答...');
    expect(target.querySelector('aside')).toBeNull();
    expect(target.querySelector('.prose-hud')?.textContent).toContain('def two_sum');
    expect(target.textContent).toContain('2/2 · Chat 2');
    expect(target.textContent).toContain('@TechyCSR');
    expect(target.textContent).toContain('@OpenCluely');

    const prevChatBtn = target.querySelector('button[title="上一个对话"]') as HTMLButtonElement;
    prevChatBtn.click();
    expect(onSelectSession).toHaveBeenCalledWith('c1');

    const micBtn = target.querySelector('button[title*="语音输入"]') as HTMLButtonElement;
    micBtn.click();
    expect(onToggleMic).toHaveBeenCalledTimes(1);

    const toggleCodeBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('代码 (1)')
    ) as HTMLButtonElement;
    toggleCodeBtn.click();
    flushSync();
    expect(target.querySelector('aside')).not.toBeNull();
    expect(target.textContent).toContain('代码侧栏');
    expect(target.querySelector('.prose-hud')?.textContent).not.toContain('def two_sum');

    const sidebarCopyBtn = Array.from(target.querySelectorAll('aside button')).find((b) =>
      b.textContent?.trim() === '复制'
    ) as HTMLButtonElement;
    sidebarCopyBtn.click();
    expect(onCopyText).toHaveBeenCalledWith('def two_sum(nums, target):\n    return [0, 1]');

    const sidebarTypeBtn = Array.from(target.querySelectorAll('aside button')).find((b) =>
      b.textContent?.trim() === '输入'
    ) as HTMLButtonElement;
    sidebarTypeBtn.click();
    expect(onAutoTypeText).toHaveBeenCalledWith('def two_sum(nums, target):\n    return [0, 1]');

    toggleCodeBtn.click();
    flushSync();
    expect(target.querySelector('aside')).toBeNull();
    expect(target.querySelector('.prose-hud')?.textContent).toContain('def two_sum');

    const newChatBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('新建对话')
    ) as HTMLButtonElement;
    newChatBtn.click();
    expect(onCreateSession).toHaveBeenCalledTimes(1);

    const deleteChatBtn = target.querySelector('button[title="删除当前对话"]') as HTMLButtonElement;
    deleteChatBtn.click();
    expect(onDeleteSession).toHaveBeenCalledWith('c2');

    const authorBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('@TechyCSR')
    ) as HTMLButtonElement;
    authorBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://techycsr.dev');

    const xBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('@OpenCluely')
    ) as HTMLButtonElement;
    xBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://x.com/OpenCluely');

    unmount(instance);
    target.remove();
  });

  it('opens Guide & Logs tab and exposes Pause/Cancel on Whisper download', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onPauseDownload = vi.fn();
    const onCancelDownload = vi.fn();
    const onRefreshLogs = vi.fn();
    const onOpenUrl = vi.fn();
    const onResetDefaults = vi.fn();
    const onRestartOnboarding = vi.fn();
    const instance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: {
          modelId: 'small.q5_0',
          downloadedBytes: 5_242_880,
          totalBytes: 10_485_760,
          percent: 50,
          done: false,
          status: 'downloading',
          error: null,
        },
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        githubStats: {
          stars: 1229,
          downloads: 10626,
          forks: 289,
          repoUrl: 'https://github.com/TechyCSR/OpenCluely',
        },
        logs: [
          { id: 1, timestampMs: 1700000000000, level: 'ERROR', source: 'ai::router', message: 'test err' },
        ],
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onPauseDownload,
        onResumeDownload: vi.fn(),
        onCancelDownload,
        onRefreshLogs,
        onClearLogs: vi.fn(),
        onCopyText: vi.fn(),
        onOpenUrl,
        onSaveProfile: vi.fn(),
        onResetDefaults,
        onRestartOnboarding,
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    expect(target.querySelector('button[title="Start from the Onboarding setup screen"]')).toBeNull();
    const starsBtn = target.querySelector('button[title="在 GitHub 上为 TechyCSR/OpenCluely 点赞"]') as HTMLButtonElement;
    expect(starsBtn.textContent).toContain('1,229');
    starsBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://github.com/TechyCSR/OpenCluely');

    const resetBtn = target.querySelector('button[title="将所有偏好设置恢复为默认值"]') as HTMLButtonElement;
    resetBtn.click();
    flushSync();
    expect(onResetDefaults).toHaveBeenCalledTimes(1);
    expect(target.textContent).toContain('所有设置已恢复为默认值');

    const voiceTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('语音与识别')
    ) as HTMLButtonElement;
    voiceTab.click();
    flushSync();

    const infoBtn = target.querySelector('button[title="查看说明"]') as HTMLButtonElement;
    expect(infoBtn).not.toBeNull();
    infoBtn.click();
    flushSync();
    expect(target.textContent).toContain('零接口费用');

    const pauseBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('暂停')
    ) as HTMLButtonElement;
    const cancelBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('取消')
    ) as HTMLButtonElement;
    pauseBtn.click();
    cancelBtn.click();
    expect(onPauseDownload).toHaveBeenCalledTimes(1);
    expect(onCancelDownload).toHaveBeenCalledTimes(1);

    const logsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('指南与日志')
    ) as HTMLButtonElement;
    logsTab.click();
    flushSync();
    expect(onRefreshLogs).toHaveBeenCalledTimes(1);
    expect(target.textContent).toContain('快速上手指南');
    expect(target.textContent).toContain('test err');
    expect(target.textContent).toContain('@TechyCSR');
    expect(target.textContent).toContain('@OpenCluely');

    const onboardingBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('重新打开引导页')
    ) as HTMLButtonElement;
    onboardingBtn.click();
    expect(onRestartOnboarding).toHaveBeenCalledTimes(1);

    const aboutTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.trim() === '关于'
    ) as HTMLButtonElement;
    aboutTab.click();
    flushSync();
    expect(target.textContent).toContain('@OpenCluely V2');
    expect(target.textContent).toContain('原作者与维护者');
    expect(target.textContent).toContain('主页 · techycsr.dev');
    const websiteBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('主页 · techycsr.dev')
    ) as HTMLButtonElement;
    websiteBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://techycsr.dev');

    const xBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('@OpenCluely')
    ) as HTMLButtonElement;
    xBtn.click();
    expect(onOpenUrl).toHaveBeenCalledWith('https://x.com/OpenCluely');

    unmount(instance);
    target.remove();
  });

  it('closes first DropdownMenu when clicking sibling menu and prevents Escape from closing Settings', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onClose = vi.fn();
    const pillInstance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onSelectSkill: vi.fn(),
        onSelectLanguage: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onHideAll: vi.fn(),
        onPopoverStateChange: vi.fn(),
      },
    });
    flushSync();

    const skillBtn = Array.from(target.querySelectorAll('button')).find((b) => b.textContent?.includes('算法')) as HTMLButtonElement;
    const langBtn = Array.from(target.querySelectorAll('button')).find((b) => b.textContent?.includes('C++')) as HTMLButtonElement;
    skillBtn.click();
    flushSync();
    expect(target.querySelectorAll('[role="listbox"]')).toHaveLength(1);

    // Clicking sibling Language button must dismiss Skill dropdown first (pointerdown reaches document).
    langBtn.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    langBtn.click();
    flushSync();
    expect(target.querySelectorAll('[role="listbox"]')).toHaveLength(1);

    unmount(pillInstance);
    target.innerHTML = '';

    const settingsInstance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose,
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const voiceTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('语音与识别')
    ) as HTMLButtonElement;
    voiceTab.click();
    flushSync();

    const engineBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('本地离线语音')
    ) as HTMLButtonElement;
    engineBtn.click();
    flushSync();
    expect(target.querySelector('[role="listbox"]')).not.toBeNull();

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(target.querySelector('[role="listbox"]')).toBeNull();
    expect(onClose).not.toHaveBeenCalled();

    unmount(settingsInstance);
    target.remove();
  });

  it('marks blocked mic/snap/snip controls aria-disabled and renders Set in Settings alert banner', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onToggleMic = vi.fn();
    const onOpenSettings = vi.fn();
    const onDismissFeedback = vi.fn();
    const instance = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        voiceBlockedReason: 'Voice model (small.q5_0) not downloaded. Open Settings -> Audio & Whisper.',
        aiBlockedReason: 'AI API key not set (Gemini). Open Settings -> AI Models.',
        dropFeedback: 'Voice model (small.q5_0) not downloaded. Open Settings -> Audio & Whisper.',
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic,
        onCycleAudioMode: vi.fn(),
        onSelectSkill: vi.fn(),
        onSelectLanguage: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings,
        onHideAll: vi.fn(),
        onPopoverStateChange: vi.fn(),
        onDismissFeedback,
      },
    });
    flushSync();

    const snapBtn = target.querySelector('button[title*="AI API key not set"]') as HTMLButtonElement;
    const micBtn = target.querySelector('button[title*="Voice model (small.q5_0) not downloaded"]') as HTMLButtonElement;
    expect(snapBtn.getAttribute('aria-disabled')).toBe('true');
    expect(micBtn.getAttribute('aria-disabled')).toBe('true');

    micBtn.click();
    expect(onToggleMic).toHaveBeenCalledTimes(1);

    const alert = target.querySelector('[role="alert"]') as HTMLElement;
    expect(alert.textContent).toContain('Voice model (small.q5_0) not downloaded');

    const settingsBtn = Array.from(alert.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('去设置中配置')
    ) as HTMLButtonElement;
    settingsBtn.click();
    expect(onDismissFeedback).toHaveBeenCalledTimes(1);
    expect(onOpenSettings).toHaveBeenCalledTimes(1);

    unmount(instance);
    target.remove();
  });

  it('shows live auto-type countdown in AnswerDeck and customizable delay slider in SettingsDrawer', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onResumeAutoType = vi.fn();
    const onStopAutoType = vi.fn();
    const deck = mount(AnswerDeck, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        entries: [],
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'countdown', typedChars: 0, totalChars: 42, remainingSecs: 5 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onResumeAutoType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('5秒后开始');
    const skipBtn = target.querySelector('button[title="立即开始自动输入"]') as HTMLButtonElement;
    skipBtn.click();
    expect(onResumeAutoType).toHaveBeenCalledTimes(1);

    const stopBtn = target.querySelector('button[title="停止自动输入 (Esc)"]') as HTMLButtonElement;
    stopBtn.click();
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(deck);
    target.innerHTML = '';

    const onSave = vi.fn();
    const settingsUi = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave,
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const skillsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('模式与资料')
    ) as HTMLButtonElement;
    skillsTab.click();
    flushSync();

    expect(target.textContent).toContain('自动输入倒计时（5秒）');

    unmount(settingsUi);
    target.remove();
  });

  it('shows Experimental badges in Skills & Profile and toggles Tap-to-Type snippet checkbox', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const settingsUi = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const skillsTab = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('模式与资料')
    ) as HTMLButtonElement;
    skillsTab.click();
    flushSync();

    expect(target.textContent).toContain('自动监测屏幕变化');
    expect(target.textContent).toContain('按键逐字输入模式');
    const expBadges = Array.from(target.querySelectorAll('span')).filter(
      (el) => el.textContent?.trim() === '实验功能'
    );
    expect(expBadges.length).toBeGreaterThanOrEqual(2);

    unmount(settingsUi);
    target.innerHTML = '';

    const snippetCode = 'def solve():\n    return 42';
    const entries = [
      {
        id: '1',
        prompt: 'solve',
        source: 'screen' as const,
        skillId: 'dsa' as const,
        content: `\`\`\`python\n${snippetCode}\n\`\`\``,
        streaming: false,
        createdAt: Date.now(),
      },
    ];

    const hiddenDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: false },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'idle', typedChars: 0, totalChars: 0 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType: vi.fn(),
        onStopAutoType: vi.fn(),
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();
    expect(target.querySelector('label[title*="按键逐字输入"]')).toBeNull();
    unmount(hiddenDeck);
    target.innerHTML = '';

    const onStartTapType = vi.fn();
    const onStopAutoType = vi.fn();
    const enabledDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: true },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'idle', typedChars: 0, totalChars: 0 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    const openSidebarBtn1 = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('代码 (1)')
    ) as HTMLButtonElement;
    openSidebarBtn1.click();
    flushSync();

    const tapCheckbox = target.querySelector(
      'label[title*="按键逐字输入"] input[type="checkbox"]'
    ) as HTMLInputElement;
    expect(tapCheckbox).not.toBeNull();
    expect(tapCheckbox.checked).toBe(false);
    tapCheckbox.click();
    flushSync();
    expect(onStartTapType).toHaveBeenCalledWith(snippetCode);

    unmount(enabledDeck);
    target.innerHTML = '';

    const activeTapDeck = mount(AnswerDeck, {
      target,
      props: {
        settings: { ...structuredClone(defaultSettings), typerTapEnabled: true },
        entries,
        activeIndex: 0,
        liveTranscript: null,
        typerStatus: { state: 'tap', typedChars: 3, totalChars: 20 },
        onChangeIndex: vi.fn(),
        onSubmitFollowUp: vi.fn(),
        onSolveTranscript: vi.fn(),
        onCopyText: vi.fn(),
        onAutoTypeText: vi.fn(),
        onStartTapType,
        onStopAutoType,
        onClearHistory: vi.fn(),
        onClose: vi.fn(),
        onInputFocusChange: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('逐字 3/20');
    const openSidebarBtn2 = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('代码 (1)')
    ) as HTMLButtonElement;
    openSidebarBtn2.click();
    flushSync();
    const activeCheckbox = target.querySelector(
      'label[title*="按键逐字输入"] input[type="checkbox"]'
    ) as HTMLInputElement;
    expect(activeCheckbox.checked).toBe(true);
    activeCheckbox.click();
    flushSync();
    expect(onStopAutoType).toHaveBeenCalledTimes(1);

    unmount(activeTapDeck);
    target.remove();
  });

  it('surfaces update indicator in CommandPill, Settings header, and About section', () => {
    const target = document.createElement('div');
    document.body.appendChild(target);

    const onOpenUpdateSettings = vi.fn();
    const pill = mount(CommandPill, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        listening: false,
        answerOpen: false,
        updateState: {
          currentVersion: '2.0.3',
          status: 'available',
          availableVersion: '2.0.4',
          releaseNotes: 'Auto-updater improvements',
          downloadedBytes: 0,
          totalBytes: null,
          percent: 0,
          canCancel: false,
        },
        onSnap: vi.fn(),
        onSnip: vi.fn(),
        onToggleMic: vi.fn(),
        onCycleAudioMode: vi.fn(),
        onSelectSkill: vi.fn(),
        onSelectLanguage: vi.fn(),
        onToggleAnswer: vi.fn(),
        onToggleClickThrough: vi.fn(),
        onOpenSettings: vi.fn(),
        onOpenUpdateSettings,
        onHideAll: vi.fn(),
        onPopoverStateChange: vi.fn(),
      },
    });
    flushSync();

    const pillUpdateBtn = target.querySelector(
      'button[title*="发现新版本 v2.0.4"]'
    ) as HTMLButtonElement | null;
    expect(pillUpdateBtn).not.toBeNull();
    pillUpdateBtn!.click();
    expect(onOpenUpdateSettings).toHaveBeenCalledTimes(1);

    unmount(pill);
    target.innerHTML = '';

    const onCheckForUpdate = vi.fn();
    const onInstallUpdate = vi.fn();
    const onCancelUpdate = vi.fn();
    const settingsInstance = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        updateState: {
          currentVersion: '2.0.3',
          status: 'available',
          availableVersion: '2.0.4',
          releaseNotes: 'Auto-updater improvements',
          downloadedBytes: 0,
          totalBytes: null,
          percent: 0,
          canCancel: false,
        },
        requestedTab: { tab: 'about', tick: 1 },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onCheckForUpdate,
        onInstallUpdate,
        onCancelUpdate,
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const headerInstall = target.querySelector(
      'button[title*="发现新版本"]'
    ) as HTMLButtonElement | null;
    expect(headerInstall).not.toBeNull();
    expect(headerInstall!.textContent).toContain('安装 v2.0.4');
    headerInstall!.click();
    expect(onInstallUpdate).toHaveBeenCalledTimes(1);

    expect(target.textContent).toContain('软件更新');
    expect(target.textContent).toContain('Auto-updater improvements');
    const checkBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('检查更新')
    ) as HTMLButtonElement | undefined;
    expect(checkBtn).toBeDefined();
    checkBtn!.click();
    expect(onCheckForUpdate).toHaveBeenCalledTimes(1);

    unmount(settingsInstance);
    target.innerHTML = '';

    const downloadingSettings = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        updateState: {
          currentVersion: '2.0.3',
          status: 'downloading',
          availableVersion: '2.0.4',
          downloadedBytes: 5 * 1024 * 1024,
          totalBytes: 10 * 1024 * 1024,
          percent: 50,
          canCancel: true,
        },
        requestedTab: { tab: 'about', tick: 2 },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onCheckForUpdate,
        onInstallUpdate,
        onCancelUpdate,
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    expect(target.textContent).toContain('正在更新 50%');
    const cancelBtn = Array.from(target.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('取消下载')
    ) as HTMLButtonElement | undefined;
    expect(cancelBtn).toBeDefined();
    cancelBtn!.click();
    expect(onCancelUpdate).toHaveBeenCalledTimes(1);

    unmount(downloadingSettings);
    target.innerHTML = '';

    const idleSettings = mount(SettingsDrawer, {
      target,
      props: {
        settings: structuredClone(defaultSettings),
        stealth: {
          captureExcluded: true,
          nonActivating: true,
          layeredStripped: true,
          summary: 'ok',
        },
        apiKeysConfigured: {},
        whisperModels: [],
        downloadProgress: null,
        profile: { resumeSummary: '', targetRole: '', jobDescription: '' },
        updateState: {
          currentVersion: '2.0.3',
          status: 'idle',
          downloadedBytes: 0,
          totalBytes: null,
          percent: 0,
          canCancel: false,
        },
        onSave: vi.fn(),
        onSaveKey: vi.fn(),
        onDownloadWhisper: vi.fn(),
        onSaveProfile: vi.fn(),
        onCheckForUpdate,
        onInstallUpdate,
        onCancelUpdate,
        onClose: vi.fn(),
        onQuit: vi.fn(),
      },
    });
    flushSync();

    const headerCheckBtn = target.querySelector(
      'button[title="检查 OpenCluely 最新版本"]'
    ) as HTMLButtonElement | null;
    expect(headerCheckBtn).not.toBeNull();
    expect(headerCheckBtn!.textContent).toContain('检查更新');
    headerCheckBtn!.click();
    expect(onCheckForUpdate).toHaveBeenCalledTimes(2);

    unmount(idleSettings);
    target.remove();
  });
});
