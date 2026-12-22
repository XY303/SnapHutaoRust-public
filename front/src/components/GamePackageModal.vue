<script setup>
import { ref, computed, watch } from 'vue';
import { api } from '../api/index.js';
import { showToast } from '../stores/appStore.js';
import ModalDialog from './ModalDialog.vue';
import SegmentedControl from './SegmentedControl.vue';
import ProgressBar from './ProgressBar.vue';
import AppIcon from './AppIcon.vue';
import {
  PACKAGE_KIND_OPTIONS,
  PACKAGE_CHANNEL_OPTIONS,
  PACKAGE_LANGUAGE_OPTIONS,
  PACKAGE_PHASE_ORDER,
  formatBytes,
  getPackageKindLabel,
  getPackageKindShortLabel,
  getPackageChannelLabel,
  getPackagePhaseLabel,
  getLanguageLabel,
  normalizeChannel,
  getDirectoryFromExePath,
  togglePackageLanguage,
  buildPackageRequest,
  validatePackageRequest,
  isDiskSpaceInsufficient,
  createPackageProgressState,
  applyPackageProgress,
  getPackagePhaseStatus,
} from '../views/launchGamePackage.js';

const props = defineProps({
  modelValue: Boolean,
  installation: { type: Object, default: null },
  busy: { type: Boolean, default: false },
});

const emit = defineEmits(['update:modelValue', 'completed', 'activity-change']);

const kind = ref('install');
const installDirectory = ref('');
const installChannel = ref('official');
const languages = ref(['zh-cn']);
const languageHint = ref('');

const planning = ref(false);
const plan = ref(null);
const planError = ref('');
let planSeq = 0;

const runStatus = ref('idle'); // 'idle' | 'running' | 'success' | 'error' | 'cancelled'
const runError = ref('');
const runResult = ref(null);
const activeRequest = ref(null);
const cancelling = ref(false);
const cancelRequested = ref(false);
const progressState = ref(createPackageProgressState());

const existingDirectory = computed(() => getDirectoryFromExePath(props.installation?.path));
const existingChannel = computed(() => normalizeChannel(props.installation?.channel));

const activeKind = computed(() => activeRequest.value?.kind || kind.value);

const currentRequest = computed(() =>
  buildPackageRequest({
    kind: kind.value,
    installDirectory: installDirectory.value,
    installChannel: installChannel.value,
    installation: props.installation,
    languages: languages.value,
  }),
);

const validationError = computed(() => validatePackageRequest(currentRequest.value));
const diskInsufficient = computed(() => isDiskSpaceInsufficient(plan.value));

const modalTitle = computed(() => getPackageKindLabel(activeKind.value));

const kindIntro = computed(() => {
  if (kind.value === 'install') {
    return '选择空目录、区服渠道及所需语音包，从官方分发源完整下载并安装原神客户端。';
  }
  if (kind.value === 'update') {
    return '根据当前客户端路径与渠道检查可用版本更新，下载差异资源包并完成升级。';
  }
  return '提前下载下一版本游戏资源包到当前游戏目录，版本更新当天可更快完成安装。';
});

const displayDirectory = computed(() => {
  if (runStatus.value !== 'idle' && activeRequest.value) {
    return activeRequest.value.directory;
  }
  return currentRequest.value.directory;
});

const displayChannelLabel = computed(() => {
  const ch =
    runStatus.value !== 'idle' && activeRequest.value
      ? activeRequest.value.channel
      : currentRequest.value.channel;
  return getPackageChannelLabel(ch);
});

const displayLanguages = computed(() => {
  const list =
    runStatus.value !== 'idle' && activeRequest.value
      ? activeRequest.value.languages
      : languages.value;
  return list.map(getLanguageLabel).join('、');
});

const displayVersion = computed(() => runResult.value?.version || plan.value?.version || '');

const progressTone = computed(() => {
  if (runStatus.value === 'success') return 'success';
  if (runStatus.value === 'error') return 'danger';
  if (runStatus.value === 'cancelled') return 'warning';
  return 'accent';
});

