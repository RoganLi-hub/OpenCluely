import type { AppSettings, LlmProviderId, WhisperModelSpec } from './types';

export interface FeatureReadiness {
  ready: boolean;
  shortReason: string;
  message: string;
  needsSettings: boolean;
}

const PROVIDER_LABELS: Record<LlmProviderId, string> = {
  gemini: 'Gemini',
  groq: 'Groq',
  openrouter: 'OpenRouter',
  openai: 'OpenAI',
  anthropic: 'Anthropic',
  ollama: 'Ollama',
  custom: '自定义接口',
};

const READY_STATUS: FeatureReadiness = {
  ready: true,
  shortReason: '',
  message: '',
  needsSettings: false,
};

/** Checks whether the active speech-to-text engine has its local model or API key ready. */
export function checkVoiceReadiness(
  settings: AppSettings,
  apiKeysConfigured: Record<string, boolean>,
  whisperModels: WhisperModelSpec[]
): FeatureReadiness {
  switch (settings.sttEngine) {
    case 'local_whisper': {
      if (whisperModels.length > 0) {
        const spec = whisperModels.find((m) => m.id === settings.whisperModel);
        if (!spec?.installed) {
          return {
            ready: false,
            shortReason: '语音模型尚未下载',
            message: `离线语音模型（${settings.whisperModel}）尚未下载，请前往「偏好设置 → 语音与识别」下载。`,
            needsSettings: true,
          };
        }
      }
      return READY_STATUS;
    }
    case 'groq_whisper':
      if (!apiKeysConfigured.groq) {
        return {
          ready: false,
          shortReason: '未配置 Groq API 密钥',
          message: '语音识别所需的 Groq 密钥未配置，请在「偏好设置 → AI 模型」添加或改用本地离线语音。',
          needsSettings: true,
        };
      }
      return READY_STATUS;
    case 'deepgram':
      if (!apiKeysConfigured.deepgram) {
        return {
          ready: false,
          shortReason: '未配置 Deepgram 密钥',
          message: 'Deepgram 语音密钥未配置，请在「偏好设置 → 语音与识别」中添加。',
          needsSettings: true,
        };
      }
      return READY_STATUS;
    case 'azure_rest':
      if (!apiKeysConfigured.azure_speech) {
        return {
          ready: false,
          shortReason: '未配置 Azure 语音密钥',
          message: 'Azure 语音密钥未配置，请在「偏好设置 → 语音与识别」中添加。',
          needsSettings: true,
        };
      }
      if (!apiKeysConfigured.azure_region) {
        return {
          ready: false,
          shortReason: '未配置 Azure 区域',
          message: 'Azure 语音区域未配置（例如 eastus），请在「偏好设置 → 语音与识别」中添加。',
          needsSettings: true,
        };
      }
      return READY_STATUS;
    case 'custom_stt':
      if (!apiKeysConfigured.custom_stt) {
        return {
          ready: false,
          shortReason: '未配置云端语音密钥',
          message: '国内/自定义云端语音密钥未配置，请在「偏好设置 → 语音与识别」中添加。',
          needsSettings: true,
        };
      }
      return READY_STATUS;
  }
}

const AI_KEY_PROVIDERS: LlmProviderId[] = [
  'gemini',
  'groq',
  'openrouter',
  'openai',
  'anthropic',
];

/** Checks whether ANY AI provider key is configured or Ollama/custom endpoint is active. */
export function checkAiReadiness(
  settings: AppSettings,
  apiKeysConfigured: Record<string, boolean>
): FeatureReadiness {
  if (AI_KEY_PROVIDERS.some((p) => Boolean(apiKeysConfigured[p]))) {
    return READY_STATUS;
  }

  const enabled = settings.routes.filter((r) => r.enabled);
  const candidates = enabled.length > 0 ? enabled : settings.routes;
  if (candidates.length === 0) {
    return {
      ready: false,
      shortReason: '未启用任何 AI 服务商',
      message: '尚未启用任何 AI 服务商，请在「偏好设置 → AI 模型」中配置。',
      needsSettings: true,
    };
  }

  const hasLocalRoute = enabled.some((route) => {
    if (route.provider === 'ollama') return true;
    if (route.provider === 'custom') {
      const base = route.baseUrl?.trim() ?? '';
      return base.length > 0 && base !== 'https://api.example.com/v1';
    }
    return false;
  });

  if (hasLocalRoute) return READY_STATUS;

  const primary = PROVIDER_LABELS[candidates[0].provider] ?? candidates[0].provider;
  return {
    ready: false,
    shortReason: `未配置 ${primary} API 密钥`,
    message: `尚未配置 AI 密钥（${primary}）。请打开「偏好设置 → AI 模型」添加密钥、配置 DeepSeek 或启用本地 Ollama。`,
    needsSettings: true,
  };
}

/** Returns true when an error message refers to missing Settings credentials or models. */
export function errorNeedsSettingsAction(err: string): boolean {
  const lower = err.toLowerCase();
  return (
    lower.includes('settings') ||
    lower.includes('api key') ||
    lower.includes('not downloaded') ||
    lower.includes('not set') ||
    lower.includes('all ai routes failed') ||
    lower.includes('401') ||
    lower.includes('403') ||
    err.includes('设置') ||
    err.includes('密钥') ||
    err.includes('未下载') ||
    err.includes('未配置') ||
    err.includes('未启用')
  );
}
