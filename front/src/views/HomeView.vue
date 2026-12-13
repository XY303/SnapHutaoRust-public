<script setup>
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { useRouter } from 'vue-router';
import {
  appState,
  showToast,
  syncAccountsFromBackend,
  openUserDialog,
  loadLauncherBackgrounds,
  selectLauncherBackground,
} from '../stores/appStore.js';
import { api } from '../api/index.js';
import ModalDialog from '../components/ModalDialog.vue';
import CachedImg from '../components/CachedImg.vue';

const router = useRouter();

const WEEK_DATA = [
  { day: '一', birthday: '当天没有角色过生日', mats: ['104309', '104318', '104328', '114004', '114016', '114028'] },
  { day: '二', birthday: '今日寿星：温迪', mats: ['104337', '104346', '104355', '114040', '114052', '114064'] },
  { day: '三', birthday: '当天没有角色过生日', mats: ['104308', '104317', '104326', '114004', '114028', '114052'] },
  { day: '四', birthday: '今日寿星：纳西妲', mats: ['104309', '104318', '104328', '114016', '114040', '114064'] },
  { day: '五', birthday: '当天没有角色过生日', mats: ['104337', '104346', '104355', '114004', '114016', '114028'] },
  { day: '六', birthday: '当天没有角色过生日', mats: ['104309', '104318', '104328', '104337', '104346', '104355'] },
  { day: '日', birthday: '全天赋与武器材料秘境开放', mats: ['104309', '104318', '104328', '104337', '104346', '104355'] },
];

const todayWeekday = (() => {
  const d = new Date().getDay();
  return d === 0 ? 6 : d - 1;
})();

const selectedWeek = ref(todayWeekday);
const announcementTab = ref('event');
const announcements = ref([]);
const signInStatus = ref(null);
const dailyNote = ref(null);
const gachaPools = ref([]);
const gameInstallation = ref(null);
const dailySpinning = ref(false);
const launching = ref(false);
const activeAnnouncement = ref(null);
const showAnnModal = ref(false);
const cardsHovered = ref(false);

const CARDS_EXPAND_DELAY_MS = 1000;
const CARDS_COLLAPSE_DELAY_MS = 300;
const CARDS_REENTER_GRACE_MS = 1500;

let cardsExpandTimer = null;
let cardsCollapseTimer = null;
let cardsLastCollapsedAt = 0;

const cardsExpanded = computed(() => !appState.homeCardsCollapsed || cardsHovered.value);

function clearCardsTimers() {
  if (cardsExpandTimer) {
    clearTimeout(cardsExpandTimer);
    cardsExpandTimer = null;
  }
  if (cardsCollapseTimer) {
    clearTimeout(cardsCollapseTimer);
    cardsCollapseTimer = null;
  }
}

function toggleCardsCollapse() {
  clearCardsTimers();
  cardsLastCollapsedAt = 0;
  if (appState.homeCardsCollapsed) {
    appState.homeCardsCollapsed = false;
    cardsHovered.value = false;
  } else {
    appState.homeCardsCollapsed = true;
    cardsHovered.value = false;
  }
}

function onCardsMouseEnter() {
  if (!appState.homeCardsCollapsed) return;
  if (cardsCollapseTimer) {
    clearTimeout(cardsCollapseTimer);
    cardsCollapseTimer = null;
  }
  if (cardsHovered.value) return;
  if (cardsLastCollapsedAt > 0 && Date.now() - cardsLastCollapsedAt <= CARDS_REENTER_GRACE_MS) {
    cardsHovered.value = true;
    return;
  }
  if (cardsExpandTimer) return;
  cardsExpandTimer = setTimeout(() => {
    cardsExpandTimer = null;
    if (appState.homeCardsCollapsed) {
      cardsHovered.value = true;
    }
  }, CARDS_EXPAND_DELAY_MS);
}

