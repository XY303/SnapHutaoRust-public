<script setup>
import { ref, computed, watch, onMounted, onUnmounted } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { convertFileSrc } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  appState,
  showToast,
  openUserDialog,
  loadLauncherBackgrounds,
  syncAccountsFromBackend,
  runAutoSignInForAllAccounts,
} from './stores/appStore.js';
import { NAV_GROUPS } from './data/navigation.js';
import { api } from './api/index.js';
import ModalDialog from './components/ModalDialog.vue';
import ToastHost from './components/ToastHost.vue';
import UserAccountModal from './components/UserAccountModal.vue';
import AppIcon from './components/AppIcon.vue';
import IconSwap from './components/IconSwap.vue';

const route = useRoute();
const router = useRouter();

const isMaximized = ref(false);
const sidebarHovered = ref(false);
const sidebarPointerInside = ref(false);

const SIDEBAR_EXPAND_DELAY_MS = 1000;
const SIDEBAR_CLICK_EXPAND_DELAY_MS = 3000;
const SIDEBAR_COLLAPSE_DELAY_MS = 300;
const SIDEBAR_REENTER_GRACE_MS = 1500;

let sidebarExpandTimer = null;
let sidebarCollapseTimer = null;
let sidebarLastCollapsedAt = 0;

function clearSidebarTimers() {
  if (sidebarExpandTimer) {
    clearTimeout(sidebarExpandTimer);
    sidebarExpandTimer = null;
  }
  if (sidebarCollapseTimer) {
    clearTimeout(sidebarCollapseTimer);
    sidebarCollapseTimer = null;
  }
}

const inTauri = typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
const appWindow = inTauri ? getCurrentWindow() : null;
let unlistenResize = null;

const isHome = computed(() => route.name === 'home');
const sidebarPinned = computed(() => Boolean(appState.sidebarPinned));
const sidebarExpanded = computed(() => sidebarPinned.value || sidebarHovered.value);
const activeBackground = computed(
  () => appState.launcherBackgrounds[appState.launcherBgIndex] || null
);

const backgroundVideoSrc = ref('');
watch(() => activeBackground.value?.videoUrl, async (url, _, onCleanup) => {
  backgroundVideoSrc.value = '';
  if (!url) return;
  if (!inTauri) {
    backgroundVideoSrc.value = url;
    return;
  }

  let current = true;
  onCleanup(() => { current = false; });
  try {
    const path = await api.home.cacheBackgroundVideo(url);
    if (current) backgroundVideoSrc.value = convertFileSrc(path);
  } catch {
    if (current) backgroundVideoSrc.value = url;
  }
}, { immediate: true });

function onBackgroundVideoError(event) {
  if (event.target.getAttribute('src') !== backgroundVideoSrc.value) return;
  const remote = activeBackground.value?.videoUrl;
  backgroundVideoSrc.value = remote && remote !== backgroundVideoSrc.value ? remote : '';
}

function toggleSidebarPin() {
  clearSidebarTimers();
  sidebarLastCollapsedAt = 0;
  appState.sidebarPinned = !appState.sidebarPinned;
  sidebarHovered.value = false;
}

function onSidebarMouseEnter() {
  sidebarPointerInside.value = true;
  if (sidebarPinned.value) return;
  if (sidebarCollapseTimer) {
    clearTimeout(sidebarCollapseTimer);
    sidebarCollapseTimer = null;
  }
  if (sidebarHovered.value || appState.showUserDialog) return;
  if (
    sidebarLastCollapsedAt > 0 &&
    Date.now() - sidebarLastCollapsedAt <= SIDEBAR_REENTER_GRACE_MS
  ) {
    sidebarHovered.value = true;
    return;
  }
  if (sidebarExpandTimer) return;
  sidebarExpandTimer = setTimeout(() => {
    sidebarExpandTimer = null;
    if (!sidebarPinned.value && !appState.showUserDialog) {
      sidebarHovered.value = true;
    }
  }, SIDEBAR_EXPAND_DELAY_MS);
}

function onSidebarClick() {
  if (sidebarPinned.value || sidebarHovered.value || appState.showUserDialog) return;
  if (sidebarExpandTimer) {
    clearTimeout(sidebarExpandTimer);
    sidebarExpandTimer = null;
  }
  sidebarLastCollapsedAt = 0;
  sidebarExpandTimer = setTimeout(() => {
    sidebarExpandTimer = null;
    if (!sidebarPinned.value && !appState.showUserDialog) {
      sidebarHovered.value = true;
    }
  }, SIDEBAR_CLICK_EXPAND_DELAY_MS);
}

