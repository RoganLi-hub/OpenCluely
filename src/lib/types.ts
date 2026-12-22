export type HudWindowLabel = 'pill' | 'answer' | 'snipper' | 'settings' | 'onboarding';

export type AudioSourceMode = 'mic' | 'loopback' | 'dual';

export type LlmProviderId =
  | 'gemini'
  | 'groq'
  | 'openrouter'
  | 'openai'
  | 'anthropic'
  | 'ollama'
  | 'custom';

export type SttEngineMode =
  | 'local_whisper'
  | 'groq_whisper'
  | 'deepgram'
  | 'azure_rest'
  | 'custom_stt';

export type WhisperModelId = 'base.en.q5_1' | 'small.q5_0' | 'large-v3-turbo-q5_0';

export type AnswerStyle = 'compact' | 'flashcard';

export interface KbCard {
  id: string;
  category: string;
  title: string;
  keywords: string;
  quickCue: string;
  detail: string;
}

export interface KbSearchHit {
  id: string;
  category: string;
  title: string;
  quickCue: string;
  detail: string;
  score: number;
  keywordHits: number;
  source?: 'core' | 'bank' | 'practice';
}

export interface MockRubricItem {
  must: boolean;
  text: string;
}

export interface MockFollowUpHint {
  q: string;
  hint: string;
}

export interface MockBankQuestion {
  id: string;
  group: string;
  question: string;
  probe: string;
  keywords: string;
  rubric: MockRubricItem[];
  avoid: string[];
  steps: string[];
  answer: string;
  followUps: MockFollowUpHint[];
}

export interface MockBank {
  version?: number;
  name: string;
  jobDescription: string;
  questions: MockBankQuestion[];
}

export interface MockPracticeEntry {
  id: string;
  timestampMs: number;
  category: string;
  question: string;
  userAnswer: string;
  betterAnswer: string;
  takeaway: string;
  score?: number | null;
  mustHit: number;
  mustTotal: number;
}

export interface MockScore {
  total: number;
  items: string[];
  majorError: boolean;
  mustHit: number;
  mustTotal: number;
  recommendedNext: 'retry' | 'follow_up' | 'next_question' | string;
}

export interface MockSnapshot {
  bank: MockBank;
  practiceHistory: MockPracticeEntry[];
}

export interface MockGradeResult {
  rawMarkdown: string;
  score?: MockScore | null;
  betterAnswer: string;
  takeaway: string;
}

export interface KbSnapshot {
  cards: KbCard[];
  warning?: string | null;
}

export interface KbImportResult {
  added: number;
  snapshot: KbSnapshot;
}

export interface StealthConfig {
  excludeFromCapture: boolean;
  nonActivating: boolean;
  opaqueMode: boolean;
  clickThrough: boolean;
  lockCursor: boolean;
  opacity: number;
}

export interface StealthStatus {
  captureExcluded: boolean;
  nonActivating: boolean;
  layeredStripped: boolean;
  summary: string;
}

export interface HudVisibilitySnapshot {
  hudVisible: boolean;
  answerOpen: boolean;
  settingsOpen: boolean;
  snipperOpen: boolean;
  onboardingOpen: boolean;
  focusUnlocked: boolean;
}

export interface PlatformInfo {
  os: string;
  stealth: StealthStatus;
}

export interface CodingLanguageMeta {
  id: string;
  label: string;
  shortLabel: string;
  shikiLang: string;
}

export interface SkillMeta {
  id: string;
  name: string;
  shortLabel: string;
  description: string;
  requiresCodeLanguage?: boolean;
}

export interface ProviderRoute {
  provider: LlmProviderId;
  model: string;
  baseUrl?: string;
  enabled: boolean;
}

export interface AnswerEntry {
  id: string;
  prompt: string;
  source: 'screen' | 'snip' | 'voice' | 'chat';
  skillId: string;
  provider?: string;
  model?: string;
  latencyMs?: number;
  ocrElapsedMs?: number;
  kbHits?: KbSearchHit[];
  content: string;
  streaming: boolean;
  error?: string;
  createdAt: number;
}

export interface ChatSession {
  id: string;
  title: string;
  createdAt: number;
  updatedAt: number;
  entries: AnswerEntry[];
}

export interface ChatStorePayload {
  sessions: ChatSession[];
  activeSessionId: string;
}

export interface GitHubRepoStats {
  stars: number;
  downloads: number;
  forks: number;
  repoUrl: string;
}

export interface TranscriptLine {
  id: string;
  speaker: 'you' | 'interviewer';
  text: string;
  timestamp: number;
  isFinal: boolean;
}

export interface StreamDelta {
  sessionId?: string;
  requestId: string;
  kind: 'start' | 'chunk' | 'done' | 'error';
  provider?: string;
  model?: string;
  text?: string;
  error?: string;
  latencyMs?: number;
}

export interface WhisperModelSpec {
  id: WhisperModelId;
  filename: string;
  url: string;
  approxMb: number;
  installed: boolean;
}

export interface ModelDownloadProgress {
  modelId: WhisperModelId;
  downloadedBytes: number;
  totalBytes?: number;
  percent: number;
  done: boolean;
  status: 'downloading' | 'paused' | 'cancelled' | 'error' | 'done';
  error?: string | null;
}

export interface LogEntry {
  id: number;
  timestampMs: number;
  level: string;
  source: string;
  message: string;
}

export interface CandidateProfile {
  resumeSummary: string;
  targetRole: string;
  jobDescription: string;
}

export interface CaptureRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AnswerInitPayload {
  sessionId?: string;
  requestId: string;
  prompt: string;
  source: 'screen' | 'snip' | 'voice' | 'chat';
  skillId: string;
  ocrElapsedMs?: number;
  kbHits?: KbSearchHit[];
}

export interface TyperStatusPayload {
  state: 'idle' | 'countdown' | 'typing' | 'paused' | 'tap' | 'done' | 'cancelled';
  typedChars: number;
  totalChars: number;
  remainingSecs?: number | null;
}

export type AppUpdateStatus =
  | 'idle'
  | 'checking'
  | 'available'
  | 'up_to_date'
  | 'downloading'
  | 'installing'
  | 'error';

export interface AppUpdateState {
  currentVersion: string;
  status: AppUpdateStatus;
  availableVersion?: string | null;
  releaseNotes?: string | null;
  pubDate?: string | null;
  downloadedBytes: number;
  totalBytes?: number | null;
  percent: number;
  error?: string | null;
  canCancel: boolean;
}

export interface AppSettings {
  codingLanguage: string;
  activeSkill: string;
  audioSourceMode: AudioSourceMode;
  sttEngine: SttEngineMode;
  whisperModel: WhisperModelId;
  whisperLanguage: string;
  sttBaseUrl?: string;
  sttModel?: string;
  autoVoiceAnswer?: boolean;
  answerStyle?: AnswerStyle;
  kbEnabled?: boolean;
  vadSilenceMs: number;
  ocrPreferTextFastPath: boolean;
  liveWatchEnabled: boolean;
  liveWatchIntervalMs: number;
  stealth: StealthConfig;
  windowGapPx: number;
  routes: ProviderRoute[];
  typerWpm: number;
  typerTrimIndent: boolean;
  typerDelaySecs: number;
  typerTapEnabled: boolean;
  onboardingCompleted: boolean;
}
