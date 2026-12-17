<script setup>
import { ref } from 'vue';
import AppIcon from './AppIcon.vue';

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
    <button
      type="button"
      class="setting-row setting-expander-head"
      :aria-expanded="expanded ? 'true' : 'false'"
      @click="expanded = !expanded"
    >
      <div class="setting-row-left">
        <div v-if="icon" class="setting-row-icon" aria-hidden="true">
          <AppIcon :name="icon" :size="17" :stroke-width="2" />
        </div>
        <div>
          <div class="setting-row-title">{{ title }}</div>
          <div v-if="description" class="setting-row-desc">{{ description }}</div>
        </div>
      </div>
      <span class="setting-expander-chevron" aria-hidden="true">
        <AppIcon name="chevron-down" :size="14" :stroke-width="2" />
      </span>
    </button>
    <div class="setting-expander-body">
      <div class="setting-expander-inner">
        <slot />
      </div>
    </div>
  </div>
</template>