const runBannerText = computed(() => {
  if (runStatus.value === 'running') {
    if (cancelling.value) return '正在请求取消任务，请稍候...';
    return `${getPackagePhaseLabel(progressState.value.phase, activeKind.value)}进行中...`;
  }
  if (runStatus.value === 'success') {
    const ver = runResult.value?.version ? `（v${runResult.value.version}）` : '';
    return `${getPackageKindLabel(activeKind.value)}已完成${ver}`;
  }
  if (runStatus.value === 'cancelled') {
    return '任务已取消，可点击「重试」继续执行或返回调整配置。';
  }
  return runError.value || '任务执行失败，请检查网络或磁盘空间后重试。';
});

const progressDetailText = computed(() => {
  const { completed, total } = progressState.value;
  if (total > 0) {
    return `${formatBytes(completed)} / ${formatBytes(total)}`;
  }
  if (completed > 0) {
    return formatBytes(completed);
  }
  if (runStatus.value === 'success') {
    return '已完成';
  }
  return '处理中...';
});

const startActionLabel = computed(() => {
  if (kind.value === 'install') return '开始下载并安装';
  if (kind.value === 'update') return '开始更新';
  return '开始预下载';
});

function emitActivity() {
  if (runStatus.value !== 'running') {
    emit('activity-change', {
      running: false,
      kind: activeKind.value,
      phase: null,
      percent: null,
      label: '',
    });
    return;
  }

  const shortKind = getPackageKindShortLabel(activeKind.value);
  let label = `${shortKind} · ${getPackagePhaseLabel(progressState.value.phase, activeKind.value)}`;
  if (cancelling.value) {
    label = '正在取消...';
  } else if (progressState.value.percent !== null) {
    label = `${shortKind}中 ${progressState.value.percent}%`;
  }

  emit('activity-change', {
    running: true,
    kind: activeKind.value,
    phase: progressState.value.phase,
    percent: progressState.value.percent,
    label,
  });
}

function invalidatePlan() {
  planSeq += 1;
  planning.value = false;
  plan.value = null;
  planError.value = '';
}

watch(
  () => [props.installation?.path, props.installation?.channel],
  () => {
    if (runStatus.value === 'idle' && kind.value !== 'install') {
      invalidatePlan();
      if (props.modelValue && existingDirectory.value) {
        checkPlan();
      }
    }
  },
);

function onKindChange(nextKind) {
  if (runStatus.value !== 'idle' || nextKind === kind.value) return;
  kind.value = nextKind;
  languageHint.value = '';
  invalidatePlan();
  if (
    ((nextKind === 'update' || nextKind === 'predownload') && existingDirectory.value) ||
    (nextKind === 'install' && installDirectory.value.trim())
  ) {
    checkPlan();
  }
}

function onInstallInputChanged() {
  invalidatePlan();
}

function onToggleLanguage(code) {
  const result = togglePackageLanguage(languages.value, code);
  languages.value = result.languages;
  if (result.blocked) {
    languageHint.value = '至少需要保留一种语音包';
    return;
  }
  languageHint.value = '';
  invalidatePlan();
}

async function pickInstallDir() {
  try {
    const dir = await api.launchGame.pickInstallDir();
    if (!dir) return;
    installDirectory.value = dir;
    invalidatePlan();
    await checkPlan();
  } catch (e) {
    showToast(e.message || '选择安装目录失败', 'danger');
  }
}

async function checkPlan() {
  const req = currentRequest.value;
  const err = validatePackageRequest(req);
  if (err) {
    planError.value = err;
    plan.value = null;
    return;
  }

  const seq = ++planSeq;
  planning.value = true;
  planError.value = '';
  plan.value = null;
  try {
    const res = await api.launchGame.planPackage(req);
    if (seq !== planSeq) return;
    plan.value = res;
  } catch (e) {
    if (seq !== planSeq) return;
    planError.value = e.message || '检查下载信息失败';
  } finally {
    if (seq === planSeq) {
      planning.value = false;
    }
  }
}