function onSidebarMouseLeave() {
  sidebarPointerInside.value = false;
  if (sidebarPinned.value || appState.showUserDialog) {
    clearSidebarTimers();
    return;
  }
  if (sidebarExpandTimer) {
    clearTimeout(sidebarExpandTimer);
    sidebarExpandTimer = null;
  }
  if (!sidebarHovered.value) return;
  if (sidebarCollapseTimer) {
    clearTimeout(sidebarCollapseTimer);
  }
  sidebarCollapseTimer = setTimeout(() => {
    sidebarCollapseTimer = null;
    if (!sidebarPinned.value && !appState.showUserDialog) {
      sidebarHovered.value = false;
      sidebarLastCollapsedAt = Date.now();
    }
  }, SIDEBAR_COLLAPSE_DELAY_MS);
}

watch(
  () => appState.showUserDialog,
  (open) => {
    if (open) {
      clearSidebarTimers();
      return;
    }
    if (!sidebarPinned.value && !sidebarPointerInside.value && sidebarHovered.value) {
      if (sidebarCollapseTimer) {
        clearTimeout(sidebarCollapseTimer);
      }
      sidebarCollapseTimer = setTimeout(() => {
        sidebarCollapseTimer = null;
        if (!sidebarPinned.value && !sidebarPointerInside.value && !appState.showUserDialog) {
          sidebarHovered.value = false;
          sidebarLastCollapsedAt = Date.now();
        }
      }, SIDEBAR_COLLAPSE_DELAY_MS);
    }
  }
);

onMounted(async () => {
  loadLauncherBackgrounds();
  syncAccountsFromBackend().then(() => {
    if (appState.settings.autoSignIn) {
      runAutoSignInForAllAccounts();
    }
  });
  if (!appWindow) return;
  try {
    isMaximized.value = await appWindow.isMaximized();
    unlistenResize = await appWindow.onResized(async () => {
      isMaximized.value = await appWindow.isMaximized();
    });
  } catch (_) {}
});

let cleanupToolbarTouchDrag = null;
let lastToolbarTap = null;

function onToolbarPointerDown(event) {
  if (!event.isPrimary || event.pointerType === 'mouse') return;
  if (event.target?.closest?.('button, a, input, select, textarea, [role="button"]')) return;

  if (cleanupToolbarTouchDrag) {
    cleanupToolbarTouchDrag();
    cleanupToolbarTouchDrag = null;
  }

  const pointerId = event.pointerId;
  const startX = event.clientX;
  const startY = event.clientY;
  let dragStarted = false;

  const detach = () => {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', onCancel);
    if (cleanupToolbarTouchDrag === detach) {
      cleanupToolbarTouchDrag = null;
    }
  };

  const onMove = (e) => {
    if (e.pointerId !== pointerId) return;
    if (Math.hypot(e.clientX - startX, e.clientY - startY) >= 6) {
      dragStarted = true;
      detach();
      lastToolbarTap = null;
      appWindow?.startDragging();
    }
  };

  const onUp = (e) => {
    if (e.pointerId !== pointerId) return;
    detach();
    if (dragStarted) return;
    const now = Date.now();
    if (
      lastToolbarTap &&
      now - lastToolbarTap.time <= 320 &&
      Math.hypot(e.clientX - lastToolbarTap.x, e.clientY - lastToolbarTap.y) <= 24
    ) {
      lastToolbarTap = null;
      toggleMaximizeWindow();
    } else {
      lastToolbarTap = { time: now, x: e.clientX, y: e.clientY };
    }
  };

  const onCancel = (e) => {
    if (e.pointerId !== pointerId) return;
    detach();
  };

  cleanupToolbarTouchDrag = detach;
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', onCancel);
}

function onResizePointerDown(dir, event) {
  if (!event.isPrimary) return;
  if (event.pointerType === 'mouse' && event.button !== 0) return;
  startResize(dir);
}

onUnmounted(() => {
  clearSidebarTimers();
  if (cleanupToolbarTouchDrag) {
    cleanupToolbarTouchDrag();
    cleanupToolbarTouchDrag = null;
  }
  if (unlistenResize) unlistenResize();
});

function minimizeWindow() {
  appWindow?.minimize();
}

function toggleMaximizeWindow() {
  appWindow?.toggleMaximize();
}

function closeWindow() {
  appWindow?.close();
}

function startResize(direction) {
  appWindow?.startResizeDragging(direction);
}

const RESIZE_EDGES = [
  'North',
  'South',
  'East',
  'West',
  'NorthWest',
  'NorthEast',
  'SouthWest',
  'SouthEast',
];

const activeAccount = computed(() =>
  appState.gameAccounts.find((a) => a.uid === appState.activeGameUid)
);

function toggleTheme() {
  appState.theme = appState.theme === 'dark' ? 'light' : 'dark';
  showToast(`已切换至${appState.theme === 'dark' ? '暗色' : '亮色'}主题`, 'info');
}

