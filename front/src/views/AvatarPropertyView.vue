<script setup>
import { ref, computed, watch, onMounted, onActivated } from 'vue';
import {
  appState,
  showToast,
  formatRegionName,
  openUserDialog,
  syncAccountsFromBackend,
} from '../stores/appStore.js';
import { api } from '../api/index.js';
import PageHeader from '../components/PageHeader.vue';
import SegmentedControl from '../components/SegmentedControl.vue';
import SearchBox from '../components/SearchBox.vue';
import CachedImg from '../components/CachedImg.vue';
import AppIcon from '../components/AppIcon.vue';
import { resolveCachedImage } from '../utils/imageCache.js';
import {
  getElementMeta,
  getPositionName,
  summarizeArtifactSets,
  formatScore,
  formatRefreshedAt,
  isSubPropertyHighlighted,
  filterAvatars,
  getAvailableElements,
  getRarityClass,
} from './avatarPropertyHelpers.js';

const activeUid = computed(() => appState.activeGameUid || appState.gameAccounts[0]?.uid || '');
const activeAcc = computed(
  () => appState.gameAccounts.find((a) => a.uid === activeUid.value) || null,
);

const avatars = ref([]);
const selectedId = ref(null);
const detail = ref(null);
const detailTab = ref('stats');

const searchQuery = ref('');
const elementFilter = ref('all');

const loadingList = ref(false);
const refreshing = ref(false);
const loadingDetail = ref(false);
const detailError = ref('');

const detailCache = new Map();
let listSeq = 0;
let detailSeq = 0;

const availableElements = computed(() => getAvailableElements(avatars.value));
const filteredAvatars = computed(() =>
  filterAvatars(avatars.value, {
    query: searchQuery.value,
    element: elementFilter.value,
  }),
);

const activeFilterSummary = computed(() => {
  const parts = [];
  if (elementFilter.value !== 'all') {
    parts.push(`${getElementMeta(elementFilter.value).label}元素`);
  }
  const q = searchQuery.value.trim();
  if (q) {
    parts.push(`「${q}」`);
  }
  return parts.join(' · ');
});

const selectedSummary = computed(() => {
  if (detail.value?.summary && detail.value.summary.id === selectedId.value) {
    return detail.value.summary;
  }
  return avatars.value.find((a) => a.id === selectedId.value) || null;
});

const activeHeroElement = computed(() =>
  selectedSummary.value ? getElementMeta(selectedSummary.value.element) : null,
);

const artifactSets = computed(() => summarizeArtifactSets(detail.value?.reliquaries));
const refreshedLabel = computed(() => formatRefreshedAt(detail.value?.refreshedAt));

const standingImageUrl = computed(() => {
  const raw = detail.value?.image || detail.value?.summary?.image || '';
  return typeof raw === 'string' ? raw.trim() : '';
});

const resolvedArtSrc = ref('');
const artLoaded = ref(false);
const artFailed = ref(false);
let artSeq = 0;

watch(
  standingImageUrl,
  async (url) => {
    const current = ++artSeq;
    artLoaded.value = false;
    artFailed.value = false;
    if (!url) {
      resolvedArtSrc.value = '';
      return;
    }
    if (!/^https?:\/\//i.test(url)) {
      resolvedArtSrc.value = url;
      return;
    }
    const cached = await resolveCachedImage(url);
    if (current === artSeq) {
      resolvedArtSrc.value = cached;
    }
  },
  { immediate: true },
);

const hasStandingArt = computed(() => Boolean(resolvedArtSrc.value) && !artFailed.value);

const headerSubtitle = computed(() => {
  if (!activeAcc.value) {
    return '未登录账号，请先选择或添加米哈游 / HoYoLAB 账号';
  }
  const regionLabel = activeAcc.value.server || formatRegionName(activeAcc.value.region);
  const base = `当前账号：${activeAcc.value.name} (${activeAcc.value.uid} · ${regionLabel})`;
  return avatars.value.length > 0 ? `${base} · 共 ${avatars.value.length} 名角色` : base;
});

function clearUidDetailCache(uid) {
  const prefix = `${uid}:`;
  for (const key of detailCache.keys()) {
    if (key.startsWith(prefix)) {
      detailCache.delete(key);
    }
  }
}