async function startRun(overrideRequest = null) {
  if (runStatus.value === 'running' || props.busy) return;
  const req = overrideRequest
    ? { ...overrideRequest, languages: [...overrideRequest.languages] }
    : { ...currentRequest.value, languages: [...currentRequest.value.languages] };
  const err = validatePackageRequest(req);
  if (err) {
    planError.value = err;
    return;
  }

  activeRequest.value = req;
  runStatus.value = 'running';
  runError.value = '';
  runResult.value = null;
  cancelling.value = false;
  cancelRequested.value = false;
  progressState.value = createPackageProgressState();
  emitActivity();

  try {
    const res = await api.launchGame.runPackage(req, (event) => {
      applyPackageProgress(progressState.value, event);
      emitActivity();
    });
    runResult.value = res || null;
    if (res && res.finished === false) {
      if (cancelRequested.value) {
        runStatus.value = 'cancelled';
        showToast('已取消任务', 'warning');
      } else {
        runStatus.value = 'error';
        runError.value = '任务未完成，请重试';
        showToast(runError.value, 'warning');
      }
    } else {
      runStatus.value = 'success';
      progressState.value.phase = 'finish';
      progressState.value.percent = 100;
      const doneText =
        req.kind === 'install'
          ? '游戏安装完成'
          : req.kind === 'update'
            ? '游戏更新完成'
            : '游戏资源预下载完成';
      showToast(doneText, 'success');
      emit('completed', req.kind);
    }
  } catch (e) {
    if (cancelRequested.value) {
      runStatus.value = 'cancelled';
      runError.value = e?.message || '';
      showToast('已取消任务', 'warning');
    } else {
      runStatus.value = 'error';
      runError.value = e?.message || '任务执行失败';
      showToast(runError.value, 'danger');
    }
  } finally {
    cancelling.value = false;
    emitActivity();
  }
}

async function cancelRun() {
  if (runStatus.value !== 'running' || cancelling.value) return;
  cancelling.value = true;
  cancelRequested.value = true;
  emitActivity();
  try {
    await api.launchGame.cancelPackage();
  } catch (e) {
    cancelling.value = false;
    cancelRequested.value = false;
    emitActivity();
    showToast(e.message || '取消任务失败', 'danger');
  }
}

function retryRun() {
  if (!activeRequest.value || runStatus.value === 'running' || props.busy) return;
  startRun(activeRequest.value);
}

function backToConfig() {
  if (runStatus.value === 'running') return;
  runStatus.value = 'idle';
  runError.value = '';
  runResult.value = null;
  cancelling.value = false;
  cancelRequested.value = false;
  progressState.value = createPackageProgressState();
  invalidatePlan();
  if (
    ((kind.value === 'update' || kind.value === 'predownload') && existingDirectory.value) ||
    (kind.value === 'install' && installDirectory.value.trim())
  ) {
    checkPlan();
  }
}

function open(requestedKind = null) {
  if (runStatus.value === 'running') {
    return;
  }
  const nextKind = requestedKind || (props.installation?.path ? 'update' : 'install');
  kind.value = nextKind;
  runStatus.value = 'idle';
  runError.value = '';
  runResult.value = null;
  activeRequest.value = null;
  cancelling.value = false;
  cancelRequested.value = false;
  languageHint.value = '';
  progressState.value = createPackageProgressState();
  invalidatePlan();

  if (
    ((nextKind === 'update' || nextKind === 'predownload') && existingDirectory.value) ||
    (nextKind === 'install' && installDirectory.value.trim())
  ) {
    checkPlan();
  }
}

defineExpose({ open });
</script>

