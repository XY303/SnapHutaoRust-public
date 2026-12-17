import { formatBytes } from './launchGameConversion.js';

export { formatBytes };

export const PACKAGE_KIND_OPTIONS = [
  { value: 'install', label: '下载安装' },
  { value: 'update', label: '更新游戏' },
  { value: 'predownload', label: '预下载' },
];

export const PACKAGE_CHANNEL_OPTIONS = [
  { value: 'official', label: '国服官服 · 天空岛 (Official)' },
  { value: 'bilibili', label: '国服 B 服 · 世界树 (Bilibili)' },
  { value: 'oversea', label: '国际服 · Global (Oversea)' },
];

export const PACKAGE_LANGUAGE_OPTIONS = [
  { value: 'zh-cn', label: '中文' },
  { value: 'en-us', label: '英语' },
  { value: 'ja-jp', label: '日语' },
  { value: 'ko-kr', label: '韩语' },
];

export const PACKAGE_PHASE_ORDER = ['metadata', 'download', 'install', 'finish'];

const VALID_KINDS = new Set(['install', 'update', 'predownload']);
const VALID_CHANNELS = new Set(['official', 'bilibili', 'oversea']);
const CANONICAL_LANGUAGES = PACKAGE_LANGUAGE_OPTIONS.map((opt) => opt.value);
const VALID_LANGUAGES = new Set(CANONICAL_LANGUAGES);

const KIND_LABELS = {
  install: '下载与安装游戏',
  update: '更新游戏',
  predownload: '游戏资源预下载',
};

const KIND_SHORT_LABELS = {
  install: '下载安装',
  update: '更新游戏',
  predownload: '预下载',
};

const CHANNEL_LABELS = {
  official: '国服官服 (天空岛)',
  bilibili: '国服 B 服 (世界树)',
  oversea: '国际服 (Global)',
};

const LANGUAGE_LABELS = Object.fromEntries(
  PACKAGE_LANGUAGE_OPTIONS.map((opt) => [opt.value, opt.label]),
);

export function getPackageKindLabel(kind) {
  return KIND_LABELS[kind] || KIND_LABELS.install;
}

export function getPackageKindShortLabel(kind) {
  return KIND_SHORT_LABELS[kind] || KIND_SHORT_LABELS.install;
}

export function getPackageChannelLabel(channel) {
  return CHANNEL_LABELS[channel] || CHANNEL_LABELS.official;
}

export function getPackagePhaseLabel(phase, kind = 'install') {
  if (phase === 'metadata') return '获取资源清单';
  if (phase === 'download') return '下载资源包';
  if (phase === 'install') return kind === 'predownload' ? '整理预下载文件' : '解压与安装';
  if (phase === 'finish') return '收尾校验';
  return '准备中';
}

export function getLanguageLabel(code) {
  return LANGUAGE_LABELS[code] || code;
}

export function normalizeChannel(channel) {
  return VALID_CHANNELS.has(channel) ? channel : 'official';
}

/**
 * Strip the executable filename from a game executable path to obtain its directory.
 */
export function getDirectoryFromExePath(exePath) {
  const trimmed = typeof exePath === 'string' ? exePath.trim() : '';
  if (!trimmed) return '';
  const lastSep = Math.max(trimmed.lastIndexOf('\\'), trimmed.lastIndexOf('/'));
  if (lastSep < 0) return '';
  const dir = trimmed.slice(0, lastSep);
  if (/^[A-Za-z]:$/.test(dir)) {
    return trimmed.slice(0, lastSep + 1);
  }
  if (dir === '' && lastSep === 0) {
    return '/';
  }
  return dir;
}

/**
 * Canonicalize and toggle a voice language selection while guaranteeing at least one remains selected.
 */
export function togglePackageLanguage(currentLanguages, code) {
  const currentSet = new Set(
    (Array.isArray(currentLanguages) ? currentLanguages : []).filter((lang) =>
      VALID_LANGUAGES.has(lang),
    ),
  );
  if (currentSet.size === 0) {
    currentSet.add('zh-cn');
  }
  if (!VALID_LANGUAGES.has(code)) {
    return {
      languages: CANONICAL_LANGUAGES.filter((lang) => currentSet.has(lang)),
      blocked: false,
    };
  }
  if (currentSet.has(code) && currentSet.size <= 1) {
    return {
      languages: CANONICAL_LANGUAGES.filter((lang) => currentSet.has(lang)),
      blocked: true,
    };
  }
  if (currentSet.has(code)) {
    currentSet.delete(code);
  } else {
    currentSet.add(code);
  }
  return {
    languages: CANONICAL_LANGUAGES.filter((lang) => currentSet.has(lang)),
    blocked: false,
  };
}

