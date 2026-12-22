<script setup>
import { ref, computed, onMounted, onUnmounted } from 'vue';
import { appState, showToast } from '../stores/appStore.js';
import { api } from '../api/index.js';
import { EVENTS, onEvent } from '../api/events.js';
import PageHeader from '../components/PageHeader.vue';
import SettingRow from '../components/SettingRow.vue';
import SettingExpander from '../components/SettingExpander.vue';
import ToggleSwitch from '../components/ToggleSwitch.vue';
import ModalDialog from '../components/ModalDialog.vue';
import GamePackageModal from '../components/GamePackageModal.vue';
import AppIcon from '../components/AppIcon.vue';
import {
  createConversionState,
  applyConversionProgress,
  getPhaseCounts,
  getVisiblePhases,
  formatProgressDetail,
  getItemPercent,
  getOperationLabel,
  getPhaseLabel,
  getStatusLabel,
} from './launchGameConversion.js';

const installation = ref(null);
const options = ref({
  fullscreen: false,
  borderless: true,
  unlockFps: false,
  targetFps: 120,
  usingHoyolabAccount: true,
  autoConvertChannel: true,
  usingBetterGenshinImpactAutomation: false,
  extraArgs: [],
  isIslandEnabled: false,
  isSetFieldOfViewEnabled: true,
  targetFov: 45,
  disablePlayerPerspective: true,
  disablePlayerDiveMosaic: false,
  disableFog: false,
  removeOpenTeamProgress: false,
  hideQuestBanner: false,
  disableEventCameraMove: false,
  disableShowDamageText: false,
  usingTouchScreen: false,
  redirectCombineEntry: false,
  combineMenuHotkey: 0,
  resinListItemId000106Allowed: true,
  resinListItemId000201Allowed: true,
  resinListItemId107009Allowed: true,
  resinListItemId107012Allowed: true,
  resinListItemId220007Allowed: true,
  displayPaimon: false,
  hidePlayerInfo: false,
  gamepadHotSwitchEnabled: false,
  redirectCatherine: false,
});
const islandStatus = ref({ connected: false, state: 'Stopped', pid: null, uid: null });
const islandError = ref('');
const showIslandWarn1 = ref(false);
const showIslandWarn2 = ref(false);
let unlistenIslandError = () => {};
let unlistenIslandStatus = () => {};
const manualPath = ref('');
const targetChannel = ref('official');
const converting = ref(false);
const launching = ref(false);
let unmounted = false;
const conversionState = ref(createConversionState());
const visiblePhases = computed(() => getVisiblePhases(conversionState.value));
const progressMessage = computed(() => {
  const state = conversionState.value;
  if (state.outcome === 'error') {
    return state.errorMessage || '渠道转换失败';
  }
  if (state.outcome === 'success') {
    return '转换完成';
  }
  const phase = state.activePhase;
  if (!phase) return '正在准备区服转换...';
  const counts = getPhaseCounts(state, phase);
  const label = getPhaseLabel(phase);
  return counts.total > 0 ? `${label}（${counts.completed}/${counts.total}）` : label;
});
const showConvert = ref(false);
const showPathModal = ref(false);
const showPackageModal = ref(false);
const packageModalRef = ref(null);
const packageActivity = ref({
  running: false,
  kind: 'install',
  phase: null,
  percent: null,
  label: '',
});
const packageRunning = computed(() => packageActivity.value.running);

const activeAcc = computed(() =>
  appState.gameAccounts.find((a) => a.uid === appState.activeGameUid) || appState.gameAccounts[0] || null
);

const channelLabel = computed(() => {
  const ch = installation.value?.channel;
  if (ch === 'bilibili') return '国服 B 服 (世界树)';
  if (ch === 'oversea') return '国际服 (Global)';
  return '国服官服 (天空岛)';
});

