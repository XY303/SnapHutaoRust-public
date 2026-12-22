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
import SearchBox from '../components/SearchBox.vue';
import CachedImg from '../components/CachedImg.vue';
import AppIcon from '../components/AppIcon.vue';
import ElementIcon from '../components/ElementIcon.vue';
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
  selectShowcaseProperties,
  formatShortPropName,
  formatUpgradeTimes,
  getUpgradeTimesTier,
  formatSubPropertyTitle,
} from './avatarPropertyHelpers.js';

const activeUid = computed(() => appState.activeGameUid || appState.gameAccounts[0]?.uid || '');
const activeAcc = computed(
  () => appState.gameAccounts.find((a) => a.uid === activeUid.value) || null,
);

const avatars = ref([]);
const selectedId = ref(null);
const detail = ref(null);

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

const showcaseProperties = computed(() => selectShowcaseProperties(detail.value?.properties));
const artifactSets = computed(() => summarizeArtifactSets(detail.value?.reliquaries));
const refreshedLabel = computed(() => formatRefreshedAt(detail.value?.refreshedAt));

const standingImageUrl = computed(() => {
  const raw = detail.value?.image || detail.value?.summary?.image || selectedSummary.value?.image || '';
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
    resolvedArtSrc.value = '';
    artLoaded.value = false;
    artFailed.value = false;
    if (!url) {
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

const hasStandingArt = computed(
  () => (Boolean(standingImageUrl.value) || loadingList.value || loadingDetail.value) && !artFailed.value,
);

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
              <ElementIcon
                v-if="opt.value !== 'all'"
                :element="opt.value"
                :size="12"
                :style="{ color: opt.colorVar }"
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
                <span>Lv.{{ r.level }}</span>
                <span aria-hidden="true">·</span>
                <span class="ap-roster-elem">
                  <ElementIcon
                    :element="r.element"
                    :size="12"
                    :style="{ color: getElementMeta(r.element).colorVar }"
                  />
                  <span>{{ getElementMeta(r.element).label }}元素</span>
                </span>
                <span aria-hidden="true">·</span>
                <span>好感 {{ r.fetter }}</span>
              </small>
            </div>
          </button>
        </div>
      </aside>

      <!-- 右侧角色展柜 -->
      <section
        :class="['card', 'ap-detail-card', { 'shimmer-loading': refreshing || loadingDetail }]"
        :style="{ '--ap-elem-color': activeHeroElement?.colorVar || 'var(--accent)' }"
        :aria-busy="refreshing || loadingDetail"
      >
        <!-- 右上无遮挡低透明度立绘层 -->
        <div v-if="hasStandingArt" class="ap-ambient-art" aria-hidden="true">
          <div class="ap-ambient-glow" />
          <img
            v-if="resolvedArtSrc"
            :key="resolvedArtSrc"
            :src="resolvedArtSrc"
            alt=""
            :class="['ap-ambient-art-img', { loaded: artLoaded }]"
            @load="artLoaded = true"
            @error="artFailed = true"
          />
        </div>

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

        <div v-else class="ap-showcase-scroll">
          <!-- 上半区：角色身份 + 武器天赋 + 核心面板（让出右侧立绘空间） -->
          <div class="ap-upper-stage">
            <div :class="['ap-info-column', { 'has-art': hasStandingArt }]">
              <header v-if="selectedSummary" class="ap-hero-head">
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
                      <ElementIcon
                        :element="activeHeroElement.key"
                        :size="13"
                        :style="{ color: activeHeroElement.colorVar }"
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
              </header>

              <template v-if="detail">
                <div class="ap-equip-strip">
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
                          <span class="badge badge-accent ap-refine-badge">精炼 {{ detail.weapon.refinement }} 阶</span>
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

                <div
                  v-if="showcaseProperties.length"
                  :class="['ap-prop-grid', { 'no-art': !hasStandingArt }]"
                >
                  <div
                    v-for="prop in showcaseProperties"
                    :key="prop.name"
                    class="inset ap-prop-item"
                  >
                    <small class="ap-prop-name" :title="prop.name">{{ formatShortPropName(prop.name) }}</small>
                    <strong class="ap-prop-val">{{ prop.value }}</strong>
                  </div>
                </div>
                <div v-else class="inset ap-empty-inline">暂无面板属性数据</div>
              </template>
            </div>
          </div>

          <!-- 下半区：圣遗物一图流展柜（套装汇总 + 5件套横排） -->
          <div v-if="detail" class="ap-relic-zone">
            <div class="ap-relic-bar">
              <div class="ap-relic-bar-left">
                <small class="ap-section-label">圣遗物搭配</small>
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
                <div v-if="detail.recommendedSubProperties?.length" class="ap-rec-props">
                  <small class="ap-rec-label">推荐：</small>
                  <span
                    v-for="rec in detail.recommendedSubProperties"
                    :key="rec"
                    class="ap-rec-chip"
                    :title="rec"
                  >
                    {{ formatShortPropName(rec) }}
                  </span>
                </div>
                <small
                  v-else-if="detail.reliquaries?.length && detail.totalScore == null"
                  class="ap-muted-note"
                >
                  未返回推荐副词条，暂不计分
                </small>
              </div>

              <div v-if="formatScore(detail.totalScore)" class="ap-total-score-pill">
                <small>总评分</small>
                <strong class="ap-total-score-num">{{ formatScore(detail.totalScore) }}</strong>
                <span>分</span>
              </div>
            </div>

            <div v-if="detail.reliquaries?.length" class="ap-relic-strip">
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
                      <strong
                        class="ap-relic-name"
                        :title="relic.setName ? `${relic.name}（${relic.setName}）` : relic.name"
                      >
                        {{ relic.name }}
                      </strong>
                      <span
                        v-if="formatScore(relic.score)"
                        class="badge badge-5 ap-relic-score"
                      >
                        {{ formatScore(relic.score) }}
                      </span>
                    </div>
                    <div class="ap-relic-meta">
                      <span>+{{ relic.level }}</span>
                      <span aria-hidden="true">·</span>
                      <span class="ap-relic-pos">{{ getPositionName(relic.position, relic.positionName) }}</span>
                    </div>
                  </div>
                </div>

                <div class="ap-relic-main">
                  <span class="ap-relic-main-name" :title="relic.mainProperty?.name">
                    {{ formatShortPropName(relic.mainProperty?.name) }}
                  </span>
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
                    :title="
                      formatSubPropertyTitle(
                        sub,
                        isSubPropertyHighlighted(
                          sub.name,
                          detail.recommendedSubProperties,
                          detail.summary.id,
                        ),
                      )
                    "
                  >
                    <span class="ap-relic-sub-label">
                      <span
                        v-if="isSubPropertyHighlighted(sub.name, detail.recommendedSubProperties, detail.summary.id)"
                        class="ap-sub-dot"
                        aria-hidden="true"
                      />
                      <span class="ap-relic-sub-name">{{ formatShortPropName(sub.name) }}</span>
                    </span>
                    <span class="ap-relic-sub-right">
                      <strong class="ap-relic-sub-val">{{ sub.value }}</strong>
                      <span
                        v-if="formatUpgradeTimes(sub.times)"
                        :class="['ap-sub-times', `is-${getUpgradeTimesTier(sub.times)}`]"
                      >
                        {{ formatUpgradeTimes(sub.times) }}
                      </span>
                    </span>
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
  max-width: clamp(72rem, 96cqi, 120rem);
  overflow: hidden;
  gap: var(--space-3);
}

.ap-empty-state {
  flex: 1;
  min-height: 0;
  justify-content: center;
}

.ap-layout {
  flex: 1;
  min-height: 0;
  grid-template-columns: clamp(15.5rem, 23cqi, 21.5rem) minmax(0, 1fr);
  grid-template-rows: minmax(0, 100%);
  gap: var(--space-3);
  align-items: stretch;
}

@media (prefers-reduced-motion: no-preference) {
  .ap-layout {
    transition:
      grid-template-columns var(--dur-layout) var(--ease-layout),
      grid-template-rows var(--dur-layout) var(--ease-layout),
      gap var(--dur-layout) var(--ease-layout);
  }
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
  gap: 5px;
  flex-wrap: wrap;
}

.ap-filter-chip {
  min-height: 1.714rem;
  height: auto;
  padding-block: 0.143rem;
  padding-inline: 0.571rem;
  font-size: var(--text-xs);
}

.ap-filter-chip:focus-visible,
.ap-roster-item:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.ap-roster-elem {
  display: inline-flex;
  align-items: center;
  gap: 3px;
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
  padding-block: 7px;
  padding-inline: 9px;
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
  width: 2.571rem;
  height: 2.571rem;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  outline: 1px solid var(--image-outline);
  outline-offset: -1px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-ui);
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
  font-size: var(--text-ui);
}

.ap-roster-cons {
  flex-shrink: 0;
  font-size: var(--text-xs);
  font-weight: 600;
  color: var(--accent-text);
  font-variant-numeric: tabular-nums;
}

.ap-roster-sub {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--text-xs);
  line-height: 1.35;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-variant-numeric: tabular-nums;
}

