<script setup>
import { ref, computed, watch, nextTick, onMounted, onUnmounted } from 'vue';
import { useRoute } from 'vue-router';
import { listen } from '@tauri-apps/api/event';
import {
  appState,
  showToast,
  syncAccountsFromBackend,
  formatRegionName,
  runAutoSignInForAllAccounts,
} from '../stores/appStore.js';
import { api, BackendError } from '../api/index.js';
import ModalDialog from './ModalDialog.vue';
import ToggleSwitch from './ToggleSwitch.vue';

const props = defineProps({ modelValue: Boolean });
const emit = defineEmits(['update:modelValue']);

const route = useRoute();
const viewMode = ref('list'); // 'list' | 'add'
const serverRegion = ref('cn'); // 'cn' | 'os'
const loginTab = ref('qr'); // 'qr' | 'sms' | 'password' | 'thirdParty' | 'cookie'
const loading = ref(false);
const refreshingAid = ref(null);
const menuRef = ref(null);
const menuStyle = ref({});

const isPopoverVisible = computed(() => props.modelValue && viewMode.value === 'list');
const isAddModalVisible = computed(() => props.modelValue && viewMode.value === 'add');

// 扫码登录状态
const qrSession = ref(null);
const qrStatus = ref('idle'); // 'idle' | 'created' | 'scanned' | 'expired' | 'error'
const qrStatusText = ref('');
let qrTimer = null;

// 短信登录状态
const smsMobile = ref('');
const smsCode = ref('');
const smsActionType = ref('');
const smsAigis = ref(null);
const smsCooldown = ref(0);
let smsCooldownTimer = null;

// 国际服密码与第三方登录状态
const osAccount = ref('');
const osPassword = ref('');
const osAigis = ref(null);
const osVerify = ref(null);
const osVerifyInfo = ref(null); // { riskTicket, actionTicket, email }
const osEmailCode = ref('');
const osThirdPartyCreds = ref(null); // { thirdpartyType, token }
const pendingVerifyMode = ref('password'); // 'password' | 'thirdParty'
const showOsPassword = ref(false);
let pendingGeetestAction = null; // 'sms' | 'oversea' | 'overseaEmail'
let unlistenGeetest = null;
let unlistenThirdParty = null;

// Cookie 登录状态
const rawCookie = ref('');
const showCookieHint = ref(false);

const hasAccounts = computed(() => appState.users.length > 0 || appState.gameAccounts.length > 0);

const loginMethodOptions = computed(() =>
  serverRegion.value === 'cn'
    ? [
        { value: 'qr', label: '米游社扫码' },
        { value: 'sms', label: '短信验证码' },
        { value: 'cookie', label: 'Cookie / SToken' },
      ]
    : [
        { value: 'password', label: '邮箱密码' },
        { value: 'thirdParty', label: '第三方 WebView' },
        { value: 'cookie', label: 'Cookie / SToken' },
      ]
);

const cookieValidation = computed(() => {
  const txt = rawCookie.value;
  if (!txt.trim()) return { ok: false, hint: '' };
  const hasUid = /(stuid|account_id|account_id_v2|ltuid|ltuid_v2)=/i.test(txt);
  const hasToken = /(stoken|stoken_v2|ltoken|ltoken_v2|cookie_token|cookie_token_v2)=/i.test(txt);
  if (hasUid && hasToken) return { ok: true, hint: '已识别到账号 ID 与凭据字段' };
  if (!hasUid) return { ok: false, hint: '缺少 stuid / account_id 字段' };
  return { ok: false, hint: '缺少 stoken / ltoken / cookie_token 字段' };
});

function stopQrPolling() {
  if (qrTimer) {
    clearInterval(qrTimer);
    qrTimer = null;
  }
}

function stopSmsCooldown() {
  if (smsCooldownTimer) {
    clearInterval(smsCooldownTimer);
    smsCooldownTimer = null;
  }
}

watch(serverRegion, (reg) => {
  stopQrPolling();
  if (reg === 'cn') {
    loginTab.value = 'qr';
    if (props.modelValue && viewMode.value === 'add') startQrLogin();
  } else {
    loginTab.value = 'password';
  }
});

watch(loginTab, (tab) => {
  if (tab === 'qr' && props.modelValue && viewMode.value === 'add') {
    startQrLogin();
  } else {
    stopQrPolling();
  }
});

function closeMenu() {
  emit('update:modelValue', false);
}

