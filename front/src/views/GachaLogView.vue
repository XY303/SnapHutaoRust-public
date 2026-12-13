<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { appState, showToast } from '../stores/appStore.js';
import { api } from '../api/index.js';
import PageHeader from '../components/PageHeader.vue';
import SegmentedControl from '../components/SegmentedControl.vue';
import DataTable from '../components/DataTable.vue';
import ModalDialog from '../components/ModalDialog.vue';
import CachedImg from '../components/CachedImg.vue';

const archives = ref([]);
const selectedUid = ref(appState.activeGameUid || '');
const stats = ref(null);
const items = ref([]);
const tab = ref('overview');
const showRefreshModal = ref(false);
const showRefreshMenu = ref(false);
const refreshMode = ref('sToken');
const pendingFullRefresh = ref(false);
const showUigfModal = ref(false);
const gachaUrl = ref('');
const uigfPath = ref('');
const uigfAction = ref('export');
const refreshing = ref(false);
const refreshProgress = ref(null);
const animatedTotalCount = ref(0);
const animatedPoolTotals = ref({});
const newlyAddedFiveIds = ref(new Set());

const REFRESH_HOVER_DELAY_MS = 2000;
const REFRESH_MENU_CLOSE_DELAY_MS = 220;
let refreshHoverTimer = null;
let refreshMenuCloseTimer = null;

function clearRefreshMenuTimers() {
  if (refreshHoverTimer) {
    clearTimeout(refreshHoverTimer);
    refreshHoverTimer = null;
  }
  if (refreshMenuCloseTimer) {
    clearTimeout(refreshMenuCloseTimer);
    refreshMenuCloseTimer = null;
  }
}

function onRefreshWrapMouseEnter() {
  if (refreshing.value) return;
  if (refreshMenuCloseTimer) {
    clearTimeout(refreshMenuCloseTimer);
    refreshMenuCloseTimer = null;
  }
  if (showRefreshMenu.value || refreshHoverTimer) return;
  refreshHoverTimer = setTimeout(() => {
    refreshHoverTimer = null;
    if (!refreshing.value) {
      showRefreshMenu.value = true;
    }
  }, REFRESH_HOVER_DELAY_MS);
}

function onRefreshWrapMouseLeave() {
  if (refreshHoverTimer) {
    clearTimeout(refreshHoverTimer);
    refreshHoverTimer = null;
  }
  if (!showRefreshMenu.value) return;
  if (refreshMenuCloseTimer) {
    clearTimeout(refreshMenuCloseTimer);
  }
  refreshMenuCloseTimer = setTimeout(() => {
    refreshMenuCloseTimer = null;
    showRefreshMenu.value = false;
  }, REFRESH_MENU_CLOSE_DELAY_MS);
}

const liveHighlights = computed(() => {
  const recent = refreshProgress.value?.recentItems || [];
  const notable = recent.filter((item) => item.rank >= 4);
  return (notable.length > 0 ? notable : recent).slice(0, 5);
});

let countRafId = 0;
let newHighlightTimer = null;
const isDraggingCards = ref(false);
let dragRowEl = null;
let dragStartX = 0;
let dragStartScrollLeft = 0;

const currentPools = computed(() => stats.value?.pools || []);
const totalCount = computed(() => stats.value?.totalCount || 0);

function cancelCountAnimation() {
  if (countRafId) {
    cancelAnimationFrame(countRafId);
    countRafId = 0;
  }
}

function animateCounts(targetTotal, targetPools) {
  cancelCountAnimation();
  const startTotal = animatedTotalCount.value;
  const startPools = { ...animatedPoolTotals.value };
  const targetPoolMap = {};
  for (const pool of targetPools) {
    targetPoolMap[pool.gachaType] = pool.total || 0;
  }

  const unchanged =
    startTotal === targetTotal &&
    targetPools.every((pool) => (startPools[pool.gachaType] ?? 0) === (pool.total || 0));
  if (unchanged) {
    animatedTotalCount.value = targetTotal;
    animatedPoolTotals.value = targetPoolMap;
    return;
  }

  const duration = 360;
  const startTime = performance.now();

  function step(now) {
    const progress = Math.min(1, (now - startTime) / duration);
    const eased = 1 - Math.pow(1 - progress, 3);
    animatedTotalCount.value = Math.round(startTotal + (targetTotal - startTotal) * eased);
    const nextPools = {};
    for (const pool of targetPools) {
      const from = startPools[pool.gachaType] ?? 0;
      const to = pool.total || 0;
      nextPools[pool.gachaType] = Math.round(from + (to - from) * eased);
    }
    animatedPoolTotals.value = nextPools;

    if (progress < 1) {
      countRafId = requestAnimationFrame(step);
    } else {
      countRafId = 0;
    }
  }

  countRafId = requestAnimationFrame(step);
}

