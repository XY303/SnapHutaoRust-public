<script setup>
defineProps({
  active: Boolean,
});
</script>

<template>
  <span class="icon-swap" aria-hidden="true">
    <span :class="['icon-swap-layer', active ? 'is-hidden' : 'is-shown']">
      <slot name="inactive" />
    </span>
    <span :class="['icon-swap-layer', active ? 'is-shown' : 'is-hidden']">
      <slot name="active" />
    </span>
  </span>
</template>

<style scoped>
.icon-swap {
  display: inline-grid;
  place-items: center;
  flex: none;
}

.icon-swap-layer {
  grid-area: 1 / 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition-property: opacity;
  transition-duration: 150ms;
  transition-timing-function: ease-out;
}

.icon-swap-layer.is-shown {
  opacity: 1;
}

.icon-swap-layer.is-hidden {
  opacity: 0;
  pointer-events: none;
}

@media (prefers-reduced-motion: no-preference) {
  .icon-swap-layer {
    transition-property: opacity, filter, scale;
    transition-duration: var(--dur-icon-swap);
    transition-timing-function: var(--ease-spring);
  }

  .icon-swap-layer.is-shown {
    scale: 1;
    opacity: 1;
    filter: blur(0px);
  }

  .icon-swap-layer.is-hidden {
    scale: 0.25;
    opacity: 0;
    filter: blur(4px);
  }
}
</style>
