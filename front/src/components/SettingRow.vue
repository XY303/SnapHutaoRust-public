<script setup>
defineProps({
  icon: String,
  title: { type: String, required: true },
  description: String,
});
</script>

<template>
  <div class="setting-row">
    <div class="setting-row-left">
      <div v-if="icon" class="setting-row-icon" aria-hidden="true">{{ icon }}</div>
      <div>
        <div class="setting-row-title">{{ title }}</div>
        <div v-if="description" class="setting-row-desc">{{ description }}</div>
      </div>
    </div>
    <div v-if="$slots.default">
      <slot />
    </div>
  </div>
</template>