function getPoolDisplayTotal(pool) {
  return animatedPoolTotals.value[pool.gachaType] ?? pool.total ?? 0;
}

watch(
  stats,
  (next) => {
    animateCounts(next?.totalCount || 0, next?.pools || []);
  },
  { immediate: true },
);

onUnmounted(() => {
  cancelCountAnimation();
  stopCardsDrag();
  clearRefreshMenuTimers();
  if (newHighlightTimer) {
    clearTimeout(newHighlightTimer);
    newHighlightTimer = null;
  }
});

const filteredRows = computed(() => {
  if (tab.value === 'avatar') return items.value.filter((x) => x.itemType === '角色');
  if (tab.value === 'weapon') return items.value.filter((x) => x.itemType === '武器');
  return items.value;
});

async function loadArchiveData() {
  try {
    archives.value = await api.gachaLog.listArchives();
    if (!selectedUid.value) {
      if (appState.activeGameUid) {
        selectedUid.value = appState.activeGameUid;
        return;
      }
      if (archives.value.length > 0) {
        selectedUid.value = archives.value[0].uid;
        return;
      }
    }
    if (selectedUid.value) {
      stats.value = null;
      items.value = [];
      stats.value = await api.gachaLog.getStatistics(selectedUid.value);
      items.value = await api.gachaLog.listItems(selectedUid.value);
    } else {
      stats.value = null;
      items.value = [];
    }
  } catch (_) {
    stats.value = null;
    items.value = [];
  }
}

onMounted(loadArchiveData);
watch(selectedUid, () => {
  if (!refreshing.value) {
    loadArchiveData();
  }
});
watch(
  () => appState.activeGameUid,
  (uid) => {
    if (uid && !refreshing.value) {
      selectedUid.value = uid;
    }
  },
);

function markNewFiveStars(nextStats, knownFiveIds) {
  if (!nextStats?.pools) return;
  const added = [];
  for (const pool of nextStats.pools) {
    for (const item of pool.fiveStars || []) {
      if (!knownFiveIds.has(item.id)) {
        knownFiveIds.add(item.id);
        added.push(item.id);
      }
    }
  }
  if (added.length > 0) {
    const merged = new Set(newlyAddedFiveIds.value);
    for (const id of added) merged.add(id);
    newlyAddedFiveIds.value = merged;
    if (newHighlightTimer) clearTimeout(newHighlightTimer);
    newHighlightTimer = setTimeout(() => {
      newlyAddedFiveIds.value = new Set();
      newHighlightTimer = null;
    }, 2200);
  }
}

async function runRefreshAttempt(mode, url = null, full = false) {
  refreshProgress.value = null;
  const prevUid = selectedUid.value;
  const knownFiveIds = new Set();
  for (const pool of currentPools.value) {
    for (const item of pool.fiveStars || []) {
      knownFiveIds.add(item.id);
    }
  }
  let trackNewFive = knownFiveIds.size > 0;
  const archive = await api.gachaLog.refresh(
    mode,
    url,
    (progress) => {
      refreshProgress.value = progress;
      if (progress.uid && selectedUid.value !== progress.uid) {
        selectedUid.value = progress.uid;
        trackNewFive = progress.uid === prevUid && knownFiveIds.size > 0;
      }
      if (progress.statistics) {
        if (trackNewFive) {
          markNewFiveStars(progress.statistics, knownFiveIds);
        }
        stats.value = progress.statistics;
      }
    },
    full,
  );
  selectedUid.value = archive.uid;
  await loadArchiveData();
  showToast(`祈愿记录同步完成（UID: ${archive.uid}，共 ${archive.itemCount} 条）`, 'success');
}

