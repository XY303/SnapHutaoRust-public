<script setup>
import { appState } from '../stores/appStore.js';
import ModalDialog from './ModalDialog.vue';

defineProps({ modelValue: Boolean });
defineEmits(['update:modelValue']);
</script>

<template>
  <ModalDialog
    :model-value="modelValue"
    title="游戏悬浮窗预览 (OverlayView)"
    @update:model-value="$emit('update:modelValue', $event)"
  >
    <div class="inset overlay-preview-panel">
      <div class="kv-item overlay-preview-head">
        <strong>原神 · 实时状态悬浮层</strong>
        <span class="badge badge-success">已连接进程</span>
      </div>
      <div class="kv-list">
        <div class="inset kv-item"><small>当前帧率</small><strong>119 FPS</strong></div>
        <div class="inset kv-item"><small>原粹树脂</small><strong>81 / 200</strong></div>
        <div class="inset kv-item"><small>快捷键</small><strong>{{ appState.settings.hotkeyOverlay }}</strong></div>
      </div>
    </div>
    <small>提示：可在「设置 → 热键与小窗」中自定义呼出快捷键与透明度。</small>
    <template #footer="{ close }">
      <button type="button" class="btn btn-primary" @click="close">关闭</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
.overlay-preview-panel {
  padding: 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.overlay-preview-head {
  padding: 2px 4px;
}
</style>