async function loadDetail(uid, avatarId, { force = false } = {}) {
  if (!uid || avatarId == null) {
    detail.value = null;
    detailError.value = '';
    loadingDetail.value = false;
    return;
  }

  const cacheKey = `${uid}:${avatarId}`;
  if (!force && detailCache.has(cacheKey)) {
    detail.value = detailCache.get(cacheKey);
    detailError.value = '';
    loadingDetail.value = false;
    return;
  }

  const seq = ++detailSeq;
  loadingDetail.value = true;
  detailError.value = '';
  try {
    const res = await api.avatarProperty.getDetail(uid, avatarId);
    if (seq !== detailSeq || activeUid.value !== uid || selectedId.value !== avatarId) return;
    detailCache.set(cacheKey, res);
    detail.value = res;
  } catch (e) {
    if (seq !== detailSeq || activeUid.value !== uid || selectedId.value !== avatarId) return;
    detail.value = null;
    detailError.value = e.message || '加载角色详情失败，请点击重试';
  } finally {
    if (seq === detailSeq) {
      loadingDetail.value = false;
    }
  }
}

async function loadRoster(uid, { preserveSelection = true } = {}) {
  const seq = ++listSeq;
  if (!uid) {
    avatars.value = [];
    selectedId.value = null;
    detail.value = null;
    detailError.value = '';
    loadingList.value = false;
    return;
  }

  loadingList.value = true;
  try {
    const list = await api.avatarProperty.list(uid);
    if (seq !== listSeq || activeUid.value !== uid) return;
    const nextList = Array.isArray(list) ? list : [];
    avatars.value = nextList;

    if (nextList.length === 0) {
      selectedId.value = null;
      detail.value = null;
      detailError.value = '';
      return;
    }

    const keepCurrent = preserveSelection && nextList.some((a) => a.id === selectedId.value);
    const nextId = keepCurrent ? selectedId.value : nextList[0].id;
    selectedId.value = nextId;
    await loadDetail(uid, nextId);
  } catch (e) {
    if (seq !== listSeq || activeUid.value !== uid) return;
    showToast(e.message || '读取本地角色缓存失败', 'danger');
  } finally {
    if (seq === listSeq) {
      loadingList.value = false;
    }
  }
}

async function initPage() {
  const beforeUid = activeUid.value;
  await syncAccountsFromBackend();
  const currentUid = activeUid.value;
  if (currentUid === beforeUid) {
    await loadRoster(currentUid, { preserveSelection: true });
  }
}

onMounted(initPage);
onActivated(initPage);

watch(activeUid, (newUid, oldUid) => {
  if (newUid === oldUid) return;
  detail.value = null;
  detailError.value = '';
  elementFilter.value = 'all';
  searchQuery.value = '';
  if (!newUid) {
    avatars.value = [];
    selectedId.value = null;
    return;
  }
  loadRoster(newUid, { preserveSelection: false });
});

async function onSwitchUid(uid) {
  if (!uid || uid === appState.activeGameUid) return;
  try {
    await api.account.setActiveGameAccount(uid);
    appState.activeGameUid = uid;
    showToast(`已切换角色账号：${uid}`, 'success');
  } catch (e) {
    showToast(e.message || '切换账号失败', 'danger');
  }
}

async function refreshRoster() {
  const targetUid = activeUid.value;
  if (!targetUid) {
    showToast('请先登录并选择游戏账号', 'info');
    return;
  }
  if (refreshing.value) return;

  refreshing.value = true;
  try {
    const list = await api.avatarProperty.refresh(targetUid);
    clearUidDetailCache(targetUid);
    const nextList = Array.isArray(list) ? list : [];

    if (activeUid.value === targetUid) {
      avatars.value = nextList;
      if (nextList.length > 0) {
        const keepCurrent = nextList.some((a) => a.id === selectedId.value);
        const nextId = keepCurrent ? selectedId.value : nextList[0].id;
        selectedId.value = nextId;
        await loadDetail(targetUid, nextId, { force: true });
      } else {
        selectedId.value = null;
        detail.value = null;
        detailError.value = '';
      }
    }
    showToast(`已同步 ${nextList.length} 名角色数据`, 'success');
  } catch (e) {
    showToast(e.message || '刷新角色数据失败', 'danger');
  } finally {
    refreshing.value = false;
  }
}