async function refreshWithMode(mode, url = null, full = false) {
  if (refreshing.value) return;
  clearRefreshMenuTimers();
  showRefreshMenu.value = false;
  refreshing.value = true;
  try {
    await runRefreshAttempt(mode, url, full);
  } catch (e) {
    showToast(e.message || '获取祈愿记录失败', 'danger');
  } finally {
    refreshing.value = false;
    refreshProgress.value = null;
  }
}

async function runAutoRefresh(full = false) {
  if (refreshing.value) return;
  clearRefreshMenuTimers();
  showRefreshMenu.value = false;
  refreshing.value = true;
  let fallbackToManual = false;
  try {
    try {
      await runRefreshAttempt('sToken', null, full);
      return;
    } catch (_) {
      // SToken 不可用时回退到网页缓存刷新
    }
    try {
      await runRefreshAttempt('webCache', null, full);
      return;
    } catch (_) {
      fallbackToManual = true;
    }
  } finally {
    refreshing.value = false;
    refreshProgress.value = null;
  }
  if (fallbackToManual) {
    refreshMode.value = 'manualUrl';
    pendingFullRefresh.value = full;
    showRefreshModal.value = true;
    showToast('SToken 与网页缓存均不可用，请手动粘贴祈愿记录链接', 'warning');
  }
}

function selectRefreshMethod(mode, full = false) {
  clearRefreshMenuTimers();
  showRefreshMenu.value = false;
  if (mode === 'manualUrl') {
    refreshMode.value = 'manualUrl';
    pendingFullRefresh.value = full;
    showRefreshModal.value = true;
    return;
  }
  refreshWithMode(mode, null, full);
}

async function handleUigfSubmit() {
  if (!uigfPath.value.trim()) {
    showToast('请输入 JSON 文件路径', 'warning');
    return;
  }
  try {
    if (uigfAction.value === 'export') {
      const uids = selectedUid.value ? [selectedUid.value] : archives.value.map((a) => a.uid);
      await api.gachaLog.exportUigf(uids, uigfPath.value.trim());
      showToast('已导出 UIGF v4.0 JSON 文件', 'success');
    } else {
      const imported = await api.gachaLog.importUigf(uigfPath.value.trim());
      if (imported.length > 0) selectedUid.value = imported[0].uid;
      await loadArchiveData();
      showToast(`已导入 ${imported.length} 个祈愿档案`, 'success');
    }
    showUigfModal.value = false;
  } catch (e) {
    showToast(e.message || 'UIGF 操作失败', 'danger');
  }
}

function onCardsPointerMove(e) {
  if (!dragRowEl) return;
  const dx = e.clientX - dragStartX;
  if (!isDraggingCards.value && Math.abs(dx) > 3) {
    isDraggingCards.value = true;
  }
  if (isDraggingCards.value) {
    dragRowEl.scrollLeft = dragStartScrollLeft - dx;
  }
}

function stopCardsDrag() {
  window.removeEventListener('pointermove', onCardsPointerMove);
  window.removeEventListener('pointerup', stopCardsDrag);
  window.removeEventListener('pointercancel', stopCardsDrag);
  dragRowEl = null;
  isDraggingCards.value = false;
}

function handleCardsPointerDown(e) {
  if (e.button !== 0) return;
  const row = e.currentTarget;
  if (!row || row.scrollWidth <= row.clientWidth) return;
  stopCardsDrag();
  dragRowEl = row;
  dragStartX = e.clientX;
  dragStartScrollLeft = row.scrollLeft;
  window.addEventListener('pointermove', onCardsPointerMove);
  window.addEventListener('pointerup', stopCardsDrag);
  window.addEventListener('pointercancel', stopCardsDrag);
}
</script>