/* 右侧角色展柜 */
.ap-detail-card {
  position: relative;
  height: 100%;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
  padding: clamp(0.857rem, 1.4cqi, 1.35rem);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  container-type: inline-size;
}

@media (prefers-reduced-motion: no-preference) {
  .ap-detail-card {
    transition:
      padding var(--dur-layout) var(--ease-layout),
      gap var(--dur-layout) var(--ease-layout);
  }
}

.ap-ambient-art {
  position: absolute;
  top: -6px;
  inset-inline-end: -14px;
  width: clamp(18rem, 46%, 36rem);
  height: 76%;
  pointer-events: none;
  z-index: 0;
  display: flex;
  align-items: flex-start;
  justify-content: flex-end;
  mask-image: radial-gradient(
    ellipse 94% 92% at 68% 42%,
    rgba(0, 0, 0, 0.98) 32%,
    rgba(0, 0, 0, 0.62) 66%,
    transparent 100%
  );
  -webkit-mask-image: radial-gradient(
    ellipse 94% 92% at 68% 42%,
    rgba(0, 0, 0, 0.98) 32%,
    rgba(0, 0, 0, 0.62) 66%,
    transparent 100%
  );
}

@media (prefers-reduced-motion: no-preference) {
  .ap-ambient-art {
    transition:
      width var(--dur-layout) var(--ease-layout),
      height var(--dur-layout) var(--ease-layout);
  }
}