function selectAvatar(avatarId) {
  if (avatarId === selectedId.value && detail.value && !detailError.value) return;
  selectedId.value = avatarId;
  loadDetail(activeUid.value, avatarId);
}

function clearFilters() {
  searchQuery.value = '';
  elementFilter.value = 'all';
}
</script>

<template>
  <div class="page-container ap-page">
    <PageHeader
      icon="/assets/navigation/AvatarProperty.png"
      title="我的角色"
      :subtitle="headerSubtitle"
    >
      <template #actions>
        <select
          v-if="appState.gameAccounts.length"
          :value="activeUid"
          class="select"
          aria-label="选择游戏账号"
          :disabled="refreshing"
          @change="onSwitchUid($event.target.value)"
        >
          <option v-for="acc in appState.gameAccounts" :key="acc.uid" :value="acc.uid">
            {{ acc.name }} ({{ acc.uid }} · {{ acc.server || formatRegionName(acc.region) }})
          </option>
        </select>
        <button type="button" class="btn" @click="openUserDialog($event)">管理账号</button>
        <button
          type="button"
          class="btn btn-primary has-leading-icon"
          :disabled="!activeUid || refreshing"
          @click="refreshRoster"
        >
          <AppIcon name="refresh" :size="14" :stroke-width="2" :class="{ 'anim-spin': refreshing }" />
          <span>{{ refreshing ? '刷新中…' : '刷新角色数据' }}</span>
        </button>
      </template>
    </PageHeader>

    <section v-if="!activeUid" class="card empty-state ap-empty-state">
      <AppIcon name="inbox" :size="32" :stroke-width="1.5" class="empty-state-icon" />
      <strong>尚未登录游戏账号</strong>
      <small>请先登录米哈游 / HoYoLAB 账号并绑定游戏角色，再同步角色面板与圣遗物评分。</small>
      <button type="button" class="btn btn-primary" @click="openUserDialog($event)">登录账号</button>
    </section>

    <section v-else-if="!loadingList && avatars.length === 0" class="card empty-state ap-empty-state">
      <img src="/assets/navigation/AvatarProperty.png" width="52" height="52" alt="" />
      <strong>暂无本地角色缓存</strong>
      <small>从米游社 / HoYoLAB 战绩同步当前账号的角色属性、武器、天赋与圣遗物评分。</small>
      <button
        type="button"
        class="btn btn-primary has-leading-icon"
        :disabled="refreshing"
        @click="refreshRoster"
      >
        <AppIcon name="refresh" :size="14" :stroke-width="2" :class="{ 'anim-spin': refreshing }" />
        <span>{{ refreshing ? '正在同步…' : '立即同步角色' }}</span>
      </button>
    </section>

    <div v-else class="split-layout ap-layout">
      <!-- 左侧角色列表 -->
      <aside :class="['card', 'ap-roster-card', { 'shimmer-loading': refreshing || loadingList }]">
        <div class="ap-roster-controls">
          <SearchBox
            v-model="searchQuery"
            placeholder="搜索角色（如：胡桃）"
            aria-label="搜索角色名称"
          />

          <div
            v-if="availableElements.length > 2"
            class="ap-element-filters"
            role="group"
            aria-label="按元素筛选"
          >
            <button
              v-for="opt in availableElements"
              :key="opt.value"
              type="button"
              :class="['chip', 'ap-filter-chip', { active: elementFilter === opt.value }]"
              :aria-pressed="elementFilter === opt.value"
              @click="elementFilter = opt.value"
            >
              <span
                v-if="opt.colorVar"
                class="ap-elem-dot"
                :style="{ backgroundColor: opt.colorVar }"
                aria-hidden="true"
              />
              <span>{{ opt.label }}</span>
            </button>
          </div>
        </div>

        <div v-if="filteredAvatars.length === 0" class="ap-filter-empty" role="status">
          <small>{{ activeFilterSummary ? `未找到匹配 ${activeFilterSummary} 的角色` : '未找到符合条件的角色' }}</small>
          <button type="button" class="btn btn-sm" @click="clearFilters">清除筛选</button>
        </div>

        <div
          v-else
          class="roster-list ap-roster-scroll"
          role="region"
          aria-label="角色列表"
        >
          <button
            v-for="r in filteredAvatars"
            :key="r.id"
            type="button"
            :class="['roster-item', 'ap-roster-item', { active: r.id === selectedId }]"
            :aria-current="r.id === selectedId ? 'true' : undefined"
            @click="selectAvatar(r.id)"
          >
            <CachedImg
              :src="r.icon"
              :alt="r.name"
              :placeholder="(r.name || '?').slice(0, 1)"
              :class="[
                'ap-roster-avatar',
                'content-image',
                getRarityClass(r.rarity),
              ]"
            />
            <div class="ap-roster-info">
              <div class="ap-roster-top">
                <strong class="ap-roster-name" :title="r.name">{{ r.name }}</strong>
                <span class="ap-roster-cons">{{ r.constellation }}命</span>
              </div>
              <small class="ap-roster-sub">
                <span
                  class="ap-elem-dot"
                  :style="{ backgroundColor: getElementMeta(r.element).colorVar }"
                  aria-hidden="true"
                />
                <span>Lv.{{ r.level }} · {{ getElementMeta(r.element).label }}元素 · 好感 {{ r.fetter }}</span>
              </small>
            </div>
          </button>
        </div>
      </aside>

      <!-- 右侧角色详情 -->
      <section
        :class="['card', 'ap-detail-card', { 'shimmer-loading': refreshing || loadingDetail }]"
        :aria-busy="refreshing || loadingDetail"
      >
        <div v-if="hasStandingArt" class="ap-ambient-art" aria-hidden="true">
          <img
            :src="resolvedArtSrc"
            alt=""
            :class="['ap-ambient-art-img', { loaded: artLoaded }]"
            @load="artLoaded = true"
            @error="artFailed = true"
          />
        </div>

        <header v-if="selectedSummary" class="ap-hero-head">
          <div class="ap-hero-main">
            <CachedImg
              :src="selectedSummary.icon"
              :alt="selectedSummary.name"
              :placeholder="(selectedSummary.name || '?').slice(0, 1)"
              :class="[
                'ap-hero-avatar',
                'content-image',
                getRarityClass(selectedSummary.rarity),
              ]"
            />
            <div class="ap-hero-meta">
              <div class="ap-hero-title-row">
                <h2 class="page-header-title ap-hero-name">{{ selectedSummary.name }}</h2>
                <span :class="['badge', selectedSummary.rarity >= 5 ? 'badge-5' : 'badge-4']">
                  {{ selectedSummary.rarity }}★
                </span>
                <span v-if="activeHeroElement" class="badge ap-elem-badge">
                  <span
                    class="ap-elem-dot"
                    :style="{ backgroundColor: activeHeroElement.colorVar }"
                    aria-hidden="true"
                  />
                  <span>{{ activeHeroElement.label }}元素</span>
                </span>
              </div>
              <div class="ap-hero-sub">
                <span>Lv.{{ selectedSummary.level }}</span>
                <span aria-hidden="true">·</span>
                <span>{{ selectedSummary.constellation }} 命</span>
                <span aria-hidden="true">·</span>
                <span>好感 {{ selectedSummary.fetter }}</span>
                <template v-if="refreshedLabel">
                  <span aria-hidden="true">·</span>
                  <span>{{ refreshedLabel }} 更新</span>
                </template>
              </div>
            </div>
          </div>

          <SegmentedControl
            v-model="detailTab"
            :options="[
              { value: 'stats', label: '面板属性' },
              { value: 'artifacts', label: '圣遗物评分' },
            ]"
          />
        </header>

        <div v-if="detailError" class="inset ap-error-box" role="alert">
          <div class="ap-error-text">
            <AppIcon name="alert-circle" :size="16" :stroke-width="2" />
            <span>{{ detailError }}</span>
          </div>
          <button
            type="button"
            class="btn btn-sm"
            @click="loadDetail(activeUid, selectedId, { force: true })"
          >
            重试加载
          </button>
        </div>

        <div v-else-if="detail" class="ap-detail-body">
          <!-- 面板属性页签 -->
          <div v-if="detailTab === 'stats'" class="ap-stats-body">
            <div class="ap-equip-grid">
              <!-- 武器 -->
              <div class="inset ap-subcard">
                <small class="ap-section-label">装备武器</small>
                <div v-if="detail.weapon" class="ap-weapon-row">
                  <CachedImg
                    :src="detail.weapon.icon"
                    :alt="detail.weapon.name"
                    :placeholder="(detail.weapon.name || '武').slice(0, 1)"
                    class="ap-weapon-icon content-image"
                  />
                  <div class="ap-weapon-info">
                    <strong class="ap-weapon-name" :title="detail.weapon.name">{{ detail.weapon.name }}</strong>
                    <div class="ap-weapon-meta">
                      <span>Lv.{{ detail.weapon.level }}</span>
                      <span class="badge badge-accent">精炼 {{ detail.weapon.refinement }} 阶</span>
                    </div>
                  </div>
                </div>
                <small v-else class="ap-muted-note">未装备武器</small>
              </div>

              <!-- 战斗天赋 -->
              <div class="inset ap-subcard">
                <small class="ap-section-label">战斗天赋</small>
                <div v-if="detail.skills?.length" class="ap-skills-row">
                  <div
                    v-for="(skill, idx) in detail.skills"
                    :key="skill.id || idx"
                    class="ap-skill-item"
                    :title="skill.name"
                  >
                    <CachedImg
                      :src="skill.icon"
                      :alt="skill.name"
                      :placeholder="String(idx + 1)"
                      class="ap-skill-icon content-image"
                    />
                    <span class="ap-skill-name" :title="skill.name">{{ skill.name || `天赋 ${idx + 1}` }}</span>
                    <strong class="ap-skill-lv">Lv.{{ skill.level }}</strong>
                  </div>
                </div>
                <small v-else class="ap-muted-note">暂无天赋数据</small>
              </div>
            </div>

            <div v-if="detail.properties?.length" class="ap-prop-grid">
              <div
                v-for="prop in detail.properties"
                :key="prop.name"
                class="inset ap-prop-item"
              >
                <small class="ap-prop-name" :title="prop.name">{{ prop.name }}</small>
                <strong class="ap-prop-val">{{ prop.value }}</strong>
              </div>
            </div>
            <div v-else class="inset ap-empty-inline">暂无面板属性数据</div>
          </div>

          <!-- 圣遗物评分页签（3x2 便当格） -->
          <div v-else class="ap-artifacts-body">
            <div v-if="detail.reliquaries?.length" class="ap-relic-bento">
              <!-- Tile 1：评分概览与套装 -->
              <div class="inset ap-relic-summary-tile">
                <div class="ap-summary-score-block">
                  <small class="ap-section-label">圣遗物总评分</small>
                  <div class="ap-summary-score-row">
                    <strong class="ap-total-score-num">
                      {{ formatScore(detail.totalScore) || '--' }}
                    </strong>
                    <span v-if="formatScore(detail.totalScore)" class="ap-total-score-unit">分</span>
                  </div>
                </div>

                <div class="ap-summary-group">
                  <small class="ap-section-label">生效套装</small>
                  <div class="ap-set-badges">
                    <template v-if="artifactSets.length">
                      <span
                        v-for="s in artifactSets"
                        :key="s.name"
                        class="badge badge-accent"
                        :title="`${s.name} ${s.count}件套`"
                      >
                        {{ s.name }} ×{{ s.count }}
                      </span>
                    </template>
                    <span v-else class="badge">散件搭配</span>
                  </div>
                </div>

                <div class="ap-summary-group">
                  <small class="ap-section-label">推荐计分副词条</small>
                  <div v-if="detail.recommendedSubProperties?.length" class="ap-rec-props">
                    <span
                      v-for="rec in detail.recommendedSubProperties"
                      :key="rec"
                      class="ap-rec-chip"
                    >
                      {{ rec }}
                    </span>
                  </div>
                  <small v-else class="ap-muted-note">
                    官方未返回推荐副词条，暂无法计算评分
                  </small>
                </div>
              </div>

              <!-- Tiles 2~6：5 件圣遗物 -->
              <div
                v-for="relic in detail.reliquaries"
                :key="relic.id || relic.position"
                class="inset ap-relic-card"
              >
                <div class="ap-relic-head">
                  <CachedImg
                    :src="relic.icon"
                    :alt="relic.name"
                    :placeholder="getPositionName(relic.position, relic.positionName).slice(0, 1)"
                    :class="[
                      'ap-relic-icon',
                      'content-image',
                      getRarityClass(relic.rarity),
                    ]"
                  />
                  <div class="ap-relic-title-wrap">
                    <div class="ap-relic-title-row">
                      <strong class="ap-relic-name" :title="relic.name">{{ relic.name }}</strong>
                      <span
                        v-if="formatScore(relic.score)"
                        class="badge badge-5 ap-relic-score"
                      >
                        {{ formatScore(relic.score) }} 分
                      </span>
                    </div>
                    <div class="ap-relic-meta">
                      <span class="badge ap-pos-badge">{{ getPositionName(relic.position, relic.positionName) }}</span>
                      <span>+{{ relic.level }}</span>
                      <span>{{ relic.rarity }}★</span>
                      <span v-if="relic.setName" class="ap-relic-set" :title="relic.setName">
                        · {{ relic.setName }}
                      </span>
                    </div>
                  </div>
                </div>

                <div class="ap-relic-main">
                  <span class="ap-relic-main-name" :title="relic.mainProperty?.name">{{ relic.mainProperty?.name }}</span>
                  <strong class="ap-relic-main-val">{{ relic.mainProperty?.value }}</strong>
                </div>

                <div v-if="relic.subProperties?.length" class="ap-relic-subs">
                  <div
                    v-for="(sub, idx) in relic.subProperties"
                    :key="`${sub.name}-${idx}`"
                    :class="[
                      'ap-relic-sub-row',
                      {
                        'is-highlighted': isSubPropertyHighlighted(
                          sub.name,
                          detail.recommendedSubProperties,
                          detail.summary.id,
                        ),
                      },
                    ]"
                    :title="isSubPropertyHighlighted(sub.name, detail.recommendedSubProperties, detail.summary.id) ? `${sub.name}（计分有效词条）` : sub.name"
                  >
                    <span class="ap-relic-sub-label">
                      <span
                        v-if="isSubPropertyHighlighted(sub.name, detail.recommendedSubProperties, detail.summary.id)"
                        class="ap-sub-dot"
                        aria-hidden="true"
                      />
                      <span class="ap-relic-sub-name">{{ sub.name }}</span>
                    </span>
                    <strong class="ap-relic-sub-val">{{ sub.value }}</strong>
                  </div>
                </div>
              </div>
            </div>
            <div v-else class="inset ap-empty-inline">暂未装备圣遗物</div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.ap-page {
  height: 100%;
  min-height: 0;
  overflow: hidden;
  gap: 12px;
}