<template>
  <div class="page-container gacha-page">
    <PageHeader
      icon="/assets/navigation/GachaLog.png"
      title="祈愿记录"
      :subtitle="`档案 UID：${selectedUid || '暂无'} · 共计 ${animatedTotalCount} 抽`"
    >
      <template #actions>
        <select v-if="archives.length || selectedUid" v-model="selectedUid" class="select">
          <option
            v-if="selectedUid && !archives.some((a) => a.uid === selectedUid)"
            :value="selectedUid"
          >
            {{ selectedUid }} (0 抽)
          </option>
          <option v-for="a in archives" :key="a.uid" :value="a.uid">{{ a.uid }} ({{ a.itemCount }} 抽)</option>
        </select>
        <div
          class="gacha-refresh-wrap"
          @mouseenter="onRefreshWrapMouseEnter"
          @mouseleave="onRefreshWrapMouseLeave"
        >
          <button
            type="button"
            class="btn btn-primary"
            :disabled="refreshing"
            @click="runAutoRefresh(false)"
            @contextmenu.prevent="runAutoRefresh(true)"
          >
            <svg
              viewBox="0 0 24 24"
              width="14"
              height="14"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              :class="['gacha-refresh-icon', { 'anim-spin': refreshing }]"
              aria-hidden="true"
            >
              <path d="M21 12a9 9 0 1 1-2.64-6.36" />
              <polyline points="21 3 21 9 15 9" />
            </svg>
            <span>{{ refreshing ? '刷新中...' : '刷新祈愿' }}</span>
          </button>

          <Transition name="gacha-menu-fade">
            <div v-if="showRefreshMenu && !refreshing" class="gacha-refresh-menu" role="menu">
              <button type="button" class="gacha-refresh-menu-item" role="menuitem" @click="selectRefreshMethod('sToken')">
                SToken 刷新
              </button>
              <button type="button" class="gacha-refresh-menu-item" role="menuitem" @click="selectRefreshMethod('webCache')">
                网页缓存刷新
              </button>
              <button type="button" class="gacha-refresh-menu-item" role="menuitem" @click="selectRefreshMethod('manualUrl')">
                手填链接刷新
              </button>
            </div>
          </Transition>
        </div>
        <button type="button" class="btn" @click="showUigfModal = true">导入 / 导出</button>
      </template>
    </PageHeader>

    <div :class="['gacha-refresh-bar', { active: refreshing }]" aria-hidden="true">
      <div class="gacha-refresh-bar-fill" />
    </div>

    <div v-if="refreshing" class="gacha-live-strip" role="status">
      <span class="gacha-live-text">
        <template v-if="refreshProgress">
          正在同步：<strong>{{ refreshProgress.poolName }}</strong>
          <template v-if="refreshProgress.page > 0"> · 第 {{ refreshProgress.page }} 页</template>
          · 已抓取 {{ refreshProgress.fetchedCount }} 条
        </template>
        <template v-else>正在连接祈愿记录接口...</template>
      </span>
      <div v-if="liveHighlights.length" class="gacha-live-pills">
        <span
          v-for="item in liveHighlights"
          :key="item.id"
          :class="['badge', item.rank === 5 ? 'badge-5' : item.rank === 4 ? 'badge-4' : '']"
        >
          {{ item.name }}
        </span>
      </div>
    </div>

    <SegmentedControl
      v-model="tab"
      :options="[
        { value: 'overview', label: '概览' },
        { value: 'history', label: '历史记录' },
        { value: 'avatar', label: '角色统计' },
        { value: 'weapon', label: '武器统计' },
      ]"
    />

    <div
      v-if="tab === 'overview'"
      :class="['gacha-cards-row', 'stagger-grid', { 'is-dragging': isDraggingCards }]"
      @pointerdown="handleCardsPointerDown"
    >
      <section
        v-for="p in currentPools"
        :key="p.gachaType"
        :class="[
          'card',
          'gacha-pool-card',
          {
            'shimmer-loading':
              refreshing && (!refreshProgress || refreshProgress.gachaType === p.gachaType),
            'is-active-pool': refreshing && refreshProgress?.gachaType === p.gachaType,
          },
        ]"
      >
        <div class="gacha-pool-head">
          <strong>{{ p.name }}</strong>
          <small v-if="p.dateRange" style="color: var(--text-muted)">{{ p.dateRange }}</small>
        </div>

        <div style="display: flex; align-items: baseline; gap: 6px">
          <span class="gacha-pool-total">{{ getPoolDisplayTotal(p) }}</span>
          <small style="color: var(--text-secondary)">抽</small>
        </div>

        <div class="gacha-pity-pair">
          <div class="pity-pill five">
            <div
              class="pity-pill-bar"
              :style="{ width: `${Math.min(100, (p.pity5 / p.maxPity) * 100)}%` }"
            />
            <span>距上次五星</span>
            <span>{{ p.pity5 }}/{{ p.maxPity }}</span>
          </div>
          <div class="pity-pill four">
            <div
              class="pity-pill-bar"
              :style="{ width: `${Math.min(100, (p.pity4 / 10) * 100)}%` }"
            />
            <span>距上次四星</span>
            <span>{{ p.pity4 }}</span>
          </div>
        </div>

        <!-- 总抽数与平均出金左右排布（单行） -->
        <div class="gacha-stat-pair">
          <div class="inset gacha-stat-box">
            <small>总抽数</small>
            <strong>{{ getPoolDisplayTotal(p) }} 抽</strong>
          </div>
          <div class="inset gacha-stat-box">
            <small>平均出金</small>
            <strong>{{ p.avg5 ? `${p.avg5} 抽` : '--' }}</strong>
          </div>
        </div>

        <!-- 金色品质角色/物品与抽数列表 -->
        <div v-if="p.fiveStars?.length" class="gacha-five-list">
          <div
            v-for="item in p.fiveStars"
            :key="item.id"
            :class="['gacha-five-row', { 'is-new': newlyAddedFiveIds.has(item.id) }]"
          >
            <div
              :class="['gacha-five-bar', item.pity <= 45 ? 'low' : item.pity <= 72 ? 'mid' : 'high']"
              :style="{ width: `${Math.min(100, Math.max(12, (item.pity / p.maxPity) * 100))}%` }"
            />
            <CachedImg
              v-if="item.icon"
              :src="item.icon"
              :alt="item.name"
              :placeholder="(item.name || '?').slice(0, 1)"
              class="gacha-five-avatar"
              loading="lazy"
            />
            <span v-else class="gacha-five-avatar">{{ (item.name || '?').slice(0, 1) }}</span>
            <span class="gacha-five-name" :title="item.time">{{ item.name }}</span>
            <span class="gacha-five-pity">{{ item.pity }}</span>
          </div>
        </div>
        <div v-else class="inset" style="padding: 12px; text-align: center; color: var(--text-muted); font-size: 12px">
          暂无五星记录
        </div>
      </section>
    </div>

    <div v-else class="gacha-table-wrap">
      <DataTable
        :columns="[
          { key: 'time', label: '祈愿时间' },
          { key: 'name', label: '名称' },
          { key: 'itemType', label: '类型' },
          { key: 'poolName', label: '卡池' },
          { key: 'pity', label: '保底抽数' },
        ]"
        :rows="filteredRows"
      >
        <template #cell-name="{ row }">
          <span :class="['badge', row.rank === 5 ? 'badge-5' : row.rank === 4 ? 'badge-4' : '']">{{ row.rank }}★ {{ row.name }}</span>
        </template>
      </DataTable>
    </div>

    <ModalDialog v-model="showRefreshModal" title="刷新祈愿记录">
      <div style="display: flex; flex-direction: column; gap: 12px">
        <SegmentedControl
          v-model="refreshMode"
          :options="[
            { value: 'sToken', label: 'SToken' },
            { value: 'webCache', label: '网页缓存' },
            { value: 'manualUrl', label: '链接输入' },
          ]"
        />
        <p style="font-size: 12px; color: var(--text-secondary)">
          <template v-if="refreshMode === 'webCache'">自动读取本地游戏网页缓存中的祈愿记录链接。</template>
          <template v-else-if="refreshMode === 'sToken'">使用当前已登录账号的 SToken 自动获取祈愿记录。</template>
          <template v-else>手动粘贴包含 authkey 的祈愿记录 URL。</template>
        </p>
        <input
          v-if="refreshMode === 'manualUrl'"
          v-model="gachaUrl"
          type="text"
          class="input"
          placeholder="粘贴包含 authkey 的祈愿记录 URL..."
        />
      </div>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button
          type="button"
          class="btn btn-primary"
          :disabled="refreshing"
          @click="refreshWithMode(refreshMode, refreshMode === 'manualUrl' ? gachaUrl : null, pendingFullRefresh); close()"
        >
          开始刷新
        </button>
      </template>
    </ModalDialog>

    <ModalDialog v-model="showUigfModal" title="UIGF 导入 / 导出">
      <div style="display: flex; flex-direction: column; gap: 12px">
        <SegmentedControl
          v-model="uigfAction"
          :options="[
            { value: 'export', label: '导出 UIGF v4.0' },
            { value: 'import', label: '导入 UIGF JSON' },
          ]"
        />
        <input v-model="uigfPath" type="text" class="input" placeholder="输入文件路径，例如 D:\uigf_v4.json" />
      </div>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button type="button" class="btn btn-primary" @click="handleUigfSubmit">
          {{ uigfAction === 'export' ? '导出' : '导入' }}
        </button>
      </template>
    </ModalDialog>
  </div>