function updateMenuPosition() {
  if (typeof window === 'undefined') return;
  const anchorEl = appState.userDialogAnchorEl;
  const rect = anchorEl && anchorEl.isConnected ? anchorEl.getBoundingClientRect() : null;
  const menuWidth = Math.min(340, window.innerWidth - 24);

  if (!rect) {
    menuStyle.value = {
      left: '76px',
      bottom: '16px',
      transformOrigin: 'left bottom',
    };
    return;
  }

  if (anchorEl.closest('.sidebar')) {
    const left = Math.min(rect.right + 10, window.innerWidth - menuWidth - 12);
    const bottom = Math.max(12, window.innerHeight - rect.bottom);
    menuStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(bottom)}px`,
      transformOrigin: 'left bottom',
    };
    return;
  }

  const left = Math.max(12, Math.min(rect.left, window.innerWidth - menuWidth - 12));
  const spaceBelow = window.innerHeight - rect.bottom - 16;
  const spaceAbove = rect.top - 52;
  if (spaceBelow >= 260 || spaceBelow >= spaceAbove) {
    const top = Math.max(44, rect.bottom + 8);
    menuStyle.value = {
      left: `${Math.round(left)}px`,
      top: `${Math.round(top)}px`,
      transformOrigin: 'top left',
    };
  } else {
    const bottom = Math.max(12, window.innerHeight - rect.top + 8);
    menuStyle.value = {
      left: `${Math.round(left)}px`,
      bottom: `${Math.round(bottom)}px`,
      transformOrigin: 'bottom left',
    };
  }
}

function onDocumentPointerDown(event) {
  const target = event.target;
  if (menuRef.value && menuRef.value.contains(target)) return;
  if (appState.userDialogAnchorEl && appState.userDialogAnchorEl.contains(target)) return;
  closeMenu();
}

function onMenuKeydown(event) {
  if (event.key === 'Escape' && isPopoverVisible.value) {
    closeMenu();
  }
}

let menuListenersAttached = false;
let sidebarResizeObserver = null;

function observeSidebarAnchor() {
  if (sidebarResizeObserver) {
    sidebarResizeObserver.disconnect();
    sidebarResizeObserver = null;
  }
  const sidebarEl = appState.userDialogAnchorEl?.closest?.('.sidebar');
  if (sidebarEl && typeof ResizeObserver !== 'undefined') {
    sidebarResizeObserver = new ResizeObserver(() => {
      updateMenuPosition();
    });
    sidebarResizeObserver.observe(sidebarEl);
  }
}

function attachMenuListeners() {
  if (menuListenersAttached || typeof window === 'undefined') return;
  window.addEventListener('resize', updateMenuPosition);
  document.addEventListener('pointerdown', onDocumentPointerDown);
  document.addEventListener('keydown', onMenuKeydown);
  observeSidebarAnchor();
  menuListenersAttached = true;
}

function detachMenuListeners() {
  if (sidebarResizeObserver) {
    sidebarResizeObserver.disconnect();
    sidebarResizeObserver = null;
  }
  if (!menuListenersAttached || typeof window === 'undefined') return;
  window.removeEventListener('resize', updateMenuPosition);
  document.removeEventListener('pointerdown', onDocumentPointerDown);
  document.removeEventListener('keydown', onMenuKeydown);
  menuListenersAttached = false;
}

function onToggleAutoSignIn(enabled) {
  appState.settings.autoSignIn = enabled;
  if (enabled) {
    showToast('已开启启动自动签到', 'info');
    runAutoSignInForAllAccounts();
  } else {
    showToast('已关闭启动自动签到', 'info');
  }
}

watch(
  () => props.modelValue,
  async (open) => {
    if (open) {
      await syncAccountsFromBackend();
      if (!hasAccounts.value) {
        openAddWizard();
      } else {
        viewMode.value = 'list';
        await nextTick();
        updateMenuPosition();
      }
    } else {
      stopQrPolling();
      appState.userDialogAnchorEl = null;
    }
  }
);

watch(
  isPopoverVisible,
  async (visible) => {
    if (visible) {
      await nextTick();
      updateMenuPosition();
      attachMenuListeners();
    } else {
      detachMenuListeners();
    }
  },
  { immediate: true }
);

watch(
  () => appState.userDialogAnchorEl,
  async () => {
    if (isPopoverVisible.value) {
      await nextTick();
      observeSidebarAnchor();
      updateMenuPosition();
    }
  }
);

watch(
  () => route.fullPath,
  () => {
    if (isPopoverVisible.value) {
      closeMenu();
    }
  }
);

onMounted(async () => {
  if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
    try {
      unlistenGeetest = await listen('account:geetest_verified', async (event) => {
        const aigis = event?.payload?.aigis;
        if (!aigis) return;
        if (pendingGeetestAction === 'sms') {
          smsAigis.value = aigis;
          pendingGeetestAction = null;
          showToast('人机验证已完成，正在重新发送验证码...', 'success');
          await sendSmsCaptcha();
        } else if (pendingGeetestAction === 'oversea') {
          osAigis.value = aigis;
          pendingGeetestAction = null;
          showToast('人机验证已完成，正在重新登录...', 'success');
          await submitOverseaPasswordLogin();
        } else if (pendingGeetestAction === 'overseaEmail') {
          pendingGeetestAction = null;
          showToast('人机验证已完成，正在发送邮箱验证码...', 'success');
          await sendOverseaEmailCode(aigis);
        }
      });

      unlistenThirdParty = await listen('account:third_party_token', async (event) => {
        const { thirdpartyType, token } = event?.payload || {};
        if (!thirdpartyType || !token) return;
        osThirdPartyCreds.value = { thirdpartyType, token };
        osVerify.value = null;
        pendingVerifyMode.value = 'thirdParty';
        await submitOverseaThirdPartyLogin();
      });
    } catch (_) {}
  }
});

onUnmounted(() => {
  detachMenuListeners();
  stopQrPolling();
  stopSmsCooldown();
  if (unlistenGeetest) unlistenGeetest();
  if (unlistenThirdParty) unlistenThirdParty();
});

function openAddWizard() {
  viewMode.value = 'add';
  if (serverRegion.value === 'cn' && loginTab.value === 'qr') {
    startQrLogin();
  }
}

function backToList() {
  stopQrPolling();
  viewMode.value = 'list';
}

async function switchAccount(acc) {
  try {
    await api.account.setActiveGameAccount(acc.uid);
    appState.activeGameUid = acc.uid;
    showToast(`已切换游戏账号：${acc.name} (${acc.uid})`, 'success');
    emit('update:modelValue', false);
  } catch (e) {
    if (e instanceof BackendError && e.code === 'NOT_IN_TAURI') {
      appState.activeGameUid = acc.uid;
      emit('update:modelValue', false);
    } else {
      showToast(e.message || '切换账号失败', 'danger');
    }
  }
}

async function removeUser(aid) {
  try {
    await api.account.removeUser(aid);
    await syncAccountsFromBackend();
    showToast('已移除账号', 'success');
    if (!hasAccounts.value) openAddWizard();
  } catch (e) {
    showToast(e.message || '移除账号失败', 'danger');
  }
}

async function refreshUser(aid) {
  try {
    loading.value = true;
    refreshingAid.value = aid;
    await api.account.refreshUser(aid);
    await syncAccountsFromBackend();
    showToast('账号凭据与角色列表已刷新', 'success');
  } catch (e) {
    showToast(e.message || '刷新失败', 'danger');
  } finally {
    loading.value = false;
    refreshingAid.value = null;
  }
}

async function startQrLogin() {
  stopQrPolling();
  qrSession.value = null;
  qrStatus.value = 'idle';
  qrStatusText.value = '正在生成二维码...';
  try {
    const session = await api.account.createQrLogin();
    qrSession.value = session;
    qrStatus.value = 'created';
    qrStatusText.value = '请使用米游社 App 扫描二维码';
    qrTimer = setInterval(async () => {
      try {
        const res = await api.account.queryQrLogin(session.ticket);
        if (res.status === 'scanned') {
          qrStatus.value = 'scanned';
          qrStatusText.value = '已扫码，请在手机端确认登录';
        } else if (res.status === 'confirmed') {
          stopQrPolling();
          await syncAccountsFromBackend();
          showToast('米游社扫码登录成功！', 'success');
          viewMode.value = 'list';
        } else if (res.status === 'expired') {
          stopQrPolling();
          qrStatus.value = 'expired';
          qrStatusText.value = '二维码已过期，请点击刷新';
        }
      } catch (err) {
        stopQrPolling();
        qrStatus.value = 'error';
        qrStatusText.value = err.message || '扫码状态查询失败';
      }
    }, 2000);
  } catch (e) {
    qrStatus.value = 'error';
    qrStatusText.value = e.message || '创建扫码会话失败';
  }
}

function startCooldownTimer() {
  stopSmsCooldown();
  smsCooldown.value = 60;
  smsCooldownTimer = setInterval(() => {
    smsCooldown.value -= 1;
    if (smsCooldown.value <= 0) {
      smsCooldown.value = 0;
      stopSmsCooldown();
    }
  }, 1000);
}

async function sendSmsCaptcha() {
  if (!smsMobile.value.trim()) {
    showToast('请输入中国大陆手机号', 'warning');
    return;
  }
  try {
    loading.value = true;
    const usedAigis = smsAigis.value;
    smsAigis.value = null;
    const res = await api.account.createLoginCaptcha(smsMobile.value.trim(), usedAigis);
    if (res.requiresCaptcha) {
      if (!res.aigis) {
        showToast('触发安全验证，但未返回验证参数', 'warning');
        return;
      }
      pendingGeetestAction = 'sms';
      showToast('触发安全验证，请在弹出的人机验证窗口中完成验证', 'warning');
      await api.account.openGeetestWebview(res.aigis, false);
      return;
    }
    smsActionType.value = res.actionType;
    smsAigis.value = res.aigis;
    startCooldownTimer();
    showToast('短信验证码已发送', 'success');
  } catch (e) {
    showToast(e.message || '发送验证码失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function submitSmsLogin() {
  if (!smsMobile.value.trim() || !smsCode.value.trim()) {
    showToast('请输入手机号与短信验证码', 'warning');
    return;
  }
  try {
    loading.value = true;
    await api.account.loginByMobileCaptcha(
      smsActionType.value || 'login',
      smsMobile.value.trim(),
      smsCode.value.trim(),
      smsAigis.value
    );
    await syncAccountsFromBackend();
    showToast('短信验证码登录成功！', 'success');
    smsCode.value = '';
    viewMode.value = 'list';
  } catch (e) {
    showToast(e.message || '登录失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function submitOverseaPasswordLogin() {
  if (!osAccount.value.trim() || !osPassword.value) {
    showToast('请输入国际服账号与密码', 'warning');
    return;
  }
  try {
    loading.value = true;
    const usedAigis = osAigis.value;
    osAigis.value = null;
    const res = await api.account.loginByPasswordOversea(
      osAccount.value.trim(),
      osPassword.value,
      usedAigis,
      osVerify.value
    );
    if (res.requiresVerify) {
      if (res.aigis) {
        pendingGeetestAction = 'oversea';
        showToast('触发人机验证，请在弹出窗口中完成验证', 'warning');
        await api.account.openGeetestWebview(res.aigis, true);
      } else if (res.verify) {
        pendingVerifyMode.value = 'password';
        osVerifyInfo.value = await api.account.parseOverseaVerify(res.verify);
        osEmailCode.value = '';
        showToast(`需要邮箱验证 (${osVerifyInfo.value.email})，请发送并输入验证码`, 'warning');
      } else {
        showToast('触发安全风控，但未返回可用验证参数', 'danger');
      }
      return;
    }
    await syncAccountsFromBackend();
    showToast('国际服账号登录成功！', 'success');
    osPassword.value = '';
    osAigis.value = null;
    osVerify.value = null;
    osVerifyInfo.value = null;
    viewMode.value = 'list';
  } catch (e) {
    showToast(e.message || '国际服登录失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function sendOverseaEmailCode(aigis = null) {
  if (!osVerifyInfo.value) return;
  try {
    loading.value = true;
    const res = await api.account.sendOverseaEmailCaptcha(osVerifyInfo.value.actionTicket, aigis);
    if (res.requiresCaptcha) {
      if (!res.aigis) {
        showToast('发送邮箱验证码触发风控，但未返回人机参数', 'warning');
        return;
      }
      pendingGeetestAction = 'overseaEmail';
      showToast('发送邮箱验证码需要人机验证，请在弹出窗口中完成', 'warning');
      await api.account.openGeetestWebview(res.aigis, true);
      return;
    }
    showToast(`验证码已发送至 ${osVerifyInfo.value.email}`, 'success');
  } catch (e) {
    showToast(e.message || '发送邮箱验证码失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function confirmOverseaEmailVerify() {
  if (!osVerifyInfo.value || !osEmailCode.value.trim()) {
    showToast('请输入 6 位邮箱验证码', 'warning');
    return;
  }
  try {
    loading.value = true;
    osVerify.value = await api.account.submitOverseaEmailCaptcha(
      osVerifyInfo.value.actionTicket,
      osEmailCode.value.trim(),
      osVerifyInfo.value.riskTicket
    );
    if (pendingVerifyMode.value === 'thirdParty') {
      await submitOverseaThirdPartyLogin();
    } else {
      await submitOverseaPasswordLogin();
    }
  } catch (e) {
    showToast(e.message || '邮箱验证失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function submitOverseaThirdPartyLogin() {
  if (!osThirdPartyCreds.value) return;
  try {
    loading.value = true;
    const { thirdpartyType, token } = osThirdPartyCreds.value;
    const res = await api.account.loginByThirdPartyOversea(thirdpartyType, token, osVerify.value);
    if (res.requiresVerify && res.verify) {
      pendingVerifyMode.value = 'thirdParty';
      osVerifyInfo.value = await api.account.parseOverseaVerify(res.verify);
      osEmailCode.value = '';
      loginTab.value = 'password';
      showToast(`需要邮箱验证 (${osVerifyInfo.value.email})，请发送并输入验证码`, 'warning');
      return;
    }
    await syncAccountsFromBackend();
    showToast('国际服第三方登录成功！', 'success');
    osThirdPartyCreds.value = null;
    osVerify.value = null;
    osVerifyInfo.value = null;
    viewMode.value = 'list';
  } catch (e) {
    showToast(e.message || '第三方登录失败', 'danger');
  } finally {
    loading.value = false;
  }
}

async function submitCookieLogin() {
  if (!rawCookie.value.trim()) {
    showToast('请粘贴包含 stoken / stuid 的 Cookie', 'warning');
    return;
  }
  try {
    loading.value = true;
    await api.account.addUserByCookie(rawCookie.value.trim(), serverRegion.value === 'os');
    await syncAccountsFromBackend();
    showToast('Cookie 登录成功！', 'success');
    rawCookie.value = '';
    viewMode.value = 'list';
  } catch (e) {
    showToast(e.message || 'Cookie 导入失败', 'danger');
  } finally {
    loading.value = false;
  }
}

const THIRD_PARTY_PROVIDERS = [
  { id: 'google', label: 'Google 账号登录', kind: 'google' },
  { id: 'apple', label: 'Apple ID 登录', kind: 'apple' },
  { id: 'facebook', label: 'Facebook 登录', kind: 'facebook' },
  { id: 'twitter', label: 'X / Twitter 登录', kind: 'twitter' },
];

async function openThirdPartyWebview(provider) {
  try {
    await api.account.openThirdPartyWebview(provider.kind);
    showToast(`请在弹出窗口中完成 ${provider.label}`, 'info');
  } catch (e) {
    showToast(e.message || '无法打开第三方登录窗口', 'danger');
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="account-menu-pop">
      <div
        v-if="isPopoverVisible"
        ref="menuRef"
        class="account-popover-menu"
        role="menu"
        aria-label="账号与角色选择"
        :style="menuStyle"
      >
        <div class="account-menu-header">
          <div class="account-menu-title-wrap">
            <strong class="account-menu-title">账号与角色</strong>
            <span v-if="hasAccounts" class="account-menu-subtitle">
              {{ appState.gameAccounts.length }} 个角色
            </span>
          </div>
          <button
            type="button"
            class="icon-action-btn primary"
            title="添加账号"
            aria-label="添加账号"
            @click="openAddWizard"
          >
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 5v14M5 12h14" />
            </svg>
          </button>
        </div>

        <div class="account-menu-body">
          <div v-if="!hasAccounts" class="empty-state account-menu-empty">
            <div class="avatar-circle" style="width: 44px; height: 44px; font-size: 18px">旅</div>
            <strong>尚未登录米哈游 / HoYoLAB 账号</strong>
            <small>登录后可同步祈愿记录、查看实时便笺、进行米游社每日签到</small>
            <button type="button" class="btn btn-primary btn-sm icon-text-btn" @click="openAddWizard">
              <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 5v14M5 12h14" />
              </svg>
              <span>立即添加账号</span>
            </button>
          </div>

          <template v-else>
            <div v-for="user in appState.users" :key="user.aid" class="account-menu-group">
              <div class="account-menu-user">
                <div class="account-menu-user-info">
                  <div class="avatar-circle account-menu-avatar">{{ (user.nickname || '旅').slice(0, 1) }}</div>
                  <div class="account-menu-user-meta">
                    <div class="account-menu-user-name">
                      <span class="account-menu-user-nick">{{ user.nickname }}</span>
                      <span class="badge">{{ user.isOversea ? '国际服' : '国服' }}</span>
                    </div>
                    <div class="account-menu-user-id">通行证 ID：{{ user.aid }}</div>
                  </div>
                </div>
                <div class="account-menu-actions">
                  <button
                    type="button"
                    class="icon-action-btn"
                    :disabled="loading || refreshingAid === user.aid"
                    title="刷新账号凭据与角色列表"
                    aria-label="刷新账号"
                    @click="refreshUser(user.aid)"
                  >
                    <svg
                      :class="{ 'anim-spin': refreshingAid === user.aid }"
                      viewBox="0 0 24 24"
                      width="15"
                      height="15"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="1.8"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      aria-hidden="true"
                    >
                      <path d="M21 12a9 9 0 1 1-2.64-6.36" />
                      <path d="M21 3v6h-6" />
                    </svg>
                  </button>
                  <button
                    type="button"
                    class="icon-action-btn danger"
                    title="移除账号"
                    aria-label="移除账号"
                    @click="removeUser(user.aid)"
                  >
                    <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                      <path d="M3 6h18" />
                      <path d="M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2" />
                      <path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" />
                      <path d="M10 11v6M14 11v6" />
                    </svg>
                  </button>
                </div>
              </div>

              <div v-if="(user.gameAccounts || []).length" class="account-menu-roles">
                <button
                  v-for="role in user.gameAccounts || []"
                  :key="role.uid"
                  type="button"
                  role="menuitemradio"
                  :aria-checked="role.uid === appState.activeGameUid"
                  :class="['account-menu-role', { active: role.uid === appState.activeGameUid }]"
                  :title="role.uid === appState.activeGameUid ? '当前使用中的角色' : `点击切换至 ${role.nickname}`"
                  @click="role.uid !== appState.activeGameUid && switchAccount({ uid: role.uid, name: role.nickname })"
                >
                  <div class="account-menu-role-info">
                    <strong>{{ role.nickname }}</strong>
                    <small>
                      UID {{ role.uid }} · {{ formatRegionName(role.region) }} · Lv.{{ role.level }}
                    </small>
                  </div>
                  <span
                    v-if="role.uid === appState.activeGameUid"
                    class="account-menu-check"
                    title="当前使用"
                    aria-hidden="true"
                  >
                    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                      <path d="M5 12.5l4.5 4.5L19 7.5" />
                    </svg>
                  </span>
                </button>
              </div>
            </div>
          </template>
        </div>

        <div class="account-menu-footer">
          <div
            class="account-menu-footer-label"
            title="启动应用时自动为全部已登录角色执行每日签到"
          >
            <svg
              viewBox="0 0 24 24"
              width="15"
              height="15"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <rect x="3" y="4" width="18" height="18" rx="2.5" />
              <path d="M16 2v4M8 2v4M3 10h18" />
              <path d="M9 16l2 2 4-4" />
            </svg>
            <span>启动自动签到</span>
          </div>
          <ToggleSwitch
            :model-value="appState.settings.autoSignIn"
            aria-label="启动自动签到"
            @update:model-value="onToggleAutoSignIn"
          />
        </div>
      </div>
    </Transition>
  </Teleport>

  <ModalDialog
    :model-value="isAddModalVisible"
    title="添加米哈游 / HoYoLAB 账号"
    dialog-class="login-fixed"
    :origin="appState.userDialogOrigin"
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <!-- 添加账号向导：左侧两列（地区 SVG + 登录方式 SVG）+ 右侧登录面板 -->
    <div class="login-layout">
      <!-- 第一列：登录地区 (miHoYo / HoYoLAB SVG Logo) -->
      <div class="login-col" role="tablist" aria-label="登录地区">
        <button
          type="button"
          :class="['login-nav-btn', { active: serverRegion === 'cn' }]"
          title="国服 (米游社 / miHoYo)"
          aria-label="国服 (米游社)"
          @click="serverRegion = 'cn'"
        >
          <!-- miHoYo / 米游社 Logo SVG -->
          <svg viewBox="0 0 64 64" width="28" height="28" fill="none" aria-hidden="true">
            <g transform="rotate(-12 32 34)">
              <rect x="17" y="8" width="11" height="21" rx="5.5" fill="#ffffff" stroke="#0099ff" stroke-width="3" />
              <rect x="21" y="13" width="3.5" height="11" rx="1.75" fill="#5ce1ff" />
              <rect x="36" y="8" width="11" height="21" rx="5.5" fill="#ffffff" stroke="#0099ff" stroke-width="3" />
              <rect x="40" y="13" width="3.5" height="11" rx="1.75" fill="#5ce1ff" />
              <rect x="10" y="25" width="44" height="30" rx="14" fill="#ffffff" stroke="#0099ff" stroke-width="3" />
              <rect x="22" y="36" width="4.5" height="9" rx="2.25" fill="#0099ff" />
              <rect x="37.5" y="36" width="4.5" height="9" rx="2.25" fill="#0099ff" />
            </g>
          </svg>
        </button>

        <button
          type="button"
          :class="['login-nav-btn', { active: serverRegion === 'os' }]"
          title="国际服 (HoYoLAB)"
          aria-label="国际服 (HoYoLAB)"
          @click="serverRegion = 'os'"
        >
          <!-- HoYoLAB Logo SVG -->
          <svg viewBox="0 0 64 64" width="28" height="28" fill="none" aria-hidden="true">
            <g transform="rotate(-10 32 32)">
              <path
                d="M14 21C14 14.5 19.5 11.5 23.5 15.5L26 18H38L40.5 15.5C44.5 11.5 50 14.5 50 21V39C50 44.5 45.5 49 40 49H24C18.5 49 14 44.5 14 39V21Z"
                fill="#5b7cff"
              />
              <rect x="19" y="25" width="26" height="17" rx="8.5" fill="#ffffff" />
              <rect x="25" y="30" width="4" height="7.5" rx="2" fill="#3a52b5" />
              <rect x="35" y="30" width="4" height="7.5" rx="2" fill="#3a52b5" />
              <path d="M22 49C22 53 26 55 29 52" stroke="#3a52b5" stroke-width="4.5" stroke-linecap="round" />
              <path d="M42 49V53.5" stroke="#3a52b5" stroke-width="4.5" stroke-linecap="round" />
            </g>
          </svg>
        </button>
      </div>

      <!-- 第二列：登录方式 (SVG 图标) -->
      <div class="login-col" role="tablist" aria-label="登录方式">
        <button
          v-for="opt in loginMethodOptions"
          :key="opt.value"
          type="button"
          :class="['login-nav-btn', { active: loginTab === opt.value }]"
          :title="opt.label"
          :aria-label="opt.label"
          @click="loginTab = opt.value"
        >
          <!-- 扫码 -->
          <svg v-if="opt.value === 'qr'" viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="3" y="3" width="7" height="7" rx="1.5" />
            <rect x="14" y="3" width="7" height="7" rx="1.5" />
            <rect x="3" y="14" width="7" height="7" rx="1.5" />
            <path d="M14 14h3v3h-3zM18 18h3v3h-3zM14 20h2M20 14v2" />
          </svg>
          <!-- 短信验证码 -->
          <svg v-else-if="opt.value === 'sms'" viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="6" y="2.5" width="12" height="19" rx="2.5" />
            <path d="M10 18h4M9.5 8.5h5M9.5 11.5h3.5" />
          </svg>
          <!-- 邮箱密码 -->
          <svg v-else-if="opt.value === 'password'" viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <rect x="4" y="10.5" width="16" height="10" rx="2" />
            <path d="M8 10.5V7a4 4 0 0 1 8 0v3.5" />
            <circle cx="12" cy="15.5" r="1.2" fill="currentColor" />
          </svg>
          <!-- 第三方 WebView -->
          <svg v-else-if="opt.value === 'thirdParty'" viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="9" />
            <path d="M3.5 9h17M3.5 15h17M12 3a13 13 0 0 1 0 18M12 3a13 13 0 0 0 0 18" />
          </svg>
          <!-- Cookie / SToken -->
          <svg v-else viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 3a9 9 0 1 0 9 9 3.5 3.5 0 0 1-3.5-3.5A3.5 3.5 0 0 1 14 5a3.5 3.5 0 0 1-2-2z" />
            <circle cx="8.5" cy="10.5" r="1" fill="currentColor" />
            <circle cx="10.5" cy="15.5" r="1" fill="currentColor" />
            <circle cx="15" cy="13.5" r="1" fill="currentColor" />
          </svg>
        </button>
      </div>

      <!-- 第三列：右侧登录选项内容 -->
      <div class="login-stage">
        <!-- 1. 扫码登录 -->
        <template v-if="loginTab === 'qr'">
          <div class="login-qr-wrap">
            <div v-if="qrSession?.qrSvg" class="login-qr-box" v-html="qrSession.qrSvg" />
            <div style="display: flex; align-items: center; justify-content: center; gap: 8px; flex-wrap: wrap; flex-shrink: 0">
              <span
                :class="[
                  'badge',
                  qrStatus === 'scanned' ? 'badge-success' : qrStatus === 'expired' || qrStatus === 'error' ? 'badge-warning' : 'badge-accent',
                ]"
              >
                {{ qrStatusText }}
              </span>
              <button
                type="button"
                class="icon-action-btn"
                title="刷新二维码"
                aria-label="刷新二维码"
                @click="startQrLogin"
              >
                <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M21 12a9 9 0 1 1-2.64-6.36" />
                  <path d="M21 3v6h-6" />
                </svg>
              </button>
            </div>
          </div>
        </template>

        <!-- 2. 短信验证码登录 -->
        <template v-else-if="loginTab === 'sms'">
          <input v-model="smsMobile" type="text" class="input" placeholder="输入中国大陆手机号 (+86)" />
          <div class="chip-group">
            <input
              v-model="smsCode"
              type="text"
              class="input"
              placeholder="6 位短信验证码"
              style="flex: 1"
              @keyup.enter="submitSmsLogin"
            />
            <button
              type="button"
              class="btn btn-sm"
              :disabled="loading || smsCooldown > 0"
              @click="sendSmsCaptcha"
            >
              {{ smsCooldown > 0 ? `${smsCooldown}s 后重发` : '发送验证码' }}
            </button>
          </div>
          <button type="button" class="btn btn-primary" :disabled="loading" @click="submitSmsLogin">
            {{ loading ? '登录中...' : '确认登录' }}
          </button>
        </template>

        <!-- 3. 国际服邮箱密码登录 -->
        <template v-else-if="loginTab === 'password'">
          <template v-if="osVerifyInfo">
            <div class="badge badge-warning">安全风险验证：{{ osVerifyInfo.email }}</div>
            <div class="chip-group">
              <input
                v-model="osEmailCode"
                type="text"
                class="input"
                placeholder="6 位邮箱验证码"
                style="flex: 1"
                @keyup.enter="confirmOverseaEmailVerify"
              />
              <button type="button" class="btn btn-sm" :disabled="loading" @click="sendOverseaEmailCode()">
                发送验证码
              </button>
            </div>
            <div class="chip-group">
              <button type="button" class="btn" @click="osVerifyInfo = null">返回</button>
              <button type="button" class="btn btn-primary" style="flex: 1" :disabled="loading" @click="confirmOverseaEmailVerify">
                {{ loading ? '验证中...' : '验证并登录' }}
              </button>
            </div>
          </template>
          <template v-else>
            <input v-model="osAccount" type="text" class="input" placeholder="HoYoLAB 邮箱或用户名" />
            <div class="chip-group">
              <input
                v-model="osPassword"
                :type="showOsPassword ? 'text' : 'password'"
                class="input"
                placeholder="密码"
                style="flex: 1"
                @keyup.enter="submitOverseaPasswordLogin"
              />
              <button
                type="button"
                class="icon-action-btn"
                :title="showOsPassword ? '隐藏密码' : '显示密码'"
                :aria-label="showOsPassword ? '隐藏密码' : '显示密码'"
                @click="showOsPassword = !showOsPassword"
              >
                <svg v-if="showOsPassword" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M17.94 17.94A10.94 10.94 0 0 1 12 18c-6.5 0-10-6-10-6a18.5 18.5 0 0 1 5.06-5.94" />
                  <path d="M9.9 4.24A10.94 10.94 0 0 1 12 4c6.5 0 10 6 10 6a18.5 18.5 0 0 1-2.16 3.19" />
                  <path d="M14.12 14.12a3 3 0 1 1-4.24-4.24" />
                  <path d="M3 3l18 18" />
                </svg>
                <svg v-else viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6z" />
                  <circle cx="12" cy="12" r="3" />
                </svg>
              </button>
            </div>
            <button type="button" class="btn btn-primary" :disabled="loading" @click="submitOverseaPasswordLogin">
              {{ loading ? '登录中...' : '登录国际服账号' }}
            </button>
          </template>
        </template>

        <!-- 4. 国际服第三方 WebView 登录 -->
        <template v-else-if="loginTab === 'thirdParty'">
          <small style="color: var(--text-secondary)">点击下方渠道将在内置 WebView 中打开官方登录页：</small>
          <div class="auto-grid" style="grid-template-columns: repeat(2, minmax(0, 1fr))">
            <button
              v-for="p in THIRD_PARTY_PROVIDERS"
              :key="p.id"
              type="button"
              class="btn"
              @click="openThirdPartyWebview(p)"
            >
              {{ p.label }}
            </button>
          </div>
        </template>

        <!-- 5. Cookie / SToken 导入 -->
        <template v-else-if="loginTab === 'cookie'">
          <textarea
            v-model="rawCookie"
            rows="4"
            class="input"
            :placeholder="serverRegion === 'os' ? '粘贴 HoYoLAB Cookie (ltuid_v2=...; ltoken_v2=...; cookie_token_v2=...)' : '粘贴米游社 Cookie (stuid=...; stoken=...; mid=...)'"
          />
          <div class="kv-item">
            <small v-if="cookieValidation.hint" :class="cookieValidation.ok ? 'badge badge-success' : 'badge badge-warning'">
              {{ cookieValidation.hint }}
            </small>
            <button type="button" class="btn btn-ghost btn-sm" style="margin-left: auto" @click="showCookieHint = !showCookieHint">
              {{ showCookieHint ? '收起格式说明' : '查看格式说明' }}
            </button>
          </div>
          <small v-if="showCookieHint" style="color: var(--text-secondary); line-height: 1.5">
            支持包含 <code>stuid</code> / <code>account_id</code> 与 <code>stoken</code> / <code>ltoken</code> / <code>cookie_token</code> 的分号分隔 Cookie 字符串；国服仅需 <code>stuid</code> + <code>stoken</code> + <code>mid</code> 即可自动换取完整凭据。
          </small>
          <button type="button" class="btn btn-primary" :disabled="loading || !cookieValidation.ok" @click="submitCookieLogin">
            {{ loading ? '验证中...' : '导入并验证' }}
          </button>
        </template>
      </div>
    </div>

    <template #footer="{ close }">
      <button v-if="hasAccounts" type="button" class="btn icon-text-btn" style="margin-right: auto" @click="backToList">
        <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M19 12H5" />
          <path d="M12 19l-7-7 7-7" />
        </svg>
        <span>返回账号列表</span>
      </button>
      <button type="button" class="btn" @click="close">关闭</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
.account-popover-menu {
  position: fixed;
  z-index: 85;
  width: min(340px, calc(100vw - 24px));
  max-height: min(480px, calc(100vh - 80px));
  display: flex;
  flex-direction: column;
  background: var(--bg-glass-strong);
  backdrop-filter: blur(22px) saturate(160%);
  -webkit-backdrop-filter: blur(22px) saturate(160%);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
  will-change: transform, opacity;
}

.account-menu-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 12px 10px 14px;
  border-bottom: 1px solid var(--border-subtle);
  flex-shrink: 0;
}

.account-menu-title-wrap {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.account-menu-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-primary);
}

.account-menu-subtitle {
  font-size: 11px;
  color: var(--text-muted);
}

.account-menu-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.account-menu-empty {
  padding: 18px 12px;
}

.account-menu-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
  border-radius: var(--radius-md);
  background: var(--bg-inset);
  border: 1px solid var(--border-subtle);
}

.account-menu-user {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 2px 4px;
}

.account-menu-user-info {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
  flex: 1;
}

.account-menu-avatar {
  width: 30px;
  height: 30px;
  font-size: 13px;
  flex-shrink: 0;
}

.account-menu-user-meta {
  min-width: 0;
  flex: 1;
}

.account-menu-user-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
}

.account-menu-user-nick {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.account-menu-user-id {
  font-size: 11px;
  color: var(--text-muted);
  margin-top: 1px;
}

.account-menu-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.icon-action-btn {
  width: 28px;
  height: 28px;
  padding: 0;
  border-radius: var(--radius-sm);
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
  transition:
    background var(--dur-fast) var(--ease-out),
    border-color var(--dur-fast) var(--ease-out),
    color var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.icon-action-btn:hover:not(:disabled) {
  background: var(--sidebar-item-hover-bg);
  border-color: var(--border-default);
  color: var(--text-primary);
}

.icon-action-btn:active:not(:disabled) {
  transform: scale(0.94);
}

.icon-action-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.icon-action-btn.primary {
  background: var(--accent-soft);
  border-color: var(--accent-border);
  color: var(--accent);
}

.icon-action-btn.primary:hover:not(:disabled) {
  background: var(--accent);
  border-color: var(--accent);
  color: #ffffff;
}

.icon-action-btn.danger:hover:not(:disabled) {
  background: var(--danger-soft);
  border-color: var(--danger);
  color: var(--danger);
}

.icon-text-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.account-menu-roles {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.account-menu-role {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--border-subtle);
  background: var(--bg-card);
  color: var(--text-primary);
  text-align: left;
  cursor: pointer;
  transition:
    background var(--dur-fast) var(--ease-out),
    border-color var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.account-menu-role:hover:not(.active) {
  background: var(--bg-card-hover);
  border-color: var(--border-strong);
}

.account-menu-role:active:not(.active) {
  transform: scale(0.99);
}

.account-menu-role.active {
  cursor: default;
  background: var(--accent-soft);
  border-color: var(--accent-border);
}

.account-menu-role-info {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.account-menu-role-info strong {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.account-menu-role-info small {
  font-size: 11px;
  color: var(--text-secondary);
}

.account-menu-check {
  color: var(--accent);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}

.account-menu-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 14px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-inset);
  flex-shrink: 0;
}

.account-menu-footer-label {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  font-weight: 500;
  color: var(--text-primary);
}

.account-menu-footer-label svg {
  color: var(--text-secondary);
  flex-shrink: 0;
}

.account-menu-pop-enter-active,
.account-menu-pop-leave-active {
  transition:
    opacity var(--dur-fast) var(--ease-out),
    transform var(--dur-fast) var(--ease-out);
}

.account-menu-pop-enter-from,
.account-menu-pop-leave-to {
  opacity: 0;
  transform: scale(0.96) translateY(4px);
}
</style>
