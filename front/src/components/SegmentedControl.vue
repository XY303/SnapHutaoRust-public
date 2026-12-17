<script setup>
import { ref, watch, onMounted, onUnmounted, nextTick } from 'vue';

const props = defineProps({
  options: { type: Array, required: true },
  modelValue: { type: [String, Number], required: true },
});
defineEmits(['update:modelValue']);

const containerRef = ref(null);
const ready = ref(false);
const indicatorStyle = ref({
  width: '0px',
  transform: 'translateX(0px)',
  opacity: 0,
});

let resizeObserver = null;

function updateIndicator() {
  const container = containerRef.value;
  if (!container) return;
  const idx = props.options.findIndex((opt) => opt.value === props.modelValue);
  const tabs = container.querySelectorAll('[role="tab"]');
  const activeEl = idx >= 0 ? tabs[idx] : null;
  if (!activeEl) {
    indicatorStyle.value = { width: '0px', transform: 'translateX(0px)', opacity: 0 };
    return;
  }
  indicatorStyle.value = {
    width: `${activeEl.offsetWidth}px`,
    transform: `translateX(${activeEl.offsetLeft}px)`,
    opacity: 1,
  };
}

watch(
  [() => props.modelValue, () => props.options],
  () => {
    updateIndicator();
  },
  { flush: 'post', deep: true }
);

onMounted(async () => {
  await nextTick();
  updateIndicator();
  if (typeof ResizeObserver !== 'undefined' && containerRef.value) {
    resizeObserver = new ResizeObserver(updateIndicator);
    resizeObserver.observe(containerRef.value);
  }
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      ready.value = true;
    });
  });
});

onUnmounted(() => {
  if (resizeObserver) {
    resizeObserver.disconnect();
    resizeObserver = null;
  }
});
</script>

<template>
  <div ref="containerRef" class="segmented" role="tablist">
    <div :class="['segmented-indicator', { ready }]" :style="indicatorStyle" aria-hidden="true" />
    <button
      v-for="opt in options"
      :key="opt.value"
      type="button"
      role="tab"
      :aria-selected="opt.value === modelValue ? 'true' : 'false'"
      :class="['segmented-item', { active: opt.value === modelValue }]"
      @click="$emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
