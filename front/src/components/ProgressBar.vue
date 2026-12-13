<script setup>
import { computed } from 'vue';

const props = defineProps({
  percent: { type: Number, default: 0 },
  tone: { type: String, default: 'accent' },
});

const widthStyle = computed(() => ({
  '--progress': `${Math.max(0, Math.min(100, Number(props.percent) || 0))}%`,
}));
</script>

<template>
  <div class="progress-track">
    <div :class="['progress-fill', tone !== 'accent' ? tone : '']" :style="widthStyle" />
  </div>
</template>