async function loadGameInfo() {
  try {
    installation.value = await api.launchGame.detectInstallation();
    if (installation.value) {
      manualPath.value = installation.value.path;
      targetChannel.value = installation.value.channel;
    }
    const loadedOptions = await api.launchGame.getOptions();
    options.value = { ...options.value, ...loadedOptions };
    const lastErr = await api.launchGame.getIslandError();
    if (lastErr) islandError.value = lastErr;
  } catch (_) {}
}

onMounted(async () => {
  unlistenIslandError = await onEvent(EVENTS.ISLAND_ERROR, (payload) => {
    const msg = payload?.message || 'Island 注入优化发生未知错误';
    islandError.value = msg;
    showToast(msg, 'danger');
  });
  unlistenIslandStatus = await onEvent(EVENTS.ISLAND_STATUS_CHANGED, (payload) => {
    if (!payload) return;
    islandStatus.value = {
      connected: Boolean(payload.connected),
      state: payload.state || 'Stopped',
      pid: payload.pid ?? null,
      uid: payload.uid ?? null,
    };
    if (payload.connected) {
      islandError.value = '';
    }
  });
  await loadGameInfo();
});
onUnmounted(() => {
  unmounted = true;
  unlistenIslandError();
  unlistenIslandStatus();
});

async function pickGamePath() {
  try {
    const inst = await api.launchGame.pickGamePath();
    if (!inst) return;
    installation.value = inst;
    manualPath.value = inst.path;
    targetChannel.value = inst.channel;
    showToast('游戏路径已保存', 'success');
  } catch (e) {
    showToast(e.message || '选择游戏路径失败', 'danger');
  }
}

async function saveGamePath() {
  if (!manualPath.value.trim()) return;
  try {
    installation.value = await api.launchGame.setGamePath(manualPath.value.trim());
    showPathModal.value = false;
    showToast('游戏路径已保存', 'success');
  } catch (e) {
    showToast(e.message || '设置游戏路径失败', 'danger');
  }
}

async function saveOptions() {
  try {
    await api.launchGame.saveOptions(options.value);
  } catch (e) {
    showToast(e.message || '保存启动参数失败', 'danger');
  }
}

async function onToggleIsland(nextVal) {
  if (!nextVal) {
    options.value.isIslandEnabled = false;
    await saveOptions();
    return;
  }
  showIslandWarn1.value = true;
}

function confirmIslandWarn1() {
  showIslandWarn1.value = false;
  showIslandWarn2.value = true;
}

async function confirmIslandWarn2() {
  showIslandWarn2.value = false;
  options.value.isIslandEnabled = true;
  await saveOptions();
  showToast('已启用注入优化', 'success');
}

async function launchGame() {
  if (launching.value || converting.value || packageRunning.value) return;
  launching.value = true;
  let autoConverted = false;
  try {
    await api.launchGame.launch(activeAcc.value?.uid || null, (progress) => {
      if (!autoConverted) {
        autoConverted = true;
        converting.value = true;
        conversionState.value = createConversionState();
        conversionState.value.outcome = 'running';
        showConvert.value = true;
      }
      applyConversionProgress(conversionState.value, progress);
    });
    if (autoConverted) {
      conversionState.value.outcome = 'success';
      converting.value = false;
      await loadGameInfo();
      setTimeout(() => {
        showConvert.value = false;
      }, 500);
    }
    showToast(`正在以「${activeAcc.value?.name || '旅行者'}」身份启动原神...`, 'success');
    await api.launchGame.waitForGameWindow(() => unmounted);
  } catch (e) {
    if (autoConverted) {
      conversionState.value.outcome = 'error';
      conversionState.value.errorMessage = e.message || '自动区服切换失败';
    }
    showToast(e.message || '启动游戏失败', 'danger');
  } finally {
    converting.value = false;
    launching.value = false;
  }
}

function getActiveItems(phase) {
  return (conversionState.value.phases?.[phase]?.items ?? []).filter(
    (item) => item.status !== 'completed',
  );
}

function openConvertModal() {
  if (!converting.value) {
    conversionState.value = createConversionState();
  }
  showConvert.value = true;
}

