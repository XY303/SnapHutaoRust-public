import { reactive, watch } from 'vue';
import { api, BackendError } from '../api/index.js';
import {
  rgbToHsl,
  hslToRgb,
  pickInverseTextColor,
  adjustHslForContrast,
} from '../utils/contrast.js';

const STORAGE_KEY = 'snaphutao.vue.state.v1';
const HOME_CARDS_VERSION = 2;

const DEFAULT_HOME_CARDS = [
  { id: 'daily-note', title: '实时便笺', visible: true },
  { id: 'diary', title: '旅行者札记', visible: true },
  { id: 'sign-in', title: '米游社签到', visible: true },
  { id: 'gacha', title: '保底计数', visible: false },
  { id: 'calendar', title: '周历与材料', visible: false },
  { id: 'launch-game', title: '启动游戏', visible: true, locked: true },
];

function normalizeHomeCards(cards, version) {
  if (version !== HOME_CARDS_VERSION || !Array.isArray(cards)) {
    return DEFAULT_HOME_CARDS.map((c) => ({ ...c }));
  }
  const byId = new Map(cards.filter((c) => c && c.id).map((c) => [c.id, c]));
  const result = [];
  for (const item of cards) {
    if (!item || !item.id || item.id === 'launch-game') continue;
    const def = DEFAULT_HOME_CARDS.find((d) => d.id === item.id);
    if (!def) continue;
    result.push({
      id: def.id,
      title: def.title,
      visible: Boolean(item.visible),
    });
  }
  for (const def of DEFAULT_HOME_CARDS) {
    if (def.id === 'launch-game') continue;
    if (!byId.has(def.id)) {
      result.push({ ...def });
    }
  }
  result.push({ id: 'launch-game', title: '启动游戏', visible: true, locked: true });
  return result;
}

const defaultState = {
  theme: 'dark',
  sidebarPinned: false,
  activeGameUid: '',
  gameAccounts: [],
  users: [],
  signedInToday: false,
  signInDays: 0,
  backgroundTasks: [],
  homeCardsVersion: HOME_CARDS_VERSION,
  homeCardsCollapsed: false,
  homeCards: DEFAULT_HOME_CARDS.map((c) => ({ ...c })),
  settings: {
    autoCheckUpdate: true,
    launchAtStartup: false,
    elevateOnStartup: false,
    material: 'Acrylic',
    language: 'zh-CN',
    closeBehavior: '最小化到系统托盘',
    calendarTimezone: 'UTC+8 (亚洲/天空岛)',
    announcementServer: 'cn_gf01',
    notificationPosition: 'smart',
    hotkeyOverlay: 'Ctrl + Shift + O',
    compactWebViewOpacity: 92,
    unlockFps: true,
    targetFps: 120,
    uigfVersion: 'UIGF v4.0',
    geetestCustomUrl: '',
    domainMode: '默认直连',
    autoSignIn: false,
  },
  notificationCollapsed: false,
  showUserDialog: false,
  userDialogOrigin: null,
  userDialogAnchorEl: null,
  toasts: [],
  launcherBackgrounds: [],
  launcherBgIndex: 0,
  launcherBgLoaded: false,
};

function loadState() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      const validAccounts = Array.isArray(parsed.gameAccounts)
        ? parsed.gameAccounts.filter((a) => Boolean(a && a.aid))
        : [];
      return {
        ...defaultState,
        ...parsed,
        homeCardsVersion: HOME_CARDS_VERSION,
        homeCardsCollapsed: Boolean(parsed.homeCardsCollapsed),
        homeCards: normalizeHomeCards(parsed.homeCards, parsed.homeCardsVersion),
        gameAccounts: validAccounts,
        activeGameUid: validAccounts.some((a) => a.uid === parsed.activeGameUid)
          ? parsed.activeGameUid
          : (validAccounts[0]?.uid || ''),
        settings: { ...defaultState.settings, ...(parsed.settings || {}) },
        sidebarPinned: Boolean(parsed.sidebarPinned),
        toasts: [],
        userDialogOrigin: null,
        userDialogAnchorEl: null,
        launcherBackgrounds: [],
        launcherBgIndex: 0,
        launcherBgLoaded: false,
      };
    }
  } catch (_) {}
  return { ...defaultState };
}

export const appState = reactive(loadState());

const sampledAccentCache = new Map();
let currentSampledHsl = null;

