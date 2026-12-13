<script setup>
import { ref, watch } from 'vue';
import { resolveCachedImage } from '../utils/imageCache.js';

const props = defineProps({
  src: { type: String, default: '' },
  alt: { type: String, default: '' },
  placeholder: { type: String, default: '' },
});

const resolvedSrc = ref('');
const failed = ref(false);
let seq = 0;

watch(
  () => props.src,
  async (val) => {
    const current = ++seq;
    failed.value = false;
    const raw = typeof val === 'string' ? val.trim() : '';
    if (!raw) {
      resolvedSrc.value = '';
      return;
    }
    if (!/^https?:\/\//i.test(raw)) {
      resolvedSrc.value = raw;
      return;
    }
    const cached = await resolveCachedImage(raw);
    if (current === seq) {
      resolvedSrc.value = cached;
    }
  },
  { immediate: true },
);
</script>

<template>
  <img
    v-if="resolvedSrc && !failed"
    :src="resolvedSrc"
    :alt="alt"
    v-bind="$attrs"
    @error="failed = true"
  />
  <span v-else v-bind="$attrs" aria-hidden="true">{{ placeholder }}</span>
</template>