const showExternalConfirm = ref(false);
const externalConfirmOrigin = ref(null);
const pendingExternalNav = ref(null);

function isActiveNav(item) {
  return !item.externalUrl && route.name === item.id;
}

function onNavItemClick(item, event) {
  if (!item.externalUrl) {
    router.push(item.path);
    return;
  }
  const el = event?.currentTarget;
  if (el?.getBoundingClientRect) {
    const rect = el.getBoundingClientRect();
    externalConfirmOrigin.value = {
      x: rect.left + rect.width / 2,
      y: rect.top + rect.height / 2,
    };
  } else {
    externalConfirmOrigin.value = null;
  }
  pendingExternalNav.value = item;
  showExternalConfirm.value = true;
}

async function confirmOpenExternal() {
  const item = pendingExternalNav.value;
  showExternalConfirm.value = false;
  if (!item?.externalUrl) return;
  try {
    if (inTauri) {
      await api.app.openExternalWebview(
        item.externalUrl,
        item.externalTitle || item.label,
        item.windowLabel
      );
    } else {
      window.open(item.externalUrl, '_blank', 'noopener,noreferrer');
    }
  } catch (err) {
    showToast(err?.message || '打开外部窗口失败', 'error');
  }
}
</script>

<template>
  <div :class="['app-root', { maximized: isMaximized }]">
    <template v-if="appWindow && !isMaximized">
      <div
        v-for="dir in RESIZE_EDGES"
        :key="dir"
        :class="['resize-edge', dir.toLowerCase()]"
        @pointerdown.prevent="onResizePointerDown(dir, $event)"
      />
    </template>

    <header class="toolbar" data-tauri-drag-region @pointerdown="onToolbarPointerDown">
      <button
        type="button"
        :class="['toolbar-btn', { active: sidebarPinned }]"
        :title="sidebarPinned ? '取消导航栏常驻（改为鼠标悬停展开）' : '固定展开导航栏（常驻）'"
        :aria-label="sidebarPinned ? '取消固定导航栏' : '固定导航栏'"
        @click="toggleSidebarPin"
      >
        <IconSwap :active="sidebarPinned">
          <template #inactive>
            <AppIcon name="menu" :size="16" :stroke-width="1.5" />
          </template>
          <template #active>
            <AppIcon name="pin" :size="15" :stroke-width="1.5" filled />
          </template>
        </IconSwap>
      </button>
      <div class="toolbar-brand" data-tauri-drag-region @dblclick="toggleMaximizeWindow">
        <span>Snap Hutao · 胡桃工具箱</span>
        <span class="toolbar-version">0.0.1-Alpha</span>
      </div>
      <div class="toolbar-actions">
        <button
          type="button"
          class="toolbar-btn"
          :title="appState.theme === 'dark' ? '切换为亮色主题' : '切换为暗色主题'"
          aria-label="切换明暗主题"
          @click="toggleTheme"
        >
          <IconSwap :active="appState.theme === 'light'">
            <template #inactive>
              <AppIcon name="moon" :size="15" :stroke-width="1.5" />
            </template>
            <template #active>
              <AppIcon name="sun" :size="16" :stroke-width="1.5" />
            </template>
          </IconSwap>
        </button>
        <div v-if="appWindow" class="window-controls">
          <button type="button" class="win-btn" title="最小化" aria-label="最小化" @click="minimizeWindow">
            <AppIcon name="minimize" :size="13" :stroke-width="1.5" />
          </button>
          <button
            type="button"
            class="win-btn"
            :title="isMaximized ? '还原' : '最大化'"
            :aria-label="isMaximized ? '还原窗口' : '最大化窗口'"
            @click="toggleMaximizeWindow"
          >
            <AppIcon :name="isMaximized ? 'restore' : 'maximize'" :size="13" :stroke-width="1.5" />
          </button>
          <button type="button" class="win-btn close" title="关闭" aria-label="关闭窗口" @click="closeWindow">
            <AppIcon name="close" :size="13" :stroke-width="1.5" />
          </button>
        </div>
      </div>
    </header>

    <div
      :class="[
        'shell',
        {
          'is-home': isHome,
          pinned: sidebarPinned,
          unpinned: !sidebarPinned,
          expanded: sidebarExpanded,
          collapsed: !sidebarExpanded,
        },
      ]"
    >
      <!-- 全局米哈游启动器背景层：主页清晰展示，其他页面大幅模糊与减淡作氛围背景 -->
      <div :class="['home-bg-layer', { 'is-ambient': !isHome }]" aria-hidden="true">
        <Transition name="bg-fade">
          <video
            v-if="backgroundVideoSrc"
            :key="`v-${backgroundVideoSrc}`"
            class="home-bg-media loaded"
            :src="backgroundVideoSrc"
            @error="onBackgroundVideoError"
            :poster="activeBackground.backgroundUrl || undefined"
            autoplay
            loop
            muted
            playsinline
          />
          <img
            v-else-if="activeBackground?.backgroundUrl"
            :key="`i-${activeBackground.backgroundUrl}`"
            :src="activeBackground.backgroundUrl"
            :class="['home-bg-media', { loaded: appState.launcherBgLoaded }]"
            alt=""
            @load="appState.launcherBgLoaded = true"
          />
        </Transition>
        <div class="home-bg-scrim" />
      </div>

      <aside
        :class="[
          'sidebar',
          'floating',
          {
            pinned: sidebarPinned,
            expanded: sidebarExpanded,
            collapsed: !sidebarExpanded,
          },
        ]"
        @mouseenter="onSidebarMouseEnter"
        @mousemove="onSidebarMouseEnter"
        @mouseleave="onSidebarMouseLeave"
        @click="onSidebarClick"
      >
        <nav class="sidebar-nav" aria-label="主导航">
          <div v-for="group in NAV_GROUPS" :key="group.id">
            <h2 v-if="group.title" class="nav-group-title">
              <span>{{ group.title }}</span>
            </h2>
            <ul>
              <li v-for="item in group.items" :key="item.id">
                <button
                  type="button"
                  :class="['nav-item', { active: isActiveNav(item) }]"
                  :title="item.wip ? `${item.label}（开发中）` : item.label"
                  @click="onNavItemClick(item, $event)"
                >
                  <img :src="item.icon" width="22" height="22" alt="" />
                  <span class="nav-label">{{ item.label }}</span>
                  <span v-if="item.wip" class="nav-wip-badge">开发中</span>
                </button>
              </li>
            </ul>
          </div>
        </nav>

        <div class="sidebar-footer">
          <button
            type="button"
            :class="['sidebar-footer-btn', { active: appState.showUserDialog }]"
            title="账号与角色管理"
            aria-haspopup="menu"
            :aria-expanded="appState.showUserDialog"
            @click.stop="openUserDialog($event)"
          >
            <span class="avatar-circle">{{ activeAccount ? activeAccount.name.slice(0, 1) : '游' }}</span>
            <span class="sidebar-footer-label">
              {{ activeAccount ? `${activeAccount.name} · ${activeAccount.uid}` : '未登录' }}
            </span>
            <span class="sidebar-chevron" aria-hidden="true">
              <AppIcon name="chevron-right" :size="14" :stroke-width="1.5" directional />
            </span>
          </button>

          <button
            type="button"
            :class="['sidebar-footer-btn', { active: route.name === 'settings' }]"
            title="设置"
            @click="router.push('/settings')"
          >
            <span class="avatar-circle" aria-hidden="true">
              <AppIcon name="settings" :size="15" :stroke-width="1.5" />
            </span>
            <span class="sidebar-footer-label">设置</span>
          </button>
        </div>
      </aside>

      <main :class="['main-viewport', { 'is-home': isHome }]" tabindex="0">
        <router-view v-slot="{ Component }">
          <Transition name="page-fade" mode="out-in">
            <KeepAlive>
              <Suspense>
                <component :is="Component" />
                <template #fallback>
                  <div class="page-container">
                    <div class="skeleton-grid">
                      <div class="skeleton-box" />
                      <div class="skeleton-box" />
                      <div class="skeleton-box" />
                    </div>
                  </div>
                </template>
              </Suspense>
            </KeepAlive>
          </Transition>
        </router-view>
      </main>
    </div>

    <ModalDialog
      v-model="showExternalConfirm"
      title="即将跳转外站"
      :origin="externalConfirmOrigin"
    >
      <p class="external-confirm-lead">
        即将打开外部站点，该站点不由本工具开发者负责：
        <strong>{{ pendingExternalNav?.externalTitle || pendingExternalNav?.label }}</strong>
      </p>
      <p class="external-confirm-url">
        {{ pendingExternalNav?.externalUrl }}
      </p>
      <template #footer="{ close }">
        <button type="button" class="btn" @click="close">取消</button>
        <button type="button" class="btn btn-primary" @click="confirmOpenExternal">确认打开</button>
      </template>
    </ModalDialog>

    <UserAccountModal v-model="appState.showUserDialog" />
    <ToastHost />
  </div>
</template>

<style scoped>
.external-confirm-lead {
  margin: 0 0 var(--space-2);
  max-width: 72ch;
  line-height: var(--leading-body);
  text-wrap: pretty;
}

.external-confirm-url {
  margin: 0;
  color: var(--text-muted);
  overflow-wrap: break-word;
  word-break: break-all;
  font-size: var(--text-sm);
}
</style>