function onCardsMouseLeave() {
  if (!appState.homeCardsCollapsed) return;
  if (cardsExpandTimer) {
    clearTimeout(cardsExpandTimer);
    cardsExpandTimer = null;
  }
  if (!cardsHovered.value) return;
  if (cardsCollapseTimer) {
    clearTimeout(cardsCollapseTimer);
  }
  cardsCollapseTimer = setTimeout(() => {
    cardsCollapseTimer = null;
    if (appState.homeCardsCollapsed) {
      cardsHovered.value = false;
      cardsLastCollapsedAt = Date.now();
    }
  }, CARDS_COLLAPSE_DELAY_MS);
}

const activeAcc = computed(() =>
  appState.gameAccounts.find((a) => a.uid === appState.activeGameUid) || appState.gameAccounts[0] || null
);

const scrollableCards = computed(() =>
  appState.homeCards.filter((c) => c.visible && c.id !== 'launch-game')
);

const backgrounds = computed(() => appState.launcherBackgrounds);
const bgIndex = computed(() => appState.launcherBgIndex);
const currentWeek = computed(() => WEEK_DATA[selectedWeek.value] || WEEK_DATA[0]);

const currentAnnouncements = computed(() =>
  announcements.value.filter((a) => a.kind === announcementTab.value).slice(0, 3)
);

const resinPercent = computed(() => {
  if (!dailyNote.value || !dailyNote.value.maxResin) return 0;
  return Math.min(100, Math.round((dailyNote.value.currentResin / dailyNote.value.maxResin) * 100));
});

const previewRewards = computed(() => {
  const list = signInStatus.value?.rewards || [];
  if (!list.length) return [];
  const signed = appState.signInDays || 0;
  const start = Math.max(0, Math.min(list.length - 5, signed > 1 ? signed - 1 : 0));
  return list.slice(start, start + 5).map((item, i) => ({
    ...item,
    day: start + i + 1,
    checked: start + i + 1 <= signed,
  }));
});

const compactGachaPools = computed(() => {
  if (gachaPools.value.length) return gachaPools.value.slice(0, 3);
  return [
    { gachaType: 301, name: '角色活动', pity5: 0, pity4: 0 },
    { gachaType: 302, name: '神铸赋形', pity5: 0, pity4: 0 },
    { gachaType: 200, name: '奔行世间', pity5: 0, pity4: 0 },
  ];
});

function selectBackground(idx) {
  selectLauncherBackground(idx);
}

async function loadHomeData() {
  await syncAccountsFromBackend();
  loadLauncherBackgrounds();

  try {
    announcements.value = await api.home.listAnnouncements();
  } catch (_) {}

  try {
    gameInstallation.value = await api.launchGame.detectInstallation();
  } catch (_) {}

  const uid = activeAcc.value?.uid;
  if (uid) {
    try {
      const st = await api.home.getSignInStatus(uid);
      signInStatus.value = st;
      appState.signedInToday = st.signedToday;
      appState.signInDays = st.totalDays;
    } catch (_) {}

    try {
      const notes = await api.dailyNote.list();
      dailyNote.value = (notes || []).find((n) => n.uid === uid) || null;
    } catch (_) {}

    try {
      const stats = await api.gachaLog.getStatistics(uid);
      gachaPools.value = stats.pools || [];
    } catch (_) {}
  } else {
    signInStatus.value = null;
    dailyNote.value = null;
    gachaPools.value = [];
  }
}

let unmounted = false;
onMounted(loadHomeData);
onUnmounted(() => {
  unmounted = true;
  clearCardsTimers();
});
watch(() => appState.activeGameUid, loadHomeData);

const launchStatusText = ref('');

