<script setup>
import { ref } from 'vue';

const props = defineProps({
  icon: String,
  title: { type: String, required: true },
  description: String,
  defaultExpanded: Boolean,
});

const expanded = ref(Boolean(props.defaultExpanded));
const rootEl = ref(null);

defineExpose({
  expand() {
    expanded.value = true;
  },
  collapse() {
    expanded.value = false;
  },
  get el() {
    return rootEl.value;
  },
});
</script>

<template>
  <div ref="rootEl" :class="['setting-card', { expanded }]">
    <button type="button" class="setting-row setting-expander-head" @click="expanded = !expanded">
      <div class="setting-row-left">
        <div v-if="icon" class="setting-row-icon" aria-hidden="true">{{ icon }}</div>
        <div>
          <div class="setting-row-title">{{ title }}</div>
          <div v-if="description" class="setting-row-desc">{{ description }}</div>
        </div>
      </div>
      <span class="setting-expander-chevron" aria-hidden="true">
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
          <path d="M4 6l4 4 4-4" />
        </svg>
      </span>
    </button>
    <div class="setting-expander-body">
      <div class="setting-expander-inner">
        <slot />
      </div>
    </div>
  </div>
</template>
