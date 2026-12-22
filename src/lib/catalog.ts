import type { CodingLanguageMeta, LlmProviderId, SkillMeta } from './types';

export const CODING_LANGUAGES: readonly CodingLanguageMeta[] = [
  { id: 'cpp', label: 'C++', shortLabel: 'C++', shikiLang: 'cpp' },
  { id: 'python', label: 'Python', shortLabel: 'Py', shikiLang: 'python' },
  { id: 'java', label: 'Java', shortLabel: 'Java', shikiLang: 'java' },
  { id: 'javascript', label: 'JavaScript', shortLabel: 'JS', shikiLang: 'javascript' },
  { id: 'typescript', label: 'TypeScript', shortLabel: 'TS', shikiLang: 'typescript' },
  { id: 'c', label: 'C', shortLabel: 'C', shikiLang: 'c' },
  { id: 'go', label: 'Go', shortLabel: 'Go', shikiLang: 'go' },
  { id: 'rust', label: 'Rust', shortLabel: 'Rust', shikiLang: 'rust' },
  { id: 'csharp', label: 'C#', shortLabel: 'C#', shikiLang: 'csharp' },
  { id: 'kotlin', label: 'Kotlin', shortLabel: 'Kt', shikiLang: 'kotlin' },
  { id: 'swift', label: 'Swift', shortLabel: 'Swift', shikiLang: 'swift' },
  { id: 'php', label: 'PHP', shortLabel: 'PHP', shikiLang: 'php' },
  { id: 'ruby', label: 'Ruby', shortLabel: 'Rb', shikiLang: 'ruby' },
  { id: 'bash', label: 'Bash', shortLabel: 'Sh', shikiLang: 'bash' },
];

export const BUILTIN_SKILLS: readonly SkillMeta[] = [
  {
    id: 'dsa',
    name: '算法与编程',
    shortLabel: '算法',
    description: '最优算法思路、整洁代码与时间/空间复杂度分析。',
    requiresCodeLanguage: true,
  },
  {
    id: 'system_design',
    name: '系统设计',
    shortLabel: '架构',
    description: '高可扩展架构、性能瓶颈、存储选型与权衡取舍。',
  },
  {
    id: 'sql',
    name: 'SQL 与数据',
    shortLabel: 'SQL',
    description: '生产级 SQL 查询、窗口函数与索引优化建议。',
  },
  {
    id: 'mcq',
    name: '选择题 / 测验',
    shortLabel: '单选',
    description: '第一时间给出准确选项，并附简明验证理由。',
    requiresCodeLanguage: false,
  },
  {
    id: 'behavioral',
    name: '行为面试 (STAR)',
    shortLabel: 'STAR',
    description: '结合个人背景，按 STAR 法则精炼作答。',
    requiresCodeLanguage: false,
  },
  {
    id: 'webdev',
    name: 'Web 开发与调试',
    shortLabel: 'Web',
    description: '前后端报错排查、接口、React/Svelte、CSS 与数据库修复。',
    requiresCodeLanguage: true,
  },
  {
    id: 'general',
    name: '通用与汇报会议',
    shortLabel: '汇报',
    description: '直击要点的问答、实时语音辅助与会议汇报支持。',
  },
  {
    id: 'custom',
    name: '自定义提示词',
    shortLabel: '自定义',
    description: '使用你自行编写的系统提示词配置。',
  },
];

export interface ProviderPresetMeta {
  id: LlmProviderId;
  name: string;
  defaultModel: string;
  requiresKey: boolean;
  defaultBaseUrl?: string;
  hint: string;
}

export const PROVIDER_PRESETS: readonly ProviderPresetMeta[] = [
  {
    id: 'gemini',
    name: 'Google Gemini',
    defaultModel: 'gemini-2.5-flash',
    requiresKey: true,
    hint: '通过 Google AI Studio 密钥接入，多模态响应快。',
  },
  {
    id: 'groq',
    name: 'Groq',
    defaultModel: 'openai/gpt-oss-120b',
    requiresKey: true,
    hint: '超低延迟推理与高速云端 Whisper 语音识别。',
  },
  {
    id: 'openrouter',
    name: 'OpenRouter',
    defaultModel: 'openrouter/auto',
    requiresKey: true,
    hint: '一个密钥聚合调用多家免费与前沿大模型。',
  },
  {
    id: 'openai',
    name: 'OpenAI',
    defaultModel: 'gpt-4.1-mini',
    requiresKey: true,
    hint: '通过 OpenAI 密钥接入视觉与推理备用模型。',
  },
  {
    id: 'anthropic',
    name: 'Anthropic Claude',
    defaultModel: 'claude-sonnet-4-20250514',
    requiresKey: true,
    hint: '深度代码分析与复杂系统架构推理。',
  },
  {
    id: 'ollama',
    name: 'Ollama（本地离线）',
    defaultModel: 'qwen2.5-coder:7b',
    requiresKey: false,
    defaultBaseUrl: 'http://127.0.0.1:11434',
    hint: '100% 本地离线推理，无需任何 API 密钥。',
  },
  {
    id: 'custom',
    name: 'DeepSeek / 自定义兼容接口',
    defaultModel: 'deepseek-chat',
    requiresKey: false,
    defaultBaseUrl: 'https://api.deepseek.com/v1',
    hint: '支持 DeepSeek（api.deepseek.com/v1）、LM Studio 或 vLLM 等 OpenAI 兼容接口。',
  },
];

export interface ShortcutMeta {
  keys: string;
  action: string;
}

export const GLOBAL_SHORTCUTS: readonly ShortcutMeta[] = [
  { keys: 'Alt+R', action: '开始 / 停止语音监听' },
  { keys: 'Alt+Space', action: '抢跑秒答（不等停顿，立即解答当前语音）' },
  { keys: 'Alt+T', action: '贴齐摄像头窄栏 / 恢复标准宽栏' },
  { keys: 'Alt+1 / 2 / 3 / 4', action: '一键追问：更简短 / 深挖原理 / 用例·项目 / 极简代码' },
  { keys: 'Alt+↑ / ↓', action: '零鼠标遥控上下滚动回答区' },
  { keys: 'Ctrl+Shift+S', action: '全屏截屏并解答' },
  { keys: 'Ctrl+Shift+A', action: '框选区域并解答' },
  { keys: 'Ctrl+Shift+V', action: '显示 / 隐藏 OpenCluely' },
  { keys: 'Alt+A', action: '切换鼠标穿透模式' },
  { keys: 'Ctrl+Shift+C', action: '打开回答与对话面板' },
  { keys: 'Ctrl+,', action: '打开 / 关闭偏好设置' },
  { keys: 'Ctrl+Alt+Q', action: '紧急隐藏并清空会话' },
  { keys: 'Esc', action: '停止自动输入或取消框选' },
];

export function findSkill(skillId: string): SkillMeta {
  return BUILTIN_SKILLS.find((s) => s.id === skillId) ?? BUILTIN_SKILLS[0];
}

export function findLanguage(languageId: string): CodingLanguageMeta {
  return CODING_LANGUAGES.find((l) => l.id === languageId) ?? CODING_LANGUAGES[0];
}