<template>
  <ModalDialog
    :model-value="modelValue"
    :title="modalTitle"
    wide
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <template v-if="runStatus === 'idle'">
      <div class="pkg-head-row">
        <SegmentedControl
          :model-value="kind"
          :options="PACKAGE_KIND_OPTIONS"
          @update:model-value="onKindChange"
        />
      </div>

      <p class="pkg-intro">{{ kindIntro }}</p>

      <div v-if="kind === 'install'" class="pkg-form-stack">
        <div class="pkg-field">
          <label class="pkg-label" for="pkg-install-dir">安装目录（需为空目录）</label>
          <div class="pkg-dir-row">
            <input
              id="pkg-install-dir"
              v-model="installDirectory"
              type="text"
              class="input pkg-dir-input"
              placeholder="例如 D:\Games\Genshin Impact"
              @input="onInstallInputChanged"
            />
            <button type="button" class="btn has-leading-icon" @click="pickInstallDir">
              <AppIcon name="folder" :size="14" :stroke-width="2" />
              <span>选择目录</span>
            </button>
          </div>
          <p class="pkg-hint">请选择空目录，游戏可执行文件及数据目录将直接安装到所选目录内。</p>
        </div>

        <div class="pkg-field">
          <label class="pkg-label" for="pkg-install-channel">区服渠道</label>
          <select
            id="pkg-install-channel"
            v-model="installChannel"
            class="select pkg-select"
            @change="onInstallInputChanged"
          >
            <option v-for="opt in PACKAGE_CHANNEL_OPTIONS" :key="opt.value" :value="opt.value">
              {{ opt.label }}
            </option>
          </select>
        </div>
      </div>

      <template v-else>
        <div v-if="!existingDirectory" class="pkg-banner warning" role="status">
          <AppIcon name="alert-triangle" :size="15" :stroke-width="2" />
          <span>未检测到已安装的游戏路径，请先设置游戏路径，或切换到「下载安装」选择空目录安装。</span>
        </div>

        <div v-else class="inset pkg-target-card">
          <div class="pkg-target-row">
            <span class="pkg-target-key">游戏目录</span>
            <span class="pkg-mono pkg-target-val" :title="existingDirectory">{{ existingDirectory }}</span>
          </div>
          <div class="pkg-target-row">
            <span class="pkg-target-key">当前渠道</span>
            <span class="pkg-target-meta">
              <span>{{ getPackageChannelLabel(existingChannel) }}</span>
              <span class="badge badge-accent">v{{ installation?.version || '未知' }}</span>
            </span>
          </div>
        </div>
      </template>

      <div class="pkg-field">
        <div class="pkg-label-row">
          <span class="pkg-label">语音包选择（可多选，至少一项）</span>
          <span v-if="languageHint" class="pkg-inline-warn">{{ languageHint }}</span>
        </div>
        <div class="chip-group">
          <button
            v-for="lang in PACKAGE_LANGUAGE_OPTIONS"
            :key="lang.value"
            type="button"
            :class="['chip', { active: languages.includes(lang.value) }]"
            :aria-pressed="languages.includes(lang.value) ? 'true' : 'false'"
            @click="onToggleLanguage(lang.value)"
          >
            <AppIcon
              v-if="languages.includes(lang.value)"
              name="check"
              :size="12"
              :stroke-width="2.4"
            />
            <span>{{ lang.label }}</span>
          </button>
        </div>
      </div>

      <div v-if="planning" class="pkg-banner info shimmer-loading" role="status">
        <AppIcon name="refresh" :size="14" :stroke-width="2" class="anim-spin" />
        <span>正在向服务器获取资源清单与磁盘空间信息...</span>
      </div>

      <div v-else-if="planError" class="pkg-banner error" role="status">
        <AppIcon name="alert-circle" :size="15" :stroke-width="2" />
        <span>{{ planError }}</span>
      </div>

      <div v-else-if="plan" class="pkg-plan-wrap">
        <div class="inset pkg-plan-grid">
          <div class="pkg-plan-cell">
            <span class="pkg-plan-label">目标版本</span>
            <strong class="pkg-plan-value">v{{ plan.version || '未知' }}</strong>
          </div>
          <div class="pkg-plan-cell">
            <span class="pkg-plan-label">下载大小</span>
            <strong class="pkg-plan-value">{{ formatBytes(plan.downloadBytes) }}</strong>
          </div>
          <div class="pkg-plan-cell">
            <span class="pkg-plan-label">安装大小</span>
            <strong class="pkg-plan-value">{{ formatBytes(plan.installBytes) }}</strong>
          </div>
          <div class="pkg-plan-cell">
            <span class="pkg-plan-label">所需空间</span>
            <strong class="pkg-plan-value">{{ formatBytes(plan.requiredBytes) }}</strong>
          </div>
          <div class="pkg-plan-cell">
            <span class="pkg-plan-label">可用空间</span>
            <strong :class="['pkg-plan-value', { 'is-danger': diskInsufficient }]">
              {{ formatBytes(plan.availableBytes) }}
            </strong>
          </div>
        </div>

        <div v-if="plan.finished" class="pkg-banner success" role="status">
          <AppIcon name="check" :size="15" :stroke-width="2.4" />
          <span>
            {{
              kind === 'predownload'
                ? '当前预下载资源已就绪，无需重复下载。'
                : '当前目录已是目标版本，无需重复下载安装。'
            }}
          </span>
        </div>

        <div v-else-if="diskInsufficient" class="pkg-banner error" role="status">
          <AppIcon name="alert-triangle" :size="15" :stroke-width="2" />
          <span>
            磁盘可用空间不足：至少需要 {{ formatBytes(plan.requiredBytes) }}，当前可用
            {{ formatBytes(plan.availableBytes) }}。
          </span>
        </div>
      </div>
    </template>

    <template v-else>
      <div class="inset pkg-summary-bar">
        <div class="pkg-summary-tags">
          <span class="badge badge-accent">{{ getPackageKindShortLabel(activeKind) }}</span>
          <span v-if="displayVersion" class="badge">v{{ displayVersion }}</span>
          <span class="pkg-summary-text">{{ displayChannelLabel }}</span>
          <span class="pkg-summary-sep">·</span>
          <span class="pkg-summary-text">语音：{{ displayLanguages }}</span>
        </div>
        <div class="pkg-mono pkg-summary-dir" :title="displayDirectory">{{ displayDirectory }}</div>
      </div>

      <ol class="pkg-steps" aria-label="执行阶段">
        <li
          v-for="(phase, idx) in PACKAGE_PHASE_ORDER"
          :key="phase"
          :class="[
            'pkg-step',
            `is-${getPackagePhaseStatus(progressState, phase, runStatus)}`,
            { 'is-failed': (runStatus === 'error' || runStatus === 'cancelled') && progressState.phase === phase },
          ]"
        >
          <span class="pkg-step-dot">
            <AppIcon
              v-if="getPackagePhaseStatus(progressState, phase, runStatus) === 'completed'"
              name="check"
              :size="11"
              :stroke-width="2.6"
            />
            <span v-else>{{ idx + 1 }}</span>
          </span>
          <span class="pkg-step-label">{{ getPackagePhaseLabel(phase, activeKind) }}</span>
        </li>
      </ol>

      <div
        role="status"
        :class="[
          'pkg-banner',
          {
            info: runStatus === 'running',
            success: runStatus === 'success',
            warning: runStatus === 'cancelled',
            error: runStatus === 'error',
          },
        ]"
      >
        <AppIcon
          v-if="runStatus === 'running'"
          name="refresh"
          :size="14"
          :stroke-width="2"
          class="anim-spin"
        />
        <AppIcon v-else-if="runStatus === 'success'" name="check" :size="15" :stroke-width="2.4" />
        <AppIcon v-else-if="runStatus === 'cancelled'" name="alert-triangle" :size="15" :stroke-width="2" />
        <AppIcon v-else name="alert-circle" :size="15" :stroke-width="2" />
        <span>{{ runBannerText }}</span>
      </div>

      <div class="inset pkg-progress-card">
        <div class="pkg-progress-head">
          <span class="pkg-progress-phase">
            {{ getPackagePhaseLabel(progressState.phase, activeKind) }}
          </span>
          <div class="pkg-progress-stats">
            <span>{{ progressDetailText }}</span>
            <strong v-if="progressState.percent !== null">{{ progressState.percent }}%</strong>
          </div>
        </div>

        <ProgressBar
          v-if="progressState.percent !== null"
          :percent="progressState.percent"
          :tone="progressTone"
        />
        <div v-else class="progress-track">
          <div class="progress-fill pkg-indeterminate" />
        </div>

        <div class="pkg-progress-foot">
          <span class="pkg-mono pkg-progress-file" :title="progressState.file">
            {{ progressState.file || (runStatus === 'success' ? '全部文件校验通过' : '等待任务文件信息...') }}
          </span>
          <span
            v-if="runStatus === 'running' && progressState.speedBytesPerSec > 0"
            class="pkg-progress-speed"
          >
            {{ formatBytes(progressState.speedBytesPerSec) }}/s
          </span>
        </div>
      </div>
    </template>

    <template #footer="{ close }">
      <template v-if="runStatus === 'idle'">
        <button type="button" class="btn" @click="close">取消</button>
        <button
          v-if="planError"
          type="button"
          class="btn btn-primary"
          :disabled="planning"
          @click="checkPlan"
        >
          {{ planning ? '检查中...' : '重试检查' }}
        </button>
        <button
          v-else-if="!plan"
          type="button"
          class="btn btn-primary"
          :disabled="planning || Boolean(validationError)"
          @click="checkPlan"
        >
          {{ planning ? '检查中...' : '检查下载信息' }}
        </button>
        <template v-else>
          <button type="button" class="btn" :disabled="planning" @click="checkPlan">
            {{ planning ? '检查中...' : '重新检查' }}
          </button>
          <button
            v-if="!plan.finished"
            type="button"
            class="btn btn-primary"
            :disabled="planning || busy || diskInsufficient || Boolean(validationError)"
            @click="startRun()"
          >
            {{ startActionLabel }}
          </button>
        </template>
      </template>

      <template v-else-if="runStatus === 'running'">
        <button type="button" class="btn" @click="close">后台隐藏</button>
        <button
          type="button"
          class="btn btn-danger"
          :disabled="cancelling"
          @click="cancelRun"
        >
          {{ cancelling ? '正在取消...' : '取消任务' }}
        </button>
      </template>

      <template v-else-if="runStatus === 'error' || runStatus === 'cancelled'">
        <button type="button" class="btn" @click="backToConfig">返回配置</button>
        <button type="button" class="btn" @click="close">关闭</button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="busy"
          @click="retryRun"
        >
          重试
        </button>
      </template>

      <template v-else>
        <button type="button" class="btn btn-primary" @click="close">完成</button>
      </template>
    </template>
  </ModalDialog>
