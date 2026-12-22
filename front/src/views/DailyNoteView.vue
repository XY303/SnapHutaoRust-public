<script setup>
import { ref, computed, onMounted, onActivated } from 'vue';
import {
  appState,
  showToast,
  formatRegionName,
  syncAccountsFromBackend,
  openUserDialog,
} from '../stores/appStore.js';
import { api } from '../api/index.js';
import PageHeader from '../components/PageHeader.vue';
import ProgressBar from '../components/ProgressBar.vue';
import ModalDialog from '../components/ModalDialog.vue';
import ToggleSwitch from '../components/ToggleSwitch.vue';
import CachedImg from '../components/CachedImg.vue';
import AppIcon from '../components/AppIcon.vue';

const notes = ref([]);
const loading = ref(false);
const refreshingUid = ref('');
const adding = ref(false);
const selectedAddUid = ref('');
const showNotify = ref(false);
const showWebhook = ref(false);
const savingOptions = ref(false);

const notifyOptions = ref({
  resinThreshold: 160,
  homeCoinThreshold: 2000,
  notifyTransformer: false,
  notifyDailyTask: false,
  notifyExpedition: false,
  webhookUrl: '',
  silent: false,
  autoRefresh: false,
  refreshIntervalSecs: 1800,
});

const untrackedAccounts = computed(() => {
  const tracked = new Set(notes.value.map((n) => n.uid));
  return appState.gameAccounts.filter((a) => !tracked.has(a.uid));
});

function syncDefaultAddUid() {
  if (untrackedAccounts.value.length === 0) {
    selectedAddUid.value = '';
    return;
  }
  if (!untrackedAccounts.value.some((a) => a.uid === selectedAddUid.value)) {
    const activeMatch = untrackedAccounts.value.find((a) => a.uid === appState.activeGameUid);
    selectedAddUid.value = activeMatch ? activeMatch.uid : untrackedAccounts.value[0].uid;
  }
}

async function loadData() {
  await syncAccountsFromBackend();
  try {
    notes.value = await api.dailyNote.list();
  } catch (_) {
    notes.value = [];
  }
  try {
    const opts = await api.dailyNote.getNotifyOptions();
    if (opts) {
      notifyOptions.value = {
        ...notifyOptions.value,
        ...opts,
        webhookUrl: opts.webhookUrl || '',
      };
    }
  } catch (_) {}
  syncDefaultAddUid();
}

onMounted(loadData);
onActivated(loadData);

async function addSelectedAccount() {
  const uid = selectedAddUid.value;
  if (!uid || adding.value) return;
  adding.value = true;
  try {
    const note = await api.dailyNote.add(uid);
    const idx = notes.value.findIndex((n) => n.uid === note.uid);
    if (idx >= 0) {
      notes.value.splice(idx, 1, note);
    } else {
      notes.value.unshift(note);
    }
    syncDefaultAddUid();
    showToast(`已添加 ${note.nickname || uid} 的实时便笺`, 'success');
  } catch (e) {
    showToast(e.message || '添加实时便笺失败', 'danger');
  } finally {
    adding.value = false;
  }
}

async function removeNote(note) {
  try {
    await api.dailyNote.remove(note.uid);
    notes.value = notes.value.filter((n) => n.uid !== note.uid);
    syncDefaultAddUid();
    showToast(`已移除 ${note.nickname || note.uid} 的实时便笺`, 'info');
  } catch (e) {
    showToast(e.message || '移除失败', 'danger');
  }
}