function applySampledAccent(hsl, theme) {
  if (!hsl || typeof document === 'undefined') return;
  const isLight = theme === 'light';
  const s = Math.min(isLight ? 0.72 : 0.8, Math.max(isLight ? 0.46 : 0.5, hsl.s));
  const l = isLight ? 0.52 : 0.56;
  const lHover = isLight ? 0.45 : 0.64;
  const [r, g, b] = hslToRgb(hsl.h, s, l);
  const [hr, hg, hb] = hslToRgb(hsl.h, s, lHover);
  const onAccent = pickInverseTextColor({ r, g, b }, '#0e1720', '#ffffff');
  const textSurface = isLight ? { r: 248, g: 250, b: 255 } : { r: 20, g: 24, b: 36 };
  const textRgb = adjustHslForContrast({ h: hsl.h, s, l }, textSurface, 4.5, !isLight);
  const rootStyle = document.documentElement.style;
  rootStyle.setProperty('--accent', `rgb(${r}, ${g}, ${b})`);
  rootStyle.setProperty('--accent-hover', `rgb(${hr}, ${hg}, ${hb})`);
  rootStyle.setProperty('--accent-text', `rgb(${textRgb.r}, ${textRgb.g}, ${textRgb.b})`);
  rootStyle.setProperty('--on-accent', onAccent);
  rootStyle.setProperty('--accent-soft', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.13 : 0.18})`);
  rootStyle.setProperty('--accent-border', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.34 : 0.48})`);
  rootStyle.setProperty('--sidebar-item-active-bg', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.14 : 0.24})`);
  rootStyle.setProperty('--sidebar-item-active-border', `rgba(${r}, ${g}, ${b}, ${isLight ? 0.38 : 0.54})`);
}

function extractHslFromDataUrl(dataUrl) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const w = 48;
        const h = 27;
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext('2d', { willReadFrequently: true });
        if (!ctx) return resolve(null);
        ctx.drawImage(img, 0, 0, w, h);
        const { data } = ctx.getImageData(0, 0, w, h);
        const bins = Array.from({ length: 24 }, () => ({ weight: 0, hSum: 0, sSum: 0, lSum: 0 }));
        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] < 200) continue;
          const hsl = rgbToHsl(data[i], data[i + 1], data[i + 2]);
          if (hsl.l < 0.14 || hsl.l > 0.88 || hsl.s < 0.16) continue;
          const weight = hsl.s * (1 - Math.abs(hsl.l - 0.52) * 1.35);
          if (weight <= 0) continue;
          const idx = Math.min(23, Math.floor(hsl.h / 15));
          bins[idx].weight += weight;
          bins[idx].hSum += hsl.h * weight;
          bins[idx].sSum += hsl.s * weight;
          bins[idx].lSum += hsl.l * weight;
        }
        let best = null;
        for (const bin of bins) {
          if (bin.weight > 0 && (!best || bin.weight > best.weight)) {
            best = bin;
          }
        }
        if (!best) return resolve(null);
        resolve({
          h: best.hSum / best.weight,
          s: best.sSum / best.weight,
          l: best.lSum / best.weight,
        });
      } catch (_) {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = dataUrl;
  });
}

export async function syncAccentFromActiveBackground() {
  const active = appState.launcherBackgrounds[appState.launcherBgIndex];
  const url = active?.backgroundUrl;
  if (!url) return;
  if (sampledAccentCache.has(url)) {
    currentSampledHsl = sampledAccentCache.get(url);
    applySampledAccent(currentSampledHsl, appState.theme);
    return;
  }
  try {
    const dataUrl = await api.home.fetchBackgroundDataUrl(url);
    const hsl = await extractHslFromDataUrl(dataUrl);
    if (hsl) {
      sampledAccentCache.set(url, hsl);
      currentSampledHsl = hsl;
      applySampledAccent(hsl, appState.theme);
    }
  } catch (_) {}
}

export function applyTheme(theme, { suppressTransitions = true } = {}) {
  const nextTheme = theme === 'light' ? 'light' : 'dark';
  const currentTheme = document.documentElement.dataset.theme;
  const changed = currentTheme !== nextTheme;

  let styleEl = null;
  if (suppressTransitions && changed && typeof document !== 'undefined' && document.head) {
    styleEl = document.createElement('style');
    styleEl.append(document.createTextNode('*,*::before,*::after{transition:none !important}'));
    document.head.append(styleEl);
  }

  document.documentElement.dataset.theme = nextTheme;
  if (currentSampledHsl) {
    applySampledAccent(currentSampledHsl, nextTheme);
  }

  if (styleEl) {
    void document.body?.offsetHeight;
    requestAnimationFrame(() => {
      requestAnimationFrame(() => styleEl.remove());
    });
  }
}

applyTheme(appState.theme, { suppressTransitions: false });

watch(
  () => ({
    ...appState,
    toasts: undefined,
    userDialogOrigin: undefined,
    userDialogAnchorEl: undefined,
    launcherBackgrounds: undefined,
    launcherBgIndex: undefined,
    launcherBgLoaded: undefined,
  }),
  (val) => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(val));
    } catch (_) {}
    const nextTheme = val.theme === 'light' ? 'light' : 'dark';
    if (document.documentElement.dataset.theme !== nextTheme) {
      applyTheme(nextTheme);
    }
  },
  { deep: true }
);

let collapseTimer = null;
let collapseDuration = 5000;
let notificationHovered = false;
const toastTimers = new Map();

function clearCollapseTimer() {
  if (collapseTimer) {
    clearTimeout(collapseTimer);
    collapseTimer = null;
  }
}

function clearToastTimer(id) {
  const entry = toastTimers.get(id);
  if (!entry) return;
  if (entry.timerId !== null) {
    clearTimeout(entry.timerId);
  }
  toastTimers.delete(id);
}

function clearAllToastTimers() {
  for (const entry of toastTimers.values()) {
    if (entry.timerId !== null) {
      clearTimeout(entry.timerId);
    }
  }
  toastTimers.clear();
}

function startToastTimer(id, ms) {
  clearToastTimer(id);
  const safeMs = Math.max(0, ms);
  const timerId = setTimeout(() => {
    toastTimers.delete(id);
    dismissToast(id);
  }, safeMs);
  toastTimers.set(id, { timerId, remainingMs: safeMs, startedAt: Date.now() });
}

function hasPersistentToasts() {
  return appState.toasts.some((t) => t.persistent);
}

export function pauseNotificationCollapse() {
  notificationHovered = true;
  clearCollapseTimer();
  const now = Date.now();
  for (const entry of toastTimers.values()) {
    if (entry.timerId !== null) {
      clearTimeout(entry.timerId);
      entry.timerId = null;
      entry.remainingMs = Math.max(800, entry.remainingMs - (now - entry.startedAt));
      entry.startedAt = 0;
    }
  }
}

export function resumeNotificationCollapse() {
  notificationHovered = false;
  clearCollapseTimer();
  for (const [id, entry] of Array.from(toastTimers.entries())) {
    if (entry.timerId === null) {
      startToastTimer(id, entry.remainingMs);
    }
  }
  if (!appState.notificationCollapsed && hasPersistentToasts() && collapseDuration > 0) {
    collapseTimer = setTimeout(() => {
      appState.notificationCollapsed = true;
      collapseTimer = null;
    }, collapseDuration);
  }
}

export function showToast(message, tone = 'info', duration = 5000, options = {}) {
  const id = `t-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
  const now = new Date();
  const time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}:${String(now.getSeconds()).padStart(2, '0')}`;
  const normalizedTone = tone === 'error' ? 'danger' : tone;
  const persistent =
    typeof options?.persistent === 'boolean'
      ? options.persistent
      : normalizedTone === 'warning' || normalizedTone === 'danger';

  appState.toasts.unshift({
    id,
    message,
    tone: normalizedTone,
    time,
    persistent,
    leaving: false,
  });
  if (appState.toasts.length > 8) {
    const removed = appState.toasts.pop();
    if (removed?.id) clearToastTimer(removed.id);
  }

  if (!persistent && duration > 0) {
    if (notificationHovered) {
      toastTimers.set(id, { timerId: null, remainingMs: duration, startedAt: 0 });
    } else {
      startToastTimer(id, duration);
    }
  }

  appState.notificationCollapsed = false;
  collapseDuration = duration;
  clearCollapseTimer();
  if (duration > 0 && !notificationHovered && hasPersistentToasts()) {
    collapseTimer = setTimeout(() => {
      appState.notificationCollapsed = true;
      collapseTimer = null;
    }, duration);
  }
}

export function openUserDialog(eventOrEl = null) {
  const target = eventOrEl?.currentTarget || eventOrEl?.target || eventOrEl;
  const anchorEl = target && typeof target.getBoundingClientRect === 'function' ? target : null;
  if (appState.showUserDialog && anchorEl && appState.userDialogAnchorEl === anchorEl) {
    appState.showUserDialog = false;
    appState.userDialogAnchorEl = null;
    return;
  }
  appState.userDialogAnchorEl = anchorEl;
  if (anchorEl) {
    const rect = anchorEl.getBoundingClientRect();
    appState.userDialogOrigin = {
      x: rect.left + rect.width / 2,
      y: rect.top + rect.height / 2,
    };
  } else {
    appState.userDialogOrigin = null;
  }
  appState.showUserDialog = true;
}

export function dismissToast(id) {
  clearToastTimer(id);
  const idx = appState.toasts.findIndex((t) => t.id === id);
  if (idx !== -1) appState.toasts.splice(idx, 1);
  if (appState.toasts.length === 0) {
    clearCollapseTimer();
    appState.notificationCollapsed = false;
  }
}

export function clearToasts() {
  clearAllToastTimers();
  clearCollapseTimer();
  appState.toasts.splice(0, appState.toasts.length);
  appState.notificationCollapsed = false;
}

export function formatRegionName(region) {
  const map = {
    cn_gf01: '天空岛',
    cn_qd01: '世界树',
    os_usa: 'America',
    os_euro: 'Europe',
    os_asia: 'Asia',
    os_cht: 'TW/HK/MO',
  };
  return map[region] || region;
}

export async function syncAccountsFromBackend() {
  try {
    const users = await api.account.listUsers();
    appState.users = users;
    const flat = [];
    let activeUid = null;
    for (const u of users) {
      for (const g of u.gameAccounts || []) {
        flat.push({
          uid: g.uid,
          name: g.nickname || u.nickname,
          server: formatRegionName(g.region),
          region: g.region,
          level: g.level,
          isOversea: g.isOversea,
          aid: u.aid,
        });
        if (g.isActive) activeUid = g.uid;
      }
    }
    appState.gameAccounts = flat;
    appState.activeGameUid = activeUid || flat[0]?.uid || '';
  } catch (e) {
    if (!(e instanceof BackendError && e.code === 'NOT_IN_TAURI')) {
      console.warn('同步账号列表失败:', e);
    }
  }
}

let autoSignInRunning = false;

export async function runAutoSignInForAllAccounts({ force = false } = {}) {
  if ((!force && !appState.settings.autoSignIn) || autoSignInRunning) return;
  autoSignInRunning = true;
  try {
    if (appState.gameAccounts.length === 0) {
      await syncAccountsFromBackend();
    }
    const accounts = [...appState.gameAccounts];
    if (accounts.length === 0) return;

    const signedNames = [];
    const failed = [];

    for (const acc of accounts) {
      if (!acc?.uid) continue;
      const displayName = acc.name || acc.uid;
      try {
        const status = await api.home.getSignInStatus(acc.uid, true);
        if (status?.signedToday) {
          if (acc.uid === appState.activeGameUid) {
            appState.signedInToday = true;
            appState.signInDays = status.totalDays ?? appState.signInDays;
          }
          continue;
        }
        const res = await api.home.signIn(acc.uid, true);
        signedNames.push(displayName);
        if (acc.uid === appState.activeGameUid) {
          appState.signedInToday = Boolean(res?.signedToday ?? true);
          if (typeof res?.totalDays === 'number') {
            appState.signInDays = res.totalDays;
          }
        }
      } catch (e) {
        if (e instanceof BackendError && e.code === 'NOT_IN_TAURI') {
          return;
        }
        failed.push({
          name: displayName,
          reason: e?.message || '签到失败',
        });
      }
    }

    if (signedNames.length === 0 && failed.length === 0) {
      return;
    }
    if (failed.length === 0) {
      showToast(`自动签到完成：${signedNames.join('、')}`, 'success');
    } else if (signedNames.length > 0) {
      showToast(
        `自动签到完成 ${signedNames.length} 个，失败 ${failed.length} 个（${failed[0].name}：${failed[0].reason}）`,
        'warning'
      );
    } else {
      showToast(`自动签到失败：${failed[0].name}（${failed[0].reason}）`, 'danger');
    }
  } finally {
    autoSignInRunning = false;
  }
}

let bgLoadingPromise = null;

export async function loadLauncherBackgrounds(force = false) {
  if (!force && appState.launcherBackgrounds.length > 0) {
    return appState.launcherBackgrounds;
  }
  if (bgLoadingPromise) return bgLoadingPromise;
  bgLoadingPromise = (async () => {
    try {
      const list = await api.home.listLauncherBackgrounds();
      if (Array.isArray(list) && list.length > 0) {
        appState.launcherBackgrounds = list;
        if (appState.launcherBgIndex >= list.length) {
          appState.launcherBgIndex = 0;
        }
        syncAccentFromActiveBackground();
      }
    } catch (_) {} finally {
      bgLoadingPromise = null;
    }
    return appState.launcherBackgrounds;
  })();
  return bgLoadingPromise;
}

export function selectLauncherBackground(idx) {
  const len = appState.launcherBackgrounds.length;
  if (!len) return;
  const next = (idx + len) % len;
  if (next === appState.launcherBgIndex) return;
  appState.launcherBgLoaded = false;
  appState.launcherBgIndex = next;
  syncAccentFromActiveBackground();
}