async function convertChannel() {
  if (converting.value || packageRunning.value) return;
  converting.value = true;
  conversionState.value = createConversionState();
  conversionState.value.outcome = 'running';
  try {
    const res = await api.launchGame.convertChannel(targetChannel.value, (progress) => {
      applyConversionProgress(conversionState.value, progress);
    });
    conversionState.value.outcome = 'success';
    installation.value = res.installation;
    manualPath.value = res.installation.path;
    showToast(res.message || '渠道/区服转换完成', 'success');
    await new Promise((resolve) => setTimeout(resolve, 500));
    showConvert.value = false;
  } catch (e) {
    const msg = e.message || '渠道转换失败';
    conversionState.value.outcome = 'error';
    conversionState.value.errorMessage = msg;
    showToast(msg, 'danger');
  } finally {
    converting.value = false;
  }
}

function openPackageModal(requestedKind = null) {
  packageModalRef.value?.open(requestedKind);
  showPackageModal.value = true;
}

function onPackageActivityChange(activity) {
  packageActivity.value = {
    running: Boolean(activity?.running),
    kind: activity?.kind || 'install',
    phase: activity?.phase || null,
    percent: typeof activity?.percent === 'number' ? activity.percent : null,
    label: activity?.label || '',
  };
}

async function onPackageCompleted(kind) {
  if (kind === 'install' || kind === 'update') {
    await loadGameInfo();
  }
}
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/LaunchGame.png"
      title="启动游戏"
      :subtitle="`当前账号：${activeAcc ? `${activeAcc.name} (${activeAcc.server})` : '未登录'} · 当前渠道：${channelLabel}`"
    >
      <template #actions>
        <button type="button" class="btn" :disabled="converting || packageRunning" @click="pickGamePath">
          设置游戏路径
        </button>
        <button
          type="button"
          :class="['btn', 'has-leading-icon', { 'shimmer-loading': packageRunning }]"
          :disabled="(converting || launching) && !packageRunning"
          @click="openPackageModal()"
        >
          <AppIcon name="download" :size="14" :stroke-width="2" />
          <span>{{ packageRunning ? packageActivity.label : '下载 / 预下载' }}</span>
        </button>
        <button type="button" class="btn" :disabled="packageRunning" @click="openConvertModal">
          多区服 / 渠道转换
        </button>
        <button
          type="button"
          :class="['btn', 'btn-primary', 'has-leading-icon', { 'shimmer-loading shimmer-loading-bright': launching }]"
          :disabled="converting || launching || packageRunning"
          @click="launchGame"
        >
          <AppIcon name="play" :size="13" :stroke-width="2" filled play-optical />
          <span>{{ launching ? '正在启动...' : '启动游戏' }}</span>
        </button>
      </template>
    </PageHeader>

    <SettingExpander
      icon="package"
      title="游戏资源与安装信息"
      :description="installation ? `${installation.path} (v${installation.version || '未知'})` : '未检测到游戏安装路径，请点击右上角设置或下载安装'"
      default-expanded
    >
      <SettingRow title="当前渠道识别" :description="channelLabel">
        <button type="button" class="btn btn-sm" :disabled="packageRunning" @click="loadGameInfo">
          重新检测
        </button>
      </SettingRow>
      <SettingRow
        title="下载与安装游戏"
        :description="packageRunning && packageActivity.kind === 'install' ? packageActivity.label : '选择空目录与区服渠道，下载安装完整原神客户端及语音包'"
      >
        <button
          type="button"
          class="btn btn-sm"
          :disabled="converting || launching || (packageRunning && packageActivity.kind !== 'install')"
          @click="openPackageModal('install')"
        >
          {{ packageRunning && packageActivity.kind === 'install' ? '查看进度' : '下载安装' }}
        </button>
      </SettingRow>
      <SettingRow
        title="更新与预下载"
        :description="
          packageRunning && packageActivity.kind !== 'install'
            ? packageActivity.label
            : installation
              ? `针对当前客户端（${channelLabel} · v${installation.version || '未知'}）检查版本更新或预下载下版本资源`
              : '需先检测到游戏路径或完成安装后方可使用'
        "
      >
        <div class="launch-row-actions">
          <button
            type="button"
            class="btn btn-sm"
            :disabled="
              converting ||
              launching ||
              (!packageRunning && !installation?.path) ||
              (packageRunning && packageActivity.kind !== 'update')
            "
            @click="openPackageModal('update')"
          >
            {{ packageRunning && packageActivity.kind === 'update' ? '查看进度' : '更新游戏' }}
          </button>
          <button
            type="button"
            class="btn btn-sm"
            :disabled="
              converting ||
              launching ||
              (!packageRunning && !installation?.path) ||
              (packageRunning && packageActivity.kind !== 'predownload')
            "
            @click="openPackageModal('predownload')"
          >
            {{ packageRunning && packageActivity.kind === 'predownload' ? '查看进度' : '预下载' }}
          </button>
        </div>
      </SettingRow>
    </SettingExpander>

    <SettingExpander
      icon="sliders"
      title="启动参数与高级选项"
      description="无边框窗口、全屏与帧率配置"
      default-expanded
    >
      <SettingRow
        title="使用米哈游账号免登录启动"
        description="自动为当前选中账号申请一次性登录票据（login_auth_ticket）进入游戏，仅支持国服官服与国际服"
      >
        <ToggleSwitch v-model="options.usingHoyolabAccount" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow
        title="启动时自动切换匹配区服"
        description="当选中账号与当前游戏客户端区服不一致时，启动前自动执行区服/渠道转换"
      >
        <ToggleSwitch v-model="options.autoConvertChannel" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow
        title="启动游戏后自动启动 BetterGI"
        description="待原神主窗口出现后，自动通过 bettergi://start 协议拉起 BetterGI"
      >
        <ToggleSwitch
          v-model="options.usingBetterGenshinImpactAutomation"
          @update:model-value="saveOptions"
        />
      </SettingRow>
      <SettingRow title="全屏模式 (-screen-fullscreen)" description="以独占/全屏方式启动游戏">
        <ToggleSwitch v-model="options.fullscreen" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="无边框窗口 (-popupwindow)" description="配合多显示器切换更流畅">
        <ToggleSwitch v-model="options.borderless" @update:model-value="saveOptions" />
      </SettingRow>
    </SettingExpander>

    <SettingExpander
      icon="sparkles"
      title="注入优化"
      :class="{ 'island-expander-danger': !islandStatus.connected || Boolean(islandError) }"
      :description="islandError ? `运行异常：${islandError}` : (islandStatus.connected ? `已连接 (PID: ${islandStatus.pid}${islandStatus.uid ? ` · UID: ${islandStatus.uid}` : ''})` : '危险功能可能导致封号请谨慎使用')"
      default-expanded
    >
      <SettingRow
        title="注入优化"
        description="需以管理员权限运行"
      >
        <ToggleSwitch :model-value="options.isIslandEnabled" @update:model-value="onToggleIsland" />
      </SettingRow>
      <SettingRow
        v-if="islandError"
        title="最近一次错误信息"
        :description="islandError"
      >
        <button type="button" class="btn btn-sm" @click="islandError = ''">清除</button>
      </SettingRow>
      <SettingRow title="解锁帧率" description="覆盖游戏内默认 60 FPS 上限（热更新生效）">
        <ToggleSwitch v-model="options.unlockFps" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow v-if="options.unlockFps" title="目标帧率 (FPS)" description="建议设置为显示器刷新率">
        <input
          v-model.number="options.targetFps"
          type="number"
          min="30"
          max="360"
          class="input launch-num-input"
          @change="saveOptions"
        />
      </SettingRow>
      <SettingRow title="修改视场角 (FOV)" description="自定义游戏相机视场角">
        <ToggleSwitch v-model="options.isSetFieldOfViewEnabled" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow v-if="options.isSetFieldOfViewEnabled" title="目标视场角 (FOV)" description="默认 45">
        <input
          v-model.number="options.targetFov"
          type="number"
          min="10"
          max="120"
          step="1"
          class="input launch-num-input"
          @change="saveOptions"
        />
      </SettingRow>
      <SettingRow title="去除角色虚化" description="近距离仰视角色时不虚化模型">
        <ToggleSwitch v-model="options.disablePlayerPerspective" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="去除潜水马赛克" description="水下潜水时移除角色遮挡马赛克">
        <ToggleSwitch v-model="options.disablePlayerDiveMosaic" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="关闭迷雾渲染" description="移除大世界远景迷雾">
        <ToggleSwitch v-model="options.disableFog" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="移除进队进度条" description="切换队伍配置时跳过读取进度条">
        <ToggleSwitch v-model="options.removeOpenTeamProgress" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="隐藏任务横幅" description="隐藏屏幕上方任务追踪横幅提示">
        <ToggleSwitch v-model="options.hideQuestBanner" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="禁用事件镜头移动" description="触发机关或事件时禁止强制拉扯镜头">
        <ToggleSwitch v-model="options.disableEventCameraMove" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="隐藏伤害数字" description="隐藏战斗时的伤害飘字">
        <ToggleSwitch v-model="options.disableShowDamageText" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="隐藏玩家信息" description="隐藏右下角 UID 等玩家信息（适合截图录屏）">
        <ToggleSwitch v-model="options.hidePlayerInfo" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="重定向合成台入口" description="直接从快捷入口打开合成台">
        <ToggleSwitch v-model="options.redirectCombineEntry" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="重定向凯瑟琳" description="快捷打开冒险家协会交互">
        <ToggleSwitch v-model="options.redirectCatherine" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="展示派蒙" description="在大世界中持续显示派蒙">
        <ToggleSwitch v-model="options.displayPaimon" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="使用触屏模式" description="强制启用触屏操作界面">
        <ToggleSwitch v-model="options.usingTouchScreen" @update:model-value="saveOptions" />
      </SettingRow>
      <SettingRow title="手柄热切换" description="无需进入设置即可在键鼠与手柄间热切换">
        <ToggleSwitch v-model="options.gamepadHotSwitchEnabled" @update:model-value="saveOptions" />
      </SettingRow>
    </SettingExpander>

    <ModalDialog v-model="showPathModal" title="设置游戏可执行文件路径">
      <input v-model="manualPath" type="text" class="input" placeholder="例如 D:\Games\Genshin Impact\Genshin Impact Game\YuanShen.exe" />
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button type="button" class="btn btn-primary" @click="saveGamePath">保存</button>
      </template>
    </ModalDialog>

    <ModalDialog v-model="showConvert" title="多区服 / 渠道转换" wide>
      <p class="convert-intro">支持在国服官服 (Official)、国服 B 服 (Bilibili) 与国际服 (Global) 之间切换配置与差异资源。</p>
      <select
        v-if="!converting && visiblePhases.length === 0"
        v-model="targetChannel"
        class="select convert-channel-select"
      >
        <option value="official">国服官服 · 天空岛 (Official)</option>
        <option value="bilibili">国服 B 服 · 世界树 (Bilibili)</option>
        <option value="oversea">国际服 · Global (Oversea)</option>
      </select>

      <div
        v-if="converting || conversionState.outcome !== 'idle'"
        role="status"
        :class="['convert-status-banner', { error: conversionState.outcome === 'error' }]"
      >
        <span>{{ progressMessage }}</span>
        <span v-if="conversionState.outcome === 'error'" class="convert-status-hint">
          转换未完成，已执行的安装操作可能已回滚。
        </span>
      </div>

      <div v-if="visiblePhases.length > 0" class="convert-phases">
        <section v-for="phase in visiblePhases" :key="phase" class="convert-phase-group">
          <div class="convert-phase-header">
            <div class="convert-phase-title">
              <span>{{ getPhaseLabel(phase) }}</span>
              <span
                v-if="converting && conversionState.activePhase === phase"
                class="badge badge-accent"
              >
                当前阶段
              </span>
            </div>
            <div class="convert-phase-progress-slot">
              <div
                v-if="getPhaseCounts(conversionState, phase).total > 0"
                class="convert-progress-line"
              >
                <div
                  :class="[
                    'progress-fill',
                    getPhaseCounts(conversionState, phase).completed ===
                    getPhaseCounts(conversionState, phase).total
                      ? 'success'
                      : '',
                  ]"
                  :style="{
                    '--progress': `${Math.round(
                      (getPhaseCounts(conversionState, phase).completed /
                        getPhaseCounts(conversionState, phase).total) *
                        100,
                    )}%`,
                  }"
                />
              </div>
            </div>
            <span class="convert-phase-count">
              {{ getPhaseCounts(conversionState, phase).completed }} / {{ getPhaseCounts(conversionState, phase).total }}
            </span>
          </div>

          <ul v-if="getActiveItems(phase).length" class="convert-item-list">
            <li
              v-for="item in getActiveItems(phase)"
              :key="item.id"
              :class="['convert-item-row', { 'shimmer-loading is-running': item.status === 'running' }]"
            >
              <div class="convert-item-label">
                <span class="convert-item-op">{{ getOperationLabel(item.operation) }}</span>
                <span v-if="item.path" class="convert-item-path" :title="item.path">{{ item.path }}</span>
              </div>
              <div class="convert-item-progress-slot">
                <div
                  v-if="item.status === 'running' && getItemPercent(item) !== null"
                  class="convert-progress-line"
                >
                  <div
                    class="progress-fill"
                    :style="{ '--progress': `${getItemPercent(item)}%` }"
                  />
                </div>
              </div>
              <span class="convert-item-detail" :title="formatProgressDetail(item)">
                {{ formatProgressDetail(item) }}
              </span>
              <span
                :class="[
                  'badge convert-item-status',
                  item.status === 'running' ? 'badge-accent' : 'badge-muted',
                ]"
              >
                {{ getStatusLabel(item.status) }}
              </span>
            </li>
          </ul>
        </section>
      </div>

      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">{{ converting ? '关闭' : '取消' }}</button>
        <button type="button" class="btn btn-primary" :disabled="converting" @click="convertChannel">
          {{ converting ? '转换中...' : '开始转换' }}
        </button>
      </template>
    </ModalDialog>

    <ModalDialog v-model="showIslandWarn1" title="风险警告（1/2）">
      <p class="island-warn-text">
        注入优化会向游戏进程注入第三方动态链接库（UnlockerIsland DLL）并修改运行时内存行为，可能违反游戏服务条款并<strong>导致账号封禁</strong>。
      </p>
      <p class="island-warn-sub">是否确认了解上述封禁风险并继续？</p>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button type="button" class="btn btn-danger" @click="confirmIslandWarn1">我已知晓风险，继续</button>
      </template>
    </ModalDialog>

    <ModalDialog v-model="showIslandWarn2" title="免责声明（2/2）">
      <p class="island-warn-text">
        启用本功能即表示您完全理解并自愿承担因使用注入优化而产生的一切后果（包括但不限于账号封禁、数据异常或游戏崩溃）。
      </p>
      <p class="island-warn-sub">本项目及开发者不对任何因使用该功能造成的损失承担任何责任。</p>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button type="button" class="btn btn-danger" @click="confirmIslandWarn2">同意免责声明并启用</button>
      </template>
    </ModalDialog>

    <GamePackageModal
      ref="packageModalRef"
      v-model="showPackageModal"
      :installation="installation"
      :busy="converting || launching"
      @activity-change="onPackageActivityChange"
      @completed="onPackageCompleted"
    />
  </div>
