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
import AppIcon from './AppIcon.vue';

const route = useRoute();
const iconMap = {
  success: 'check',
  warning: 'alert-triangle',
  danger: 'alert-circle',
  info: 'info',
};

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
          :aria-label="`展开通知 (${count})`"
          @click="appState.notificationCollapsed = false"
        >
          <AppIcon name="bell" :size="18" :stroke-width="2" />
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
                <AppIcon name="chevron-down" :size="13" :stroke-width="2" />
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
              <span :class="['badge', 'notify-tone-badge', toneClass(t.tone)]" aria-hidden="true">
                <AppIcon :name="iconMap[t.tone] || 'info'" :size="12" :stroke-width="2.5" />
              </span>
              <div class="notify-body">
                <span class="notify-msg">{{ t.message }}</span>
                <small v-if="t.time" class="notify-time">{{ t.time }}</small>
              </div>
              <button
                type="button"
                class="notify-dismiss"
                title="关闭"
                aria-label="关闭通知"
                @click="dismissToast(t.id)"
              >
                <AppIcon name="close" :size="13" :stroke-width="2" />
              </button>
            </div>
          </TransitionGroup>
        </div>
      </Transition>
    </aside>
  </Transition>
</template>

<style scoped>
.notify-tone-badge {
  width: 20px;
  height: 20px;
  padding: 0;
  justify-content: center;
  flex-shrink: 0;
}
</style>