async function launchGame() {
  if (launching.value) return;
  launching.value = true;
  launchStatusText.value = '正在准备启动...';
  let autoConverted = false;
  try {
    await api.launchGame.launch(activeAcc.value?.uid || null, (progress) => {
      autoConverted = true;
      const phaseNames = {
        metadata: '检查区服清单',
        resources: '准备差异资源',
        channel: '准备渠道配置',
        install: '安装游戏文件',
      };
      const label = phaseNames[progress?.phase] || '切换区服';
      launchStatusText.value =
        progress?.total > 0
          ? `自动切换区服 · ${label} (${progress.completed}/${progress.total})`
          : `自动切换区服 · ${label}`;
    });
    if (autoConverted) {
      try {
        gameInstallation.value = await api.launchGame.detectInstallation();
      } catch (_) {}
    }
    launchStatusText.value = '等待原神窗口启动';
    showToast(`正在为 ${activeAcc.value?.name || '旅行者'} 启动游戏...`, 'success');
    await api.launchGame.waitForGameWindow(() => unmounted);
  } catch (e) {
    showToast(e.message || '启动游戏失败', 'danger');
  } finally {
    launching.value = false;
    launchStatusText.value = '';
  }
}

async function refreshDailyNote() {
  if (dailySpinning.value) return;
  dailySpinning.value = true;
  const uid = activeAcc.value?.uid;
  try {
    if (uid) {
      const notes = await api.dailyNote.refresh(uid);
      dailyNote.value = (notes || []).find((n) => n.uid === uid) || dailyNote.value;
    }
    showToast('实时便笺已刷新', 'success');
  } catch (e) {
    showToast(e.message || '刷新便笺失败', 'warning');
  } finally {
    setTimeout(() => {
      dailySpinning.value = false;
    }, 350);
  }
}

async function signInToday(event) {
  const uid = activeAcc.value?.uid;
  if (!uid) {
    showToast('请先登录米哈游 / HoYoLAB 账号', 'info');
    openUserDialog(event);
    return;
  }
  if (appState.signedInToday) return;
  try {
    const st = await api.home.signIn(uid);
    signInStatus.value = st;
    appState.signedInToday = st.signedToday;
    appState.signInDays = st.totalDays;
    showToast('米游社每日签到成功！', 'success');
  } catch (e) {
    showToast(e.message || '签到失败', 'danger');
  }
}

async function resignToday(event) {
  const uid = activeAcc.value?.uid;
  if (!uid) {
    showToast('请先登录米哈游 / HoYoLAB 账号', 'info');
    openUserDialog(event);
    return;
  }
  try {
    const st = await api.home.resign(uid);
    signInStatus.value = st;
    appState.signInDays = st.totalDays;
    showToast('米游社补签成功！', 'success');
  } catch (e) {
    showToast(e.message || '补签失败', 'warning');
  }
}

function formatDate(ms) {
  if (!ms) return '';
  return new Date(ms).toLocaleDateString('zh-CN');
}

function openAnnouncement(item) {
  activeAnnouncement.value = item;
  showAnnModal.value = true;
}
</script>

