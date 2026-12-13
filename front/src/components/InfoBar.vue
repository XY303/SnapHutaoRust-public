<script setup>
import { computed } from 'vue';

const props = defineProps({
  tone: { type: String, default: 'info' },
  title: String,
  message: String,
  closable: { type: Boolean, default: true },
});
defineEmits(['close']);

const iconChar = computed(() => ({ success: '✓', info: 'i', warning: '!' }[props.tone] || 'i'));
</script>

<template>
  <div :class="['infobar', tone]" role="status">
    <span class="infobar-icon" aria-hidden="true">{{ iconChar }}</span>
    <div>
      <strong v-if="title">{{ title }}</strong>
      <small v-if="message" class="page-header-subtitle">{{ message }}</small>
    </div>
    <button v-if="closable" type="button" class="infobar-close" title="关闭" @click="$emit('close')">×</button>
  </div>
</template>