/**
 * Build a package plan/run request payload matching the backend contract.
 */
export function buildPackageRequest({
  kind,
  installDirectory,
  installChannel,
  installation,
  languages,
}) {
  const normalizedKind = VALID_KINDS.has(kind) ? kind : 'install';
  const directory =
    normalizedKind === 'install'
      ? String(installDirectory || '').trim()
      : getDirectoryFromExePath(installation?.path);
  const channel =
    normalizedKind === 'install'
      ? normalizeChannel(installChannel)
      : normalizeChannel(installation?.channel);
  const langSet = new Set(
    (Array.isArray(languages) ? languages : []).filter((lang) => VALID_LANGUAGES.has(lang)),
  );
  const normalizedLanguages = CANONICAL_LANGUAGES.filter((lang) => langSet.has(lang));

  return {
    kind: normalizedKind,
    directory,
    channel,
    languages: normalizedLanguages,
  };
}

/**
 * Validate a package request and return a Chinese error message or null when valid.
 */
export function validatePackageRequest(request) {
  if (!request || !VALID_KINDS.has(request.kind)) {
    return '不支持的操作类型';
  }
  if (!request.directory || !String(request.directory).trim()) {
    return request.kind === 'install'
      ? '请先选择空目录作为游戏安装目录'
      : '未检测到已安装的游戏路径，请先设置游戏路径';
  }
  if (!VALID_CHANNELS.has(request.channel)) {
    return '请选择有效的游戏区服渠道';
  }
  if (!Array.isArray(request.languages) || request.languages.length === 0) {
    return '请至少选择一种语音包';
  }
  return null;
}

export function isDiskSpaceInsufficient(plan) {
  return Boolean(
    plan &&
      !plan.finished &&
      Number(plan.requiredBytes) > 0 &&
      Number(plan.availableBytes) < Number(plan.requiredBytes),
  );
}

/**
 * Create initial reactive-friendly progress state for a package run.
 */
export function createPackageProgressState() {
  return {
    phase: null,
    completed: 0,
    total: 0,
    file: '',
    percent: null,
    speedBytesPerSec: 0,
    _sampleBytes: 0,
    _sampleAt: 0,
    _samplePhase: null,
  };
}

/**
 * Apply an incoming PackageProgress event (`{ phase, completed, total, file }`) onto state.
 */
export function applyPackageProgress(state, event, nowMs = Date.now()) {
  if (!event) return state;

  const phase = event.phase || state.phase;
  const completed = Math.max(0, Number(event.completed) || 0);
  const total = Math.max(0, Number(event.total) || 0);
  const file = typeof event.file === 'string' ? event.file : '';

  state.phase = phase;
  state.completed = completed;
  state.total = total;
  state.file = file;

  if (total > 0) {
    state.percent = Math.max(0, Math.min(100, Math.round((completed / total) * 100)));
  } else if (phase === 'finish') {
    state.percent = 100;
  } else {
    state.percent = null;
  }

  if (phase !== state._samplePhase || completed < state._sampleBytes) {
    state._samplePhase = phase;
    state._sampleBytes = completed;
    state._sampleAt = nowMs;
    state.speedBytesPerSec = 0;
  } else if (nowMs - state._sampleAt >= 400) {
    const elapsedMs = nowMs - state._sampleAt;
    const instSpeed = ((completed - state._sampleBytes) * 1000) / elapsedMs;
    state.speedBytesPerSec =
      state.speedBytesPerSec > 0
        ? Math.round(state.speedBytesPerSec * 0.6 + instSpeed * 0.4)
        : Math.round(instSpeed);
    state._sampleBytes = completed;
    state._sampleAt = nowMs;
  }

  return state;
}

/**
 * Return step status ('pending' | 'active' | 'completed') for a phase in the 4-step pipeline.
 */
export function getPackagePhaseStatus(state, phase, runStatus) {
  if (runStatus === 'success') return 'completed';
  if (!state?.phase) return 'pending';
  const activeIdx = PACKAGE_PHASE_ORDER.indexOf(state.phase);
  const phaseIdx = PACKAGE_PHASE_ORDER.indexOf(phase);
  if (activeIdx < 0 || phaseIdx < 0) return 'pending';
  if (phaseIdx < activeIdx) return 'completed';
  if (phaseIdx === activeIdx) return 'active';
  return 'pending';
}