.ap-empty-state {
  flex: 1;
  min-height: 0;
  justify-content: center;
}

.ap-layout {
  flex: 1;
  min-height: 0;
  grid-template-columns: 276px minmax(0, 1fr);
  grid-template-rows: minmax(0, 100%);
  gap: 14px;
  align-items: stretch;
}

.ap-roster-card {
  height: 100%;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}

.ap-roster-controls {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ap-element-filters {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}

.ap-filter-chip {
  height: 24px;
  padding-block: 0;
  padding-inline: 9px;
  font-size: 11px;
}

.ap-filter-chip:focus-visible,
.ap-roster-item:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.ap-elem-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}

.ap-roster-scroll {
  flex: 1;
  min-height: 0;
  max-height: none;
  padding-inline-end: 2px;
  overscroll-behavior: contain;
}

.ap-roster-item {
  width: 100%;
  text-align: start;
}

.ap-filter-empty {
  flex: 1;
  min-height: 0;
  padding: 24px 12px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  gap: 10px;
  color: var(--text-muted);
}

.ap-roster-avatar {
  width: 38px;
  height: 38px;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-roster-avatar[class*="is-rarity-"],
.ap-hero-avatar[class*="is-rarity-"],
.ap-relic-icon[class*="is-rarity-"] {
  color: #ffffff;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
}

.ap-roster-avatar.is-rarity-5,
.ap-hero-avatar.is-rarity-5,
.ap-relic-icon.is-rarity-5 {
  background: linear-gradient(155deg, #8b5c2b 0%, #c8863d 55%, #e3ad5b 100%);
}

.ap-roster-avatar.is-rarity-4,
.ap-hero-avatar.is-rarity-4,
.ap-relic-icon.is-rarity-4 {
  background: linear-gradient(155deg, #5c497e 0%, #8364ad 55%, #a883d4 100%);
}

.ap-roster-avatar.is-rarity-3,
.ap-hero-avatar.is-rarity-3,
.ap-relic-icon.is-rarity-3 {
  background: linear-gradient(155deg, #3e5b82 0%, #4e7fb0 55%, #66a3d8 100%);
}

.ap-roster-avatar.is-rarity-2,
.ap-hero-avatar.is-rarity-2,
.ap-relic-icon.is-rarity-2 {
  background: linear-gradient(155deg, #3b6957 0%, #4e8c72 55%, #65b08f 100%);
}

.ap-roster-avatar.is-rarity-1,
.ap-hero-avatar.is-rarity-1,
.ap-relic-icon.is-rarity-1 {
  background: linear-gradient(155deg, #4f5763 0%, #6b7482 55%, #8992a0 100%);
}

.ap-roster-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ap-roster-top {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;
}

.ap-roster-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
}

.ap-roster-cons {
  flex-shrink: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--accent-text);
  font-variant-numeric: tabular-nums;
}

.ap-roster-sub {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  line-height: 1.35;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}

.ap-detail-card {
  position: relative;
  height: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  gap: 12px;
  container-type: inline-size;
}

.ap-ambient-art {
  position: absolute;
  top: -10px;
  inset-inline-end: -20px;
  bottom: -10px;
  width: min(56%, 440px);
  pointer-events: none;
  z-index: 0;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  mask-image: radial-gradient(
    ellipse 92% 94% at 76% 48%,
    rgba(0, 0, 0, 0.98) 28%,
    rgba(0, 0, 0, 0.56) 64%,
    transparent 100%
  );
  -webkit-mask-image: radial-gradient(
    ellipse 92% 94% at 76% 48%,
    rgba(0, 0, 0, 0.98) 28%,
    rgba(0, 0, 0, 0.56) 64%,
    transparent 100%
  );
}

.ap-ambient-art-img {
  height: 112%;
  width: 100%;
  object-fit: contain;
  object-position: right center;
  opacity: 0;
  filter: saturate(1.06);
  transition-property: opacity;
  transition-duration: 280ms;
  transition-timing-function: var(--ease-out);
}

.ap-ambient-art-img.loaded {
  opacity: 0.16;
}

:root[data-theme="light"] .ap-ambient-art-img.loaded {
  opacity: 0.11;
}

.ap-hero-head {
  flex: none;
  position: relative;
  z-index: 1;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.ap-hero-main {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}

.ap-hero-avatar {
  width: 52px;
  height: 52px;
  border-radius: var(--radius-sm);
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 18px;
  font-weight: 700;
  background: var(--bg-elevated);
}

.ap-hero-meta {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.ap-hero-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.ap-hero-name {
  line-height: 1.25;
}

.ap-elem-badge {
  background: var(--bg-inset);
  color: var(--text-primary);
  border: 1px solid var(--border-subtle);
}

.ap-hero-sub {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  font-size: 12px;
  line-height: 1.35;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.ap-error-box {
  flex: none;
  position: relative;
  z-index: 1;
  padding-block: 10px;
  padding-inline: 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  border-color: var(--danger-soft);
  color: var(--danger);
}

.ap-error-text {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
}

.ap-detail-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  position: relative;
  z-index: 1;
  user-select: text;
  display: flex;
  flex-direction: column;
}

.ap-stats-body {
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.ap-equip-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.ap-subcard {
  padding-block: 9px;
  padding-inline: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
}

.ap-section-label {
  font-size: 11px;
  line-height: 1.3;
  color: var(--text-muted);
  font-weight: 600;
}

.ap-weapon-row {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.ap-weapon-icon {
  width: 40px;
  height: 40px;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-weapon-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.ap-weapon-name {
  font-size: 13px;
  line-height: 1.3;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ap-weapon-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.ap-skills-row {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.ap-skill-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  min-width: 0;
  text-align: center;
}

.ap-skill-icon {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-skill-name {
  width: 100%;
  font-size: 11px;
  line-height: 1.3;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ap-skill-lv {
  font-size: 12px;
  line-height: 1.25;
  font-variant-numeric: tabular-nums;
}

.ap-prop-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.ap-prop-item {
  min-width: 0;
  padding-block: 8px;
  padding-inline: 11px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.ap-prop-name {
  font-size: 12px;
  line-height: 1.35;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}

.ap-prop-val {
  font-size: 13px;
  line-height: 1.35;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

.ap-artifacts-body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.ap-relic-bento {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  grid-template-rows: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.ap-relic-summary-tile {
  min-width: 0;
  min-height: 0;
  padding-block: 10px;
  padding-inline: 12px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 8px;
  overflow: hidden;
}

.ap-summary-score-block {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ap-summary-score-row {
  display: flex;
  align-items: baseline;
  gap: 4px;
}

.ap-total-score-num {
  font-size: 22px;
  line-height: 1.15;
  font-weight: 700;
  color: var(--rarity-5);
  font-variant-numeric: tabular-nums;
}

.ap-total-score-unit {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
}

.ap-summary-group {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}

.ap-set-badges {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}

.ap-rec-props {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}

.ap-rec-chip {
  padding-block: 1px;
  padding-inline: 7px;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
  color: var(--accent-text);
  font-size: 11px;
  line-height: 1.45;
  font-weight: 500;
  white-space: nowrap;
}

.ap-relic-card {
  min-width: 0;
  min-height: 0;
  padding-block: 9px;
  padding-inline: 11px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 6px;
}

.ap-relic-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.ap-relic-icon {
  width: 32px;
  height: 32px;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-relic-title-wrap {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ap-relic-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.ap-relic-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  line-height: 1.3;
}

.ap-relic-score {
  flex-shrink: 0;
  padding-block: 1px;
  padding-inline: 6px;
  font-size: 10px;
  font-variant-numeric: tabular-nums;
}

.ap-relic-meta {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  line-height: 1.3;
  color: var(--text-secondary);
  min-width: 0;
  font-variant-numeric: tabular-nums;
}

.ap-pos-badge {
  padding-block: 1px;
  padding-inline: 6px;
  font-size: 10px;
  flex-shrink: 0;
}

.ap-relic-set {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
}

.ap-relic-main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-block: 4px;
  padding-inline: 8px;
  border-radius: var(--radius-xs);
  background: var(--bg-elevated);
  border: 1px solid var(--border-subtle);
  font-size: 12px;
  line-height: 1.3;
}

.ap-relic-main-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ap-relic-main-val {
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
  color: var(--text-primary);
}

.ap-relic-subs {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.ap-relic-sub-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding-block: 1px;
  padding-inline: 5px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 1.35;
  color: var(--text-secondary);
}

.ap-relic-sub-row.is-highlighted {
  background: var(--accent-soft);
  color: var(--accent-text);
}

.ap-relic-sub-label {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

.ap-sub-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
  flex-shrink: 0;
}

.ap-relic-sub-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ap-relic-sub-row.is-highlighted .ap-relic-sub-name {
  font-weight: 600;
}

.ap-relic-sub-val {
  font-variant-numeric: tabular-nums;
  font-weight: 600;
  flex-shrink: 0;
}

.ap-muted-note,
.ap-empty-inline {
  font-size: 12px;
  line-height: 1.4;
  color: var(--text-muted);
}

.ap-empty-inline {
  padding: 20px;
  text-align: center;
}

@container (max-width: 780px) {
  .ap-layout {
    grid-template-rows: minmax(180px, 36%) minmax(0, 1fr);
  }
}

@container (max-width: 640px) {
  .ap-equip-grid {
    grid-template-columns: 1fr;
  }
  .ap-prop-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .ap-relic-bento {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: auto;
    height: auto;
  }
}

@container (max-width: 440px) {
  .ap-prop-grid,
  .ap-relic-bento {
    grid-template-columns: 1fr;
  }
}
</style>