</template>

<style scoped>
.pkg-head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.pkg-intro {
  font-size: var(--text-ui);
  color: var(--text-secondary);
  max-width: 72ch;
  line-height: var(--leading-body);
  text-wrap: pretty;
}

.pkg-form-stack {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.pkg-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.pkg-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.pkg-label {
  font-size: var(--text-sm);
  font-weight: 600;
  color: var(--text-secondary);
}

.pkg-inline-warn {
  font-size: var(--text-sm);
  color: var(--warning);
}

.pkg-dir-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.pkg-dir-input {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: var(--text-sm);
}

.pkg-select {
  width: 100%;
}

.pkg-hint {
  font-size: var(--text-sm);
  color: var(--text-muted);
}

.pkg-target-card {
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.pkg-target-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.pkg-target-key {
  flex: none;
  font-size: var(--text-sm);
  color: var(--text-secondary);
}

.pkg-target-val {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: end;
}

.pkg-target-meta {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-ui);
}

.pkg-mono {
  font-family: var(--font-mono);
  font-size: var(--text-sm);
}

.pkg-banner {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0.643rem var(--space-3);
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-subtle);
  background: var(--bg-inset);
  font-size: var(--text-ui);
  line-height: var(--leading-ui);
}

.pkg-banner.info {
  background: var(--infobar-info-bg);
  border-color: var(--accent-border);
  color: var(--text-primary);
}