async function refreshAll() {
  if (loading.value) return;
  if (!notes.value.length && !appState.gameAccounts.length) {
    showToast('请先登录米哈游 / HoYoLAB 账号', 'info');
    return;
  }
  loading.value = true;
  try {
    notes.value = await api.dailyNote.refresh(null);
    syncDefaultAddUid();
    showToast('实时便笺已全部刷新', 'success');
  } catch (e) {
    showToast(e.message || '刷新实时便笺失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function refreshOne(uid) {
  if (refreshingUid.value) return;
  refreshingUid.value = uid;
  try {
    notes.value = await api.dailyNote.refresh(uid);
    showToast(`UID ${uid} 实时便笺已刷新`, 'success');
  } catch (e) {
    showToast(e.message || '刷新失败', 'danger');
  } finally {
    refreshingUid.value = '';
  }
}

async function saveOptions(closeModal, successText) {
  if (savingOptions.value) return;
  savingOptions.value = true;
  try {
    const payload = {
      ...notifyOptions.value,
      resinThreshold: notifyOptions.value.resinThreshold ? Number(notifyOptions.value.resinThreshold) : null,
      homeCoinThreshold: notifyOptions.value.homeCoinThreshold ? Number(notifyOptions.value.homeCoinThreshold) : null,
      refreshIntervalSecs: Number(notifyOptions.value.refreshIntervalSecs || 1800),
      webhookUrl: notifyOptions.value.webhookUrl?.trim() || null,
    };
    await api.dailyNote.saveNotifyOptions(payload);
    showToast(successText, 'success');
    closeModal();
  } catch (e) {
    showToast(e.message || '保存配置失败', 'danger');
  } finally {
    savingOptions.value = false;
  }
}

function formatDuration(secs) {
  const s = Number(secs || 0);
  if (s <= 0) return '已完成';
  const days = Math.floor(s / 86400);
  const hours = Math.floor((s % 86400) / 3600);
  const mins = Math.floor((s % 3600) / 60);
  if (days > 0) return hours > 0 ? `${days}天${hours}时` : `${days}天`;
  if (hours > 0) return mins > 0 ? `${hours}时${mins}分` : `${hours}小时`;
  return `${Math.max(1, mins)}分钟`;
}

function formatRecoveryTarget(secs, updatedAt) {
  const s = Number(secs || 0);
  if (s <= 0) return '已完全恢复';
  const base = updatedAt || Date.now();
  const target = new Date(base + s * 1000);
  const now = new Date();
  const isToday = target.toDateString() === now.toDateString();
  const hh = String(target.getHours()).padStart(2, '0');
  const mm = String(target.getMinutes()).padStart(2, '0');
  const dayLabel = isToday ? '今日' : '明日';
  return `${dayLabel} ${hh}:${mm} 回满 · 剩 ${formatDuration(s)}`;
}

function formatUpdatedAt(ms) {
  if (!ms) return '';
  const d = new Date(ms);
  const hh = String(d.getHours()).padStart(2, '0');
  const mm = String(d.getMinutes()).padStart(2, '0');
  return `${hh}:${mm} 更新`;
}

function taskExtraStatus(note) {
  if (note.isExtraTaskRewardReceived) return '已领额外奖励';
  if (note.finishedTasks >= note.totalTasks && note.totalTasks > 0) return '可领额外奖励';
  return '待完成';
}
</script>

<template>
  <div class="page-container">
    <PageHeader
      icon="/assets/navigation/DailyNote.png"
      title="实时便笺"
      subtitle="实时追踪原粹树脂、每日委托、洞天宝钱、探索派遣与参量质变仪"
    >
      <template #actions>
        <div v-if="untrackedAccounts.length" class="chip-group">
          <select v-model="selectedAddUid" class="select">
            <option v-for="acc in untrackedAccounts" :key="acc.uid" :value="acc.uid">
              {{ acc.name }} ({{ acc.uid }} · {{ acc.server }})
            </option>
          </select>
          <button type="button" class="btn has-leading-icon" :disabled="adding" @click="addSelectedAccount">
            <AppIcon name="plus" :size="14" :stroke-width="2" />
            <span>{{ adding ? '添加中...' : '添加便笺' }}</span>
          </button>
        </div>
        <button type="button" class="btn" @click="showNotify = true">通知设置</button>
        <button type="button" class="btn" @click="showWebhook = true">Webhook</button>
        <button type="button" class="btn btn-primary has-leading-icon" :disabled="loading" @click="refreshAll">
          <AppIcon name="refresh" :size="14" :stroke-width="2" :class="{ 'anim-spin': loading }" />
          <span>全部刷新</span>
        </button>
      </template>
    </PageHeader>

    <section v-if="!notes.length" class="card empty-state dn-empty-state">
      <img src="/assets/navigation/DailyNote.png" width="56" height="56" alt="" />
      <strong>{{ appState.gameAccounts.length ? '尚未添加任何角色的实时便笺' : '尚未登录米哈游 / HoYoLAB 账号' }}</strong>
      <small>
        {{
          appState.gameAccounts.length
            ? '点击下方按钮立即追踪当前角色的树脂、委托与派遣进度'
            : '请先登录账号，再添加角色实时便笺'
        }}
      </small>
      <div class="chip-group dn-empty-actions">
        <button
          v-if="!appState.gameAccounts.length"
          type="button"
          class="btn btn-primary"
          @click="openUserDialog($event)"
        >
          登录账号
        </button>
        <button
          v-else
          type="button"
          class="btn btn-primary has-leading-icon"
          :disabled="adding"
          @click="addSelectedAccount"
        >
          <AppIcon name="plus" :size="14" :stroke-width="2" />
          <span>{{ adding ? '正在拉取...' : '追踪当前角色便笺' }}</span>
        </button>
      </div>
    </section>

    <div v-else class="dn-grid stagger-grid">
      <section
        v-for="note in notes"
        :key="note.uid"
        :class="['card', 'dn-card', { 'shimmer-loading': loading || refreshingUid === note.uid }]"
      >
        <header class="dn-card-head">
          <div class="dn-card-title">
            <strong>{{ note.nickname || '旅行者' }}</strong>
            <span class="badge badge-accent">{{ formatRegionName(note.region) }}</span>
            <span v-if="note.level" class="badge">Lv.{{ note.level }}</span>
          </div>
          <div class="dn-card-actions">
            <small class="dn-updated">{{ formatUpdatedAt(note.updatedAt) }}</small>
            <button
              type="button"
              class="btn btn-ghost btn-sm dn-card-icon-btn"
              title="刷新此角色便笺"
              aria-label="刷新此角色便笺"
              :disabled="refreshingUid === note.uid"
              @click="refreshOne(note.uid)"
            >
              <AppIcon name="refresh" :size="13" :stroke-width="2" :class="{ 'anim-spin': refreshingUid === note.uid }" />
            </button>
            <button
              type="button"
              class="btn btn-ghost btn-sm dn-card-icon-btn"
              title="移除此角色便笺"
              aria-label="移除此角色便笺"
              @click="removeNote(note)"
            >
              <AppIcon name="close" :size="13" :stroke-width="2" />
            </button>
          </div>
        </header>

        <small class="dn-uid-line">UID {{ note.uid }}</small>

        <!-- 原粹树脂 -->
        <div class="inset dn-resin-box">
          <div class="dn-resin-row">
            <div class="dn-resin-left">
              <img src="/assets/home/UI_ItemIcon_106.png" width="32" height="32" alt="" />
              <div>
                <div class="dn-resin-num">
                  <strong>{{ note.currentResin }}</strong>
                  <span>/ {{ note.maxResin || 200 }}</span>
                </div>
                <small>{{ formatRecoveryTarget(note.resinRecoverySecs, note.updatedAt) }}</small>
              </div>
            </div>
            <span
              :class="[
                'badge',
                'dn-resin-badge',
                note.currentResin >= (notifyOptions.resinThreshold || 160) ? 'badge-warning' : 'badge-accent',
              ]"
            >
              原粹树脂
            </span>
          </div>
          <ProgressBar
            :percent="Math.min(100, (note.currentResin / (note.maxResin || 200)) * 100)"
            :tone="note.currentResin >= (notifyOptions.resinThreshold || 160) ? 'warning' : 'accent'"
          />
        </div>

        <!-- 四项核心状态 -->
        <div class="dn-metrics-grid">
          <div class="inset dn-metric">
            <div class="dn-metric-top">
              <img src="/assets/home/UI_MarkQuest_Events_Proce.png" width="18" height="18" alt="" />
              <small>每日委托</small>
            </div>
            <strong>{{ note.finishedTasks }} / {{ note.totalTasks }}</strong>
            <small class="dn-metric-sub">
              {{ taskExtraStatus(note) }}
              <template v-if="note.attendanceVisible"> · 历练点 {{ note.storedAttendance.toFixed(1) }}</template>
            </small>
          </div>

          <div class="inset dn-metric">
            <div class="dn-metric-top">
              <img src="/assets/home/UI_ItemIcon_204.png" width="18" height="18" alt="" />
              <small>洞天宝钱</small>
            </div>
            <strong>{{ note.maxHomeCoin > 0 ? `${note.homeCoin} / ${note.maxHomeCoin}` : '未解锁' }}</strong>
            <small>
              {{
                note.maxHomeCoin > 0
                  ? (note.homeCoinRecoverySecs > 0 ? `剩 ${formatDuration(note.homeCoinRecoverySecs)}` : '已满额')
                  : '需解锁尘歌壶'
              }}
            </small>
          </div>

          <div class="inset dn-metric">
            <div class="dn-metric-top">
              <img src="/assets/home/UI_MarkTower.png" width="18" height="18" alt="" />
              <small>周本减半</small>
            </div>
            <strong>{{ (note.resinDiscountLimit || 3) - note.remainDiscounts }} / {{ note.resinDiscountLimit || 3 }}</strong>
            <small>本周剩余 {{ note.remainDiscounts }} 次</small>
          </div>

          <div class="inset dn-metric">
            <div class="dn-metric-top">
              <img src="/assets/home/UI_ItemIcon_220021.png" width="18" height="18" alt="" />
              <small>参量质变仪</small>
            </div>
            <strong :class="{ 'dn-ready': note.transformerReady }">
              {{ note.transformerRecoveryText || (note.transformerReady ? '已就绪' : '冷却中') }}
            </strong>
            <small>{{ note.transformerObtained ? (note.transformerReady ? '可立即使用' : '冷却倒计时') : '尚未获取' }}</small>
          </div>
        </div>

        <!-- 探索派遣 -->
        <div class="inset dn-expeditions">
          <div class="dn-exp-head">
            <small>探索派遣</small>
            <strong>{{ note.currentExpeditionNum }} / {{ note.maxExpeditionNum || note.expeditions.length }}</strong>
          </div>
          <div v-if="note.expeditions.length" class="dn-exp-list">
            <div v-for="(exp, idx) in note.expeditions" :key="idx" class="dn-exp-item">
              <CachedImg v-if="exp.avatarIcon" class="content-image" :src="exp.avatarIcon" width="28" height="28" alt="" />
              <span :class="['dn-exp-status', { done: exp.finished }]">
                {{ exp.finished ? '已完成' : formatDuration(exp.remainingSecs) }}
              </span>
            </div>
          </div>
          <small v-else>暂无派遣中的角色</small>
        </div>
      </section>
    </div>

    <!-- 通知设置弹窗 -->
    <ModalDialog v-model="showNotify" title="实时便笺通知配置">
      <div class="dn-modal-form">
        <div class="kv-item">
          <span>原粹树脂提醒阈值</span>
          <input v-model.number="notifyOptions.resinThreshold" type="number" min="40" max="200" class="input dn-num-input" />
        </div>
        <div class="kv-item">
          <span>洞天宝钱提醒阈值</span>
          <input v-model.number="notifyOptions.homeCoinThreshold" type="number" min="100" max="2400" step="100" class="input dn-num-input" />
        </div>
        <div class="kv-item">
          <span>自动刷新间隔</span>
          <select v-model.number="notifyOptions.refreshIntervalSecs" class="select">
            <option :value="900">15 分钟</option>
            <option :value="1800">30 分钟</option>
            <option :value="3600">1 小时</option>
            <option :value="7200">2 小时</option>
            <option :value="14400">4 小时</option>
          </select>
        </div>
        <div class="kv-item">
          <span>开启定时自动刷新</span>
          <ToggleSwitch v-model="notifyOptions.autoRefresh" />
        </div>
        <div class="kv-item">
          <span>参量质变仪就绪提醒</span>
          <ToggleSwitch v-model="notifyOptions.notifyTransformer" />
        </div>
        <div class="kv-item">
          <span>每日委托未完成提醒</span>
          <ToggleSwitch v-model="notifyOptions.notifyDailyTask" />
        </div>
        <div class="kv-item">
          <span>探索派遣完成提醒</span>
          <ToggleSwitch v-model="notifyOptions.notifyExpedition" />
        </div>
        <div class="kv-item">
          <span>免打扰静音模式</span>
          <ToggleSwitch v-model="notifyOptions.silent" />
        </div>
      </div>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="savingOptions"
          @click="saveOptions(close, '便笺通知配置已保存')"
        >
          {{ savingOptions ? '保存中...' : '保存设置' }}
        </button>
      </template>
    </ModalDialog>

    <!-- Webhook 推送配置弹窗 -->
    <ModalDialog v-model="showWebhook" title="配置 Webhook 推送">
      <div class="dn-modal-form">
        <small>每次刷新实时便笺后，会自动将最新 JSON 数据 POST 到该地址（请求头附带 `x-uid`）。留空即可关闭推送。</small>
        <input
          v-model="notifyOptions.webhookUrl"
          type="url"
          class="input"
          placeholder="https://your-webhook.example.com/hook"
        />
      </div>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="savingOptions"
          @click="saveOptions(close, 'Webhook 配置已保存')"
        >
          {{ savingOptions ? '保存中...' : '保存配置' }}
        </button>
      </template>
    </ModalDialog>
  </div>
</template>

<style scoped>
.dn-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, clamp(19rem, 28cqi, 24rem)), 1fr));
  gap: var(--space-3);
  align-items: stretch;
}