.ap-ambient-glow {
  position: absolute;
  inset: 0;
  background: radial-gradient(
    circle at 65% 38%,
    color-mix(in srgb, var(--ap-elem-color, var(--accent)) 22%, transparent) 0%,
    transparent 68%
  );
}

.ap-ambient-art-img {
  position: relative;
  width: 100%;
  height: 100%;
  object-fit: contain;
  object-position: right top;
  opacity: 0;
  filter: saturate(1.06);
  transition-property: opacity;
  transition-duration: 280ms;
  transition-timing-function: var(--ease-out);
}

.ap-ambient-art-img.loaded {
  opacity: 0.46;
}

:root[data-theme="light"] .ap-ambient-art-img.loaded {
  opacity: 0.38;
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

.ap-showcase-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  position: relative;
  z-index: 1;
  user-select: text;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 12px;
}

.ap-upper-stage {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: stretch;
}

.ap-info-column {
  width: 100%;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.ap-info-column.has-art {
  width: clamp(26rem, 58%, 42rem);
}

@media (prefers-reduced-motion: no-preference) {
  .ap-info-column {
    transition:
      width var(--dur-layout) var(--ease-layout),
      gap var(--dur-layout) var(--ease-layout);
  }
}

.ap-hero-head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-width: 0;
}

.ap-hero-avatar {
  width: 3.571rem;
  height: 3.571rem;
  border-radius: var(--radius-sm);
  object-fit: cover;
  flex-shrink: 0;
  outline: 1px solid var(--image-outline);
  outline-offset: -1px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-lg);
  font-weight: 700;
  background: var(--bg-elevated);
}

.ap-hero-meta {
  flex: 1;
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
  line-height: 1.2;
}

.ap-elem-badge {
  background: var(--bg-inset);
  color: var(--text-primary);
  border: 1px solid var(--border-subtle);
}