</template>

<style scoped>
.gacha-refresh-icon {
  flex-shrink: 0;
}

.gacha-refresh-bar {
  position: relative;
  height: 2px;
  margin: -10px 0 -6px;
  border-radius: var(--radius-pill);
  background: var(--bg-inset);
  overflow: hidden;
  opacity: 0;
  transition: opacity var(--dur-normal) var(--ease-out);
  pointer-events: none;
}

.gacha-refresh-bar.active {
  opacity: 1;
}

.gacha-refresh-bar-fill {
  height: 100%;
  width: 32%;
  border-radius: var(--radius-pill);
  background: linear-gradient(90deg, transparent, var(--accent), #9de4ff, transparent);
  animation: gacha-bar-slide 1.15s ease-in-out infinite;
}

.gacha-pool-card {
  position: relative;
  transition: border-color var(--dur-normal) var(--ease-out), box-shadow var(--dur-normal) var(--ease-out);
}

.gacha-pool-card.is-active-pool {
  border-color: var(--accent-border);
  box-shadow: 0 0 0 1px var(--accent-soft);
}

.gacha-live-strip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 24px;
  margin-top: -4px;
  font-size: 12px;
  color: var(--text-secondary);
}

.gacha-live-text strong {
  color: var(--text-primary);
  font-weight: 600;
}