<template>
  <div :class="['home-launcher', { 'sidebar-pinned': appState.sidebarPinned }]">
    <!-- 主页前景内容：左留白展示壁纸 + 左下精简资讯与壁纸切换 + 右侧窄列半透明卡片 -->
    <div class="home-stage">
      <div class="home-left-overlay">
        <section v-if="announcements.length" class="home-glass-card home-news-dock">
          <div class="home-news-tabs">
            <button
              v-for="tab in [
                { id: 'event', label: '活动' },
                { id: 'game', label: '公告' },
                { id: 'news', label: '资讯' },
              ]"
              :key="tab.id"
              type="button"
              :class="['home-news-tab', { active: announcementTab === tab.id }]"
              @click="announcementTab = tab.id"
            >
              {{ tab.label }}
            </button>
          </div>
          <ul class="home-news-list">
            <li v-for="item in currentAnnouncements" :key="item.id">
              <button type="button" class="home-news-item" @click="openAnnouncement(item)">
                <span class="home-news-title">{{ item.title }}</span>
                <span class="home-news-date">{{ formatDate(item.startTime) }}</span>
              </button>
            </li>
          </ul>
        </section>

        <div class="home-bottom-tools">
          <div v-if="backgrounds.length > 1" class="home-glass-pill home-bg-switcher" aria-label="切换官方背景">
            <button
              v-for="(bg, idx) in backgrounds"
              :key="bg.id || idx"
              type="button"
              :class="['home-bg-dot', { active: idx === bgIndex }]"
              :title="`官方背景 ${idx + 1}`"
              @click="selectBackground(idx)"
            />
          </div>
          <button
            type="button"
            class="home-glass-pill home-customize-btn"
            title="自定义主页卡片"
            @click="router.push({ path: '/settings', query: { section: 'home-cards', t: Date.now() } })"
          >
            ⚙ 自定义卡片
          </button>
        </div>
      </div>

      <!-- 右侧窄列半透明模糊卡片栏 -->
      <aside class="home-right-rail" aria-label="主页快捷卡片">
        <div
          v-if="scrollableCards.length"
          :class="[
            'home-cards-panel',
            {
              collapsed: !cardsExpanded,
              'auto-collapsed': appState.homeCardsCollapsed,
            },
          ]"
          @mouseenter="onCardsMouseEnter"
          @mouseleave="onCardsMouseLeave"
        >
          <div class="home-card-stack-wrap">
            <div class="home-card-stack">
          <template v-for="c in scrollableCards" :key="c.id">
            <!-- 实时便笺（精简） -->
            <section
              v-if="c.id === 'daily-note'"
              :class="['home-glass-card', 'home-glass-interactive', { 'shimmer-loading': dailySpinning }]"
              @click="router.push('/daily-note')"
            >
              <header class="home-mini-head">
                <img src="/assets/navigation/DailyNote.png" width="16" height="16" alt="" />
                <h3>实时便笺</h3>
                <button
                  type="button"
                  class="home-icon-btn"
                  title="刷新便笺"
                  @click.stop="refreshDailyNote"
                >
                  <span :class="{ 'anim-spin': dailySpinning }">⟳</span>
                </button>
              </header>
              <div class="home-resin-strip">
                <img src="/assets/home/UI_ItemIcon_106.png" width="24" height="24" alt="" />
                <div class="home-resin-info">
                  <div class="home-resin-val">
                    <strong>{{ dailyNote ? dailyNote.currentResin : '--' }}</strong>
                    <span>/ {{ dailyNote ? dailyNote.maxResin : 200 }}</span>
                  </div>
                  <div class="home-mini-bar">
                    <div class="home-mini-bar-fill" :style="{ width: `${resinPercent}%` }" />
                  </div>
                </div>
              </div>
              <div class="home-mini-metrics">
                <div class="home-mini-cell" title="洞天宝钱">
                  <img src="/assets/home/UI_ItemIcon_204.png" width="15" height="15" alt="" />
                  <span>{{ dailyNote ? `${dailyNote.homeCoin}` : '--' }}</span>
                </div>
                <div class="home-mini-cell" title="每日委托">
                  <img src="/assets/home/UI_MarkQuest_Events_Proce.png" width="15" height="15" alt="" />
                  <span>{{ dailyNote ? `${dailyNote.finishedTasks}/${dailyNote.totalTasks}` : '--' }}</span>
                </div>
                <div class="home-mini-cell" title="周本减半">
                  <img src="/assets/home/UI_MarkTower.png" width="15" height="15" alt="" />
                  <span>{{ dailyNote ? `${dailyNote.remainDiscounts}` : '--' }}</span>
                </div>
                <div class="home-mini-cell" title="参量质变仪">
                  <img src="/assets/home/UI_ItemIcon_220021.png" width="15" height="15" alt="" />
                  <span>
                    {{
                      dailyNote
                        ? (dailyNote.transformerObtained
                          ? (dailyNote.transformerReady ? '就绪' : (dailyNote.transformerRecoveryText || '冷却'))
                          : '未获取')
                        : '--'
                    }}
                  </span>
                </div>
              </div>
            </section>

            <!-- 旅行者札记（精简） -->
            <section
              v-else-if="c.id === 'diary'"
              class="home-glass-card home-glass-interactive"
              @click="router.push('/daily-note')"
            >
              <header class="home-mini-head">
                <img src="/assets/home/UI_TravelersDiary_Logo.png" width="16" height="16" alt="" />
                <h3>旅行者札记</h3>
                <span class="home-mini-meta">{{ activeAcc?.uid ? `UID ${activeAcc.uid.slice(-4)}` : '未登录' }}</span>
              </header>
              <div class="home-diary-compact">
                <div class="home-diary-line">
                  <span>今日</span>
                  <div class="home-diary-nums">
                    <span><img src="/assets/home/UI_ItemIcon_201.png" width="13" height="13" alt="" />--</span>
                    <span><img src="/assets/home/UI_ItemIcon_202.png" width="13" height="13" alt="" />--</span>
                  </div>
                </div>
                <div class="home-diary-line">
                  <span>本月</span>
                  <div class="home-diary-nums">
                    <span><img src="/assets/home/UI_ItemIcon_201.png" width="13" height="13" alt="" />--</span>
                    <span><img src="/assets/home/UI_ItemIcon_202.png" width="13" height="13" alt="" />--</span>
                  </div>
                </div>
              </div>
            </section>

            <!-- 米游社签到（精简） -->
            <section
              v-else-if="c.id === 'sign-in'"
              class="home-glass-card home-glass-interactive"
              @click="router.push('/daily-note')"
            >
              <header class="home-mini-head">
                <img src="/assets/navigation/CheckIn.png" width="16" height="16" alt="" />
                <h3>每日签到</h3>
                <span class="home-mini-meta">本月 {{ appState.signInDays }} 天</span>
              </header>
              <div v-if="previewRewards.length" class="home-reward-strip">
                <div
                  v-for="reward in previewRewards"
                  :key="reward.itemId"
                  :class="['home-reward-chip', { checked: reward.checked }]"
                  :title="`第 ${reward.day} 天：${reward.name} ×${reward.count}`"
                >
                  <CachedImg :src="reward.icon" width="18" height="18" :alt="reward.name" />
                  <span>×{{ reward.count }}</span>
                </div>
              </div>
              <div class="home-signin-actions">
                <button
                  type="button"
                  :class="['home-glass-btn primary', { done: appState.signedInToday }]"
                  :disabled="appState.signedInToday"
                  @click.stop="signInToday"
                >
                  {{ appState.signedInToday ? '今日已签到' : '立即签到' }}
                </button>
                <button type="button" class="home-glass-btn" @click.stop="resignToday">补签</button>
              </div>
            </section>

            <!-- 保底计数（默认关闭，可在设置开启） -->
            <section
              v-else-if="c.id === 'gacha'"
              class="home-glass-card home-glass-interactive"
              @click="router.push('/gacha-log')"
            >
              <header class="home-mini-head">
                <img src="/assets/navigation/GachaLog.png" width="16" height="16" alt="" />
                <h3>保底计数</h3>
              </header>
              <div class="home-gacha-compact">
                <div v-for="p in compactGachaPools" :key="p.gachaType" class="home-gacha-row">
                  <span class="home-gacha-name">{{ p.name }}</span>
                  <div class="home-gacha-pills">
                    <span class="pity-pill five">5★ {{ p.pity5 }}</span>
                    <span class="pity-pill four">4★ {{ p.pity4 }}</span>
                  </div>
                </div>
              </div>
            </section>

            <!-- 周历与材料（默认关闭，可在设置开启） -->
            <section
              v-else-if="c.id === 'calendar'"
              class="home-glass-card"
            >
              <header class="home-mini-head">
                <img src="/assets/navigation/WikiAvatar.png" width="16" height="16" alt="" />
                <h3>周历与材料</h3>
              </header>
              <div class="home-week-mini">
                <button
                  v-for="(d, idx) in WEEK_DATA"
                  :key="d.day"
                  type="button"
                  :class="['home-week-mini-btn', { selected: idx === selectedWeek }]"
                  @click.stop="selectedWeek = idx"
                >
                  {{ d.day }}
                </button>
              </div>
              <small class="home-week-note">{{ currentWeek.birthday }}</small>
              <div class="home-mats-mini">
                <div v-for="id in currentWeek.mats" :key="id" class="home-mat-chip">
                  <img :src="`/assets/home/UI_ItemIcon_${id}.png`" width="18" height="18" :alt="id" />
                </div>
              </div>
            </section>
          </template>
            </div>
          </div>

          <button
            type="button"
            :class="['home-cards-collapse-bar', { minimized: !cardsExpanded }]"
            :title="appState.homeCardsCollapsed ? '点击固定展开快捷卡片（悬停可临时展开）' : '点击向上折叠快捷卡片'"
            :aria-expanded="cardsExpanded"
            @click="toggleCardsCollapse"
          >
            <span :class="['home-collapse-chevron', { collapsed: !cardsExpanded }]" aria-hidden="true">
              <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                <path d="M4 10l4-4 4 4" />
              </svg>
            </span>
          </button>
        </div>

        <!-- 固定最右下角：启动游戏（强制开启） -->
        <section class="home-glass-card home-launch-dock">
          <div class="home-launch-top">
            <button
              type="button"
              class="home-launch-account"
              :title="activeAcc ? `切换账号或角色：${activeAcc.name} (${activeAcc.uid})` : '点击登录账号'"
              @click="openUserDialog($event)"
            >
              <img src="/assets/home/UI_AvatarIcon_Side_Hutao.png" width="28" height="28" alt="" />
              <div class="home-launch-account-text">
                <strong>{{ activeAcc ? activeAcc.name : '未登录账号' }}</strong>
                <small>{{ activeAcc ? `${activeAcc.server} · Lv.${activeAcc.level}` : '点击登录米哈游账号' }}</small>
              </div>
            </button>
            <button
              type="button"
              class="home-launch-setting-btn"
              title="启动选项与路径配置"
              @click="router.push('/launch-game')"
            >
              ⚙
            </button>
          </div>

          <button
            type="button"
            :class="['home-launcher-play-btn', { 'shimmer-loading shimmer-loading-bright': launching }]"
            :disabled="launching"
            @click="launchGame"
          >
            <span class="home-launcher-play-title">{{ launching ? '正在启动游戏...' : '开始游戏' }}</span>
            <span class="home-launcher-play-sub">
              {{
                launching
                  ? (launchStatusText || '正在准备启动...')
                  : (gameInstallation ? `${gameInstallation.channel} · ${gameInstallation.version || '已就绪'}` : '点击检测或配置游戏路径')
              }}
            </span>
          </button>
        </section>
      </aside>
    </div>

    <ModalDialog v-model="showAnnModal" :title="activeAnnouncement?.title || '公告详情'">
      <small v-if="activeAnnouncement?.startTime">发布时间：{{ formatDate(activeAnnouncement.startTime) }}</small>
      <CachedImg v-if="activeAnnouncement?.banner" :src="activeAnnouncement.banner" alt="" style="width: 100%; border-radius: 8px; margin: 8px 0" />
      <div v-if="activeAnnouncement?.content" style="max-height: 50vh; overflow-y: auto; line-height: 1.5" v-html="activeAnnouncement.content" />
      <p v-else>{{ activeAnnouncement?.subtitle }}</p>
      <template #footer="{ close }">
        <button type="button" class="btn btn-primary" @click="close">关闭</button>
      </template>
    </ModalDialog>
  </div>
</template>