.pkg-banner.success {
  background: var(--infobar-success-bg);
  border-color: rgba(113, 204, 106, 0.35);
  color: var(--success);
}

.pkg-banner.warning {
  background: var(--warning-soft);
  border-color: rgba(226, 179, 84, 0.35);
  color: var(--warning);
}

.pkg-banner.error {
  background: var(--danger-soft);
  border-color: rgba(232, 104, 104, 0.35);
  color: var(--danger);
}

.pkg-plan-wrap {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.pkg-plan-grid {
  padding: 10px 12px;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(112px, 1fr));
  gap: 10px;
}

.pkg-plan-cell {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}

.pkg-plan-label {
  font-size: var(--text-xs);
  color: var(--text-muted);
}

.pkg-plan-value {
  font-size: var(--text-base);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.pkg-plan-value.is-danger {
  color: var(--danger);
}

.pkg-summary-bar {
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.pkg-summary-tags {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.pkg-summary-text {
  font-size: var(--text-sm);
  color: var(--text-secondary);
}

.pkg-summary-sep {
  color: var(--text-muted);
}

.pkg-summary-dir {
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pkg-steps {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.pkg-step {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.714rem;
  border-radius: var(--radius-xs);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: var(--text-sm);
  min-width: 0;
}

.pkg-step.is-active {
  background: var(--accent-soft);
  border-color: var(--accent-border);
  color: var(--text-primary);
  font-weight: 600;
}

.pkg-step.is-completed {
  background: var(--success-soft);
  border-color: rgba(113, 204, 106, 0.35);
  color: var(--success);
}

.pkg-step.is-failed {
  background: var(--danger-soft);
  border-color: rgba(232, 104, 104, 0.35);
  color: var(--danger);
}

.pkg-step-dot {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  flex: none;
  font-size: 11px;
  font-weight: 600;
  background: var(--bg-elevated);
  border: 1px solid var(--border-default);
}

.pkg-step.is-active .pkg-step-dot {
  background: var(--accent);
  border-color: transparent;
  color: var(--on-accent);
}

.pkg-step.is-completed .pkg-step-dot {
  background: var(--success);
  border-color: transparent;
  color: var(--on-semantic);
}

.pkg-step.is-failed .pkg-step-dot {
  background: var(--danger);
  border-color: transparent;
  color: var(--on-semantic);
}

.pkg-step-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.pkg-progress-card {
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.pkg-progress-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.pkg-progress-phase {
  font-size: var(--text-ui);
  font-weight: 600;
}

.pkg-progress-stats {
  display: flex;
  align-items: center;
  gap: 0.714rem;
  font-size: var(--text-sm);
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.pkg-progress-stats strong {
  color: var(--text-primary);
}

.pkg-progress-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-width: 0;
}

.pkg-progress-file {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-secondary);
}

.pkg-progress-speed {
  flex: none;
  font-size: var(--text-sm);
  color: var(--accent-text);
  font-variant-numeric: tabular-nums;
}

.progress-fill.pkg-indeterminate {
  width: 38%;
  animation: pkg-indeterminate 1.2s linear infinite;
}

@keyframes pkg-indeterminate {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}

@media (prefers-reduced-motion: reduce) {
  .progress-fill.pkg-indeterminate {
    animation: none;
    width: 100%;
    opacity: 0.45;
  }
}

@container (max-width: 540px) {
  .pkg-steps {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@container (max-width: 440px) {
  .pkg-dir-row,
  .pkg-target-row,
  .pkg-progress-head {
    flex-wrap: wrap;
  }
}
</style>
