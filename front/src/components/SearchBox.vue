<script setup>
import AppIcon from './AppIcon.vue';

defineProps({
  modelValue: { type: String, default: '' },
  placeholder: { type: String, default: '搜索...' },
  ariaLabel: { type: String, default: '' },
});
defineEmits(['update:modelValue']);
</script>

<template>
  <div class="search-box">
    <span class="search-box-icon" aria-hidden="true">
      <AppIcon name="search" :size="14" :stroke-width="1.5" />
    </span>
    <input
      type="text"
      class="input"
      :value="modelValue"
      :placeholder="placeholder"
      :aria-label="ariaLabel || placeholder"
      @input="$emit('update:modelValue', $event.target.value)"
    />
    <button
      v-if="modelValue"
      type="button"
      class="search-box-clear"
      title="清除"
      aria-label="清除搜索"
      @click="$emit('update:modelValue', '')"
    >
      <AppIcon name="close" :size="12" :stroke-width="2" />
    </button>
  </div>
</template>