.gacha-live-pills {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  flex-shrink: 0;
}

.gacha-pool-card.is-refreshing::after {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(
    110deg,
    transparent 30%,
    rgba(105, 201, 241, 0.08) 50%,
    transparent 70%
  );
  background-size: 200% 100%;
  animation: shimmer 1.4s ease-in-out infinite;
  pointer-events: none;
  z-index: 2;
}

.gacha-pool-total {
  font-variant-numeric: tabular-nums;
}

.gacha-refresh-wrap {
  position: relative;
  display: inline-flex;
}

.gacha-refresh-menu {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  min-width: 148px;
  padding: 6px;
  border-radius: var(--radius-md);
  background: var(--bg-sidebar-expanded, var(--bg-card));
  border: 1px solid var(--border-strong);
  box-shadow: var(--shadow-lg);
  backdrop-filter: blur(20px) saturate(140%);
  -webkit-backdrop-filter: blur(20px) saturate(140%);
  display: flex;
  flex-direction: column;
  gap: 2px;
  z-index: 40;
  transform-origin: top right;
}

.gacha-refresh-menu-item {
  width: 100%;
  padding: 7px 10px;
  border: 0;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text-primary);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
  transition: background var(--dur-fast) var(--ease-out);
}

.gacha-refresh-menu-item:hover {
  background: var(--sidebar-item-hover-bg, rgba(255, 255, 255, 0.08));
}

.gacha-menu-fade-enter-active {
  transition:
    opacity 240ms cubic-bezier(0.22, 1, 0.36, 1),
    transform 240ms cubic-bezier(0.22, 1, 0.36, 1);
}

.gacha-menu-fade-leave-active {
  transition:
    opacity 160ms var(--ease-out),
    transform 160ms var(--ease-out);
}

.gacha-menu-fade-enter-from,
.gacha-menu-fade-leave-to {
  opacity: 0;
  transform: translateY(-8px) scale(0.92);
}

.pity-pill-bar,
.gacha-five-bar {
  transition: width 420ms var(--ease-out);
}

.gacha-five-row.is-new {
  animation: gacha-new-five 2s var(--ease-out);
}

@keyframes gacha-bar-slide {
  0% {
    transform: translateX(-120%);
  }
  100% {
    transform: translateX(360%);
  }
}

@keyframes gacha-new-five {
  0% {
    opacity: 0;
    transform: translateY(-6px);
    box-shadow: 0 0 0 1px var(--rarity-5), 0 0 14px rgba(217, 155, 82, 0.45);
  }
  20% {
    opacity: 1;
    transform: translateY(0);
    box-shadow: 0 0 0 1px var(--rarity-5), 0 0 14px rgba(217, 155, 82, 0.45);
  }
  100% {
    opacity: 1;
    transform: translateY(0);
    box-shadow: 0 0 0 0 transparent;
  }
}
</style>
