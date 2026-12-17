<script setup>
import { computed } from 'vue';
import AppIcon from './AppIcon.vue';

const props = defineProps({
  tone: { type: String, default: 'info' },
  title: String,
  message: String,
  closable: { type: Boolean, default: true },
});
defineEmits(['close']);

const iconName = computed(() => ({
  success: 'check',
  info: 'info',
  warning: 'alert-triangle',
}[props.tone] || 'info'));
</script>

<template>
  <div :class="['infobar', tone]" role="status">
    <span class="infobar-icon" aria-hidden="true">
      <AppIcon :name="iconName" :size="13" :stroke-width="2.5" />
    </span>
    <div>
      <strong v-if="title">{{ title }}</strong>
      <small v-if="message" class="page-header-subtitle">{{ message }}</small>
    </div>
    <button v-if="closable" type="button" class="infobar-close" title="关闭" aria-label="关闭" @click="$emit('close')">
      <AppIcon name="close" :size="14" :stroke-width="2" />
    </button>
  </div>
</template>
