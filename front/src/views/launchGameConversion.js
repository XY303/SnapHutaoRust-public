export const PHASE_ORDER = ['metadata', 'resources', 'channel', 'install'];

export const PHASE_LABELS = {
  metadata: '检查区服清单',
  resources: '准备差异资源',
  channel: '准备渠道 SDK 与配置',
  install: '备份并安装游戏文件',
};

export const OPERATION_LABELS = {
  fetchChannelMetadata: '获取渠道元数据',
  fetchSourceManifest: '获取源区服清单',
  fetchTargetManifest: '获取目标区服清单',
  prepareFile: '准备游戏文件',
  downloadSdk: '下载渠道 SDK',
  extractSdk: '解压渠道 SDK',
  prepareConfig: '准备渠道配置',
  moveDataDirectory: '迁移数据目录',
  removeFile: '移除旧文件',
  installFile: '安装目标文件',
  writeConfig: '写入游戏配置',
  verifyInstallation: '校验安装结果',
};

export const STATUS_LABELS = {
  pending: '等待中',
  running: '进行中',
  waiting: '等待网络',
  completed: '已完成',
};

/**
 * Create initial reactive-friendly state for a channel conversion run.
 */
export function createConversionState() {
  return {
    activePhase: null,
    phaseSummary: {},
    phases: {
      metadata: { items: [] },
      resources: { items: [] },
      channel: { items: [] },
      install: { items: [] },
    },
    outcome: 'idle',
    errorMessage: '',
  };
}

/**
 * Apply an incremental ConversionProgress event onto the conversion state.
 */
export function applyConversionProgress(state, event) {
  if (!event || !event.phase) return state;

  const { phase, completed = 0, total = 0, items = [] } = event;
  state.activePhase = phase;
  state.phaseSummary[phase] = { completed, total };

  if (!state.phases[phase]) {
    state.phases[phase] = { items: [] };
  }

  const targetItems = state.phases[phase].items;
  for (const item of items) {
    if (!item || !item.id) continue;
    const existingIndex = targetItems.findIndex((entry) => entry.id === item.id);
    const cloned = {
      ...item,
      progress: item.progress ? { ...item.progress } : null,
    };
    if (existingIndex >= 0) {
      targetItems[existingIndex] = cloned;
    } else {
      targetItems.push(cloned);
    }
  }

  return state;
}

/**
 * Return completed/total counts for a phase, falling back to item statuses
 * when the backend reports 0/0 (metadata and channel phases).
 */
export function getPhaseCounts(state, phase) {
  const items = state.phases?.[phase]?.items ?? [];
  const summary = state.phaseSummary?.[phase];
  if (summary && summary.total > 0) {
    return { completed: summary.completed, total: summary.total };
  }
  if (items.length > 0) {
    const completed = items.filter((item) => item.status === 'completed').length;
    return { completed, total: items.length };
  }
  return { completed: 0, total: 0 };
}

/**
 * Return ordered phase sections that have been reached or contain items.
 */
export function getVisiblePhases(state) {
  const seen = new Set();
  const ordered = [];

  for (const phase of PHASE_ORDER) {
    seen.add(phase);
    if (
      state.activePhase === phase ||
      state.phaseSummary?.[phase] ||
      (state.phases?.[phase]?.items?.length ?? 0) > 0
    ) {
      ordered.push(phase);
    }
  }

  for (const phase of Object.keys(state.phases || {})) {
    if (!seen.has(phase) && (state.phases[phase]?.items?.length ?? 0) > 0) {
      ordered.push(phase);
    }
  }

  return ordered;
}

export function formatBytes(bytes) {
  const value = Number(bytes) || 0;
  if (value < 1024) return `${value} B`;
  if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} KB`;
  if (value < 1024 * 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(1)} MB`;
  return `${(value / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatProgressDetail(item) {
  if (!item) return '';
  if (item.status === 'pending') return '等待中';
  if (item.status === 'completed' && !item.progress) return '已完成';

  if (item.progress && item.progress.total > 0) {
    const { completed, total, unit } = item.progress;
    if (unit === 'bytes') {
      return `${formatBytes(completed)} / ${formatBytes(total)}`;
    }
    if (unit === 'entries') {
      return `${completed} / ${total} 项`;
    }
    return `${completed} / ${total}`;
  }

  return item.status === 'completed' ? '已完成' : '处理中...';
}

/**
 * Return a 0-100 percentage when determinate, or null when indeterminate.
 */
export function getItemPercent(item) {
  if (!item) return 0;
  if (item.status === 'completed') return 100;
  if (item.status === 'pending') return 0;
  if (item.progress && item.progress.total > 0) {
    return Math.max(
      0,
      Math.min(100, Math.round((item.progress.completed / item.progress.total) * 100)),
    );
  }
  return null;
}

export function getOperationLabel(operation) {
  return OPERATION_LABELS[operation] || operation;
}

export function getPhaseLabel(phase) {
  return PHASE_LABELS[phase] || phase;
}

export function getStatusLabel(status) {
  return STATUS_LABELS[status] || status;
}