</template>

<style scoped>
.island-expander-danger :deep(.setting-expander-head .setting-row-desc) {
  color: var(--danger);
}

.island-warn-text {
  color: var(--danger);
  max-width: 72ch;
  line-height: var(--leading-body);
  text-wrap: pretty;
}

.island-warn-sub {
  margin-top: var(--space-2);
}

.launch-num-input {
  width: 6.857rem;
  font-variant-numeric: tabular-nums;
}

.launch-row-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.convert-intro {
  margin-bottom: 5px;
}

.convert-channel-select {
  width: 100%;
}
.convert-status-banner {
  margin-top: 6px;
  padding: 4px 8px;
  border-radius: var(--radius-sm);
  background: var(--bg-inset);
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: var(--text-ui);
}

.convert-status-banner.error {
  background: var(--danger-soft);
  color: var(--danger);
}

.convert-status-hint {
  font-size: var(--text-sm);
  color: var(--text-secondary);
}

.convert-phases {
  margin-top: 6px;
  max-height: clamp(14rem, 48dvh, 30rem);
  overflow-y: auto;
  overscroll-behavior: contain;
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding-inline-end: 0.286rem;
}

.convert-phase-group {
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.convert-phase-header {
  display: grid;
  grid-template-columns: minmax(0, 1fr) clamp(6rem, 18cqi, 9rem) 4.5rem;
  align-items: center;
  gap: var(--space-2);
}

.convert-phase-title {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-weight: 600;
  font-size: var(--text-ui);
}

.convert-phase-progress-slot {
  width: 100%;
  display: flex;
  align-items: center;
}

.convert-phase-count {
  width: 100%;
  text-align: end;
  white-space: nowrap;
  font-size: var(--text-sm);
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.convert-progress-line {
  width: 100%;
  height: 2px;
  border-radius: var(--radius-pill);
  background: var(--bg-inset);
  overflow: hidden;
  flex-shrink: 0;
}

.convert-item-list {
  list-style: none;
  margin: 0 0 0 var(--space-1);
  padding: 1px 0 1px 0.714rem;
  border-inline-start: 1px solid var(--border-strong);
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.convert-item-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) clamp(5.5rem, 16cqi, 9rem) clamp(6.5rem, 20cqi, 10rem) 4rem;
  align-items: center;
  gap: var(--space-2);
  padding: 2px 6px;
  border-radius: var(--radius-xs);
}

.convert-item-row.is-running {
  background: rgba(105, 201, 241, 0.05);
}

.convert-item-label {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  overflow: hidden;
}

.convert-item-op {
  flex-shrink: 0;
  font-size: var(--text-sm);
  font-weight: 500;
}

.convert-item-path {
  font-family: var(--font-mono);
  font-size: var(--text-sm);
  color: var(--text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.convert-item-progress-slot {
  width: 100%;
  display: flex;
  align-items: center;
}

.convert-item-detail {
  width: 100%;
  text-align: end;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: var(--text-sm);
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.convert-item-status {
  width: 100%;
  justify-content: center;
  text-align: center;
  white-space: nowrap;
}

.badge-muted {
  background: var(--bg-elevated);
  color: var(--text-muted);
}

.progress-fill.indeterminate {
  width: 38%;
  animation: convert-indeterminate 1.2s linear infinite;
}

@keyframes convert-indeterminate {
  0% {
    transform: translateX(-100%);
  }
  100% {
    transform: translateX(300%);
  }
}

@media (prefers-reduced-motion: reduce) {
  .progress-fill.indeterminate {
    animation: none;
    width: 100%;
    opacity: 0.45;
  }
}

@container (max-width: 560px) {
  .convert-phase-header {
    grid-template-columns: minmax(0, 1fr) 4.5rem;
  }
  .convert-phase-progress-slot {
    grid-column: 1 / -1;
    order: 3;
  }
  .convert-item-row {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .convert-item-progress-slot {
    grid-column: 1 / -1;
    order: 3;
  }
  .convert-item-detail {
    text-align: start;
    grid-column: 1 / -1;
    order: 4;
  }
}
</style>
