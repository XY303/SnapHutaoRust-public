<script setup>
import { computed } from 'vue';
import { useRoute } from 'vue-router';
import {
  appState,
  dismissToast,
  clearToasts,
  pauseNotificationCollapse,
  resumeNotificationCollapse,
} from '../stores/appStore.js';

const route = useRoute();
const badgeMap = { success: '✓', warning: '!', danger: '×', info: 'i' };

function toneClass(tone) {
  return tone === 'info' ? 'badge-accent' : `badge-${tone}`;
}

const resolvedPosition = computed(() => {
  const mode = appState.settings.notificationPosition || 'smart';
  if (mode === 'smart') {
    return route.name === 'home' ? 'top-left' : 'bottom-right';
  }
  return mode;
});

const posClass = computed(() => `pos-${resolvedPosition.value}`);
const count = computed(() => appState.toasts.length);
</script>

<template>
  <Transition name="notify-host">
    <aside
      v-if="count > 0"
      :class="['notify-host', posClass, { collapsed: appState.notificationCollapsed, 'sidebar-pinned': appState.sidebarPinned }]"
      aria-label="系统通知"
      @mouseenter="pauseNotificationCollapse"
      @mouseleave="resumeNotificationCollapse"
    >
      <Transition name="notify-panel" mode="out-in">
        <!-- 折叠态：半透明小方块 -->
        <button
          v-if="appState.notificationCollapsed"
          key="collapsed"
          type="button"
          class="notify-square"
          :title="`展开通知 (${count})`"
          @click="appState.notificationCollapsed = false"
        >
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9" />
            <path d="M13.73 21a2 2 0 0 1-3.46 0" />
          </svg>
          <span class="notify-square-badge">{{ count }}</span>
        </button>

        <!-- 展开态：半透明可折叠通知列表 -->
        <div v-else key="expanded" class="notify-shell">
          <div class="notify-header">
            <button
              type="button"
              class="notify-toggle"
              title="折叠通知"
              @click="appState.notificationCollapsed = true"
            >
              <span class="notify-dot" />
              <strong class="notify-title">通知 ({{ count }})</strong>
              <span class="notify-chevron" aria-hidden="true">
                <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M4 6l4 4 4-4" />
                </svg>
              </span>
            </button>
            <button
              type="button"
              class="notify-clear"
              title="清空全部通知"
              @click="clearToasts"
            >
              清空
            </button>
          </div>

          <TransitionGroup name="notify-item" tag="div" class="notify-list">
            <div
              v-for="t in appState.toasts"
              :key="t.id"
              class="notify-item"
            >
              <span :class="['badge', toneClass(t.tone)]">{{ badgeMap[t.tone] || 'i' }}</span>
              <div class="notify-body">
                <span class="notify-msg">{{ t.message }}</span>
                <small v-if="t.time" class="notify-time">{{ t.time }}</small>
              </div>
              <button
                type="button"
                class="notify-dismiss"
                title="关闭"
                @click="dismissToast(t.id)"
              >
                ×
              </button>
            </div>
          </TransitionGroup>
        </div>
      </Transition>
    </aside>
  </Transition>
</template>
