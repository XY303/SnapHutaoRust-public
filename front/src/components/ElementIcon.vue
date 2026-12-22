<script setup>
import { computed } from 'vue';
import { getElementMeta } from '../views/avatarPropertyHelpers.js';

const props = defineProps({
  element: { type: String, default: '' },
  size: { type: [Number, String], default: 13 },
});

const icons = new Map(Object.entries({
  Pyro: new URL('../assets/elements/pyro.png', import.meta.url).href,
  Hydro: new URL('../assets/elements/hydro.png', import.meta.url).href,
  Anemo: new URL('../assets/elements/anemo.png', import.meta.url).href,
  Electro: new URL('../assets/elements/electro.png', import.meta.url).href,
  Dendro: new URL('../assets/elements/dendro.png', import.meta.url).href,
  Cryo: new URL('../assets/elements/cryo.png', import.meta.url).href,
  Geo: new URL('../assets/elements/geo.png', import.meta.url).href,
}));
const icon = computed(() => icons.get(getElementMeta(props.element).key));
const sizePx = computed(() => `${props.size}px`);
const mask = computed(() => icon.value ? `url("${icon.value}")` : undefined);
</script>

<template>
  <span
    :class="['element-icon', { 'element-icon--unknown': !icon }]"
    :style="{ width: sizePx, height: sizePx, '--element-mask': mask }"
    aria-hidden="true"
  />
</template>

<style scoped>
.element-icon {
  display: inline-block;
  flex-shrink: 0;
  vertical-align: middle;
  background-color: currentColor;
  mask: var(--element-mask) center / contain no-repeat;
}

.element-icon--unknown {
  background-color: transparent;
  background-image: radial-gradient(circle closest-side, currentColor 42%, transparent 45%);
}
</style>