.ap-hero-sub {
  display: flex;
  align-items: center;
  gap: 0.429rem;
  flex-wrap: wrap;
  font-size: var(--text-sm);
  line-height: 1.35;
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.ap-equip-strip {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
  gap: var(--space-2);
}

.ap-subcard {
  padding-block: 0.5rem;
  padding-inline: 0.714rem;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 5px;
  min-width: 0;
}

.ap-section-label {
  font-size: var(--text-xs);
  line-height: 1.25;
  color: var(--text-muted);
  font-weight: 600;
  flex-shrink: 0;
}

.ap-weapon-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.ap-weapon-icon {
  width: 2.571rem;
  height: 2.571rem;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  outline: 1px solid var(--image-outline);
  outline-offset: -1px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-ui);
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-weapon-info {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.ap-weapon-name {
  font-size: var(--text-sm);
  line-height: 1.25;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ap-weapon-meta {
  display: flex;
  align-items: center;
  gap: 0.429rem;
  font-size: var(--text-xs);
  color: var(--text-secondary);
  font-variant-numeric: tabular-nums;
}

.ap-refine-badge {
  padding-block: 1px;
  padding-inline: 0.429rem;
  font-size: var(--text-2xs);
}

.ap-skills-row {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.429rem;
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
  width: 1.857rem;
  height: 1.857rem;
  border-radius: 50%;
  object-fit: cover;
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-xs);
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-skill-name {
  width: 100%;
  font-size: var(--text-2xs);
  line-height: 1.25;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.ap-skill-lv {
  font-size: var(--text-xs);
  line-height: 1.2;
  font-variant-numeric: tabular-nums;
}

.ap-prop-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0.429rem;
}

.ap-prop-grid.no-art {
  grid-template-columns: repeat(4, minmax(0, 1fr));
}

.ap-prop-item {
  min-width: 0;
  padding-block: 0.357rem;
  padding-inline: 0.714rem;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.429rem;
}

.ap-prop-name {
  font-size: var(--text-sm);
  line-height: 1.35;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  min-width: 0;
}

.ap-prop-val {
  font-size: var(--text-ui);
  line-height: 1.35;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  flex-shrink: 0;
}

/* 下半区：圣遗物一图流 */
.ap-relic-zone {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ap-relic-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}

.ap-relic-bar-left {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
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
  gap: 4px;
  flex-wrap: wrap;
}

.ap-rec-label {
  font-size: var(--text-xs);
  color: var(--text-muted);
}

.ap-rec-chip {
  padding-block: 1px;
  padding-inline: 0.5rem;
  border-radius: var(--radius-pill);
  background: var(--accent-soft);
  color: var(--accent-text);
  font-size: var(--text-xs);
  line-height: 1.4;
  font-weight: 500;
  white-space: nowrap;
}

.ap-total-score-pill {
  display: inline-flex;
  align-items: baseline;
  gap: var(--space-1);
  padding-block: 2px;
  padding-inline: 0.714rem;
  border-radius: var(--radius-pill);
  background: var(--rarity-5-bg);
  color: var(--rarity-5);
  font-size: var(--text-xs);
  font-weight: 600;
  flex-shrink: 0;
  font-variant-numeric: tabular-nums;
}

.ap-total-score-num {
  font-size: var(--text-md);
  line-height: 1.2;
  font-weight: 700;
}

.ap-relic-strip {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: var(--space-2);
}

.ap-relic-card {
  min-width: 0;
  padding-block: var(--space-2);
  padding-inline: 0.643rem;
  display: flex;
  flex-direction: column;
  gap: 0.429rem;
}

.ap-relic-head {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  min-width: 0;
}

.ap-relic-icon {
  width: 2rem;
  height: 2rem;
  border-radius: var(--radius-xs);
  object-fit: cover;
  flex-shrink: 0;
  outline: 1px solid var(--image-outline);
  outline-offset: -1px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: var(--text-xs);
  font-weight: 600;
  background: var(--bg-elevated);
}

.ap-relic-title-wrap {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.ap-relic-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 4px;
}

.ap-relic-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 0.821rem;
  line-height: 1.25;
  font-weight: 600;
  color: var(--text-primary);
}

.ap-relic-score {
  flex-shrink: 0;
  padding-block: 0;
  padding-inline: 5px;
  font-size: var(--text-2xs);
  line-height: 1.5;
  font-variant-numeric: tabular-nums;
}

.ap-relic-meta {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--text-2xs);
  line-height: 1.25;
  color: var(--text-muted);
  min-width: 0;
  font-variant-numeric: tabular-nums;
}

.ap-relic-pos {
  font-weight: 500;
  color: var(--text-secondary);
  white-space: nowrap;
}

.ap-relic-main {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding-block: 3px;
  padding-inline: 7px;
  border-radius: var(--radius-xs);
  background: var(--bg-elevated);
  border: 1px solid var(--border-subtle);
  font-size: var(--text-xs);
  line-height: 1.3;
}

.ap-relic-main-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-secondary);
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
  gap: 4px;
  padding-block: 1px;
  padding-inline: 4px;
  border-radius: 4px;
  font-size: var(--text-xs);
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
  gap: 4px;
  min-width: 0;
}

.ap-sub-dot {
  width: 4px;
  height: 4px;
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

.ap-relic-sub-right {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.ap-sub-times {
  min-width: 20px;
  text-align: center;
  padding-block: 0;
  padding-inline: 4px;
  border-radius: var(--radius-pill);
  font-size: 9.5px;
  line-height: 1.4;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.ap-sub-times.is-zero {
  background: transparent;
  color: var(--text-muted);
  opacity: 0.72;
}

.ap-sub-times.is-low {
  background: var(--border-subtle);
  color: var(--text-secondary);
}

.ap-sub-times.is-mid {
  background: var(--accent-soft);
  color: var(--accent-text);
}

.ap-sub-times.is-high {
  background: var(--rarity-5-bg);
  color: var(--rarity-5);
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
  padding: 18px;
  text-align: center;
}

@container (max-width: 780px) {
  .ap-layout {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(11rem, 34%) minmax(0, 1fr);
  }
}

@container (max-width: 720px) {
  .ap-relic-strip {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 10.5rem), 1fr));
  }
}

@container (max-width: 680px) {
  .ap-info-column.has-art {
    width: 100%;
  }
  .ap-ambient-art-img.loaded {
    opacity: 0.18;
  }
  :root[data-theme="light"] .ap-ambient-art-img.loaded {
    opacity: 0.13;
  }
  .ap-prop-grid.no-art {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}

@container (max-width: 520px) {
  .ap-equip-strip,
  .ap-prop-grid {
    grid-template-columns: 1fr;
  }
}
</style>