@media (prefers-reduced-motion: no-preference) {
  .dn-grid {
    transition: gap var(--dur-layout) var(--ease-layout);
  }
}

.dn-card {
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  gap: 0.714rem;
}

.dn-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.dn-card-title {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.dn-card-title strong {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.dn-card-title .badge {
  flex-shrink: 0;
}

.dn-card-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.dn-updated {
  color: var(--text-muted);
  font-size: var(--text-xs);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.dn-uid-line {
  margin-top: -6px;
  color: var(--text-muted);
}

.dn-resin-box {
  padding: 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.dn-resin-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.dn-resin-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.dn-resin-left > div {
  min-width: 0;
}

.dn-resin-left small {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.dn-resin-badge {
  flex: none;
  white-space: nowrap;
}

.dn-resin-num {
  display: flex;
  align-items: baseline;
  gap: var(--space-1);
  font-variant-numeric: tabular-nums;
  color: var(--text-secondary);
}

.dn-resin-num strong {
  font-size: var(--text-xl);
  line-height: 1.1;
  color: var(--text-primary);
}

.dn-metrics-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-2);
}

.dn-metric {
  min-width: 0;
  padding: var(--space-2) 0.714rem;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.dn-metric-top {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dn-metric strong {
  font-size: var(--text-base);
  font-variant-numeric: tabular-nums;
}

.dn-metric-sub {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.dn-ready {
  color: var(--success);
}

.dn-expeditions {
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.dn-exp-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.dn-exp-list {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 4px;
}

.dn-exp-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
}

.dn-exp-item img {
  border-radius: 50%;
  background: var(--bg-card);
  outline: 1px solid var(--image-outline);
  outline-offset: -1px;
}

.dn-empty-state {
  padding: 2.571rem 1.429rem;
}

.dn-empty-actions {
  margin-top: var(--space-2);
}

.dn-card-icon-btn {
  width: 26px;
  padding: 0;
}

.dn-exp-status {
  font-size: var(--text-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-secondary);
  white-space: nowrap;
}

.dn-exp-status.done {
  color: var(--success);
  font-weight: 600;
}

.dn-modal-form {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.dn-num-input {
  width: 6.857rem;
  text-align: end;
  font-variant-numeric: tabular-nums;
}

@container (max-width: 300px) {
  .dn-metrics-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .dn-exp-list {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
</style>
