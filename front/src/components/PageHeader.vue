<script setup>
defineProps({
  icon: String,
  title: { type: String, required: true },
  subtitle: String,
});
</script>

<template>
  <header class="page-header">
    <div class="page-header-left">
      <div v-if="icon" class="page-header-icon">
        <img :src="icon" width="24" height="24" alt="" />
      </div>
      <div>
        <h1 class="page-header-title">{{ title }}</h1>
        <p v-if="subtitle" class="page-header-subtitle">{{ subtitle }}</p>
      </div>
    </div>
    <div v-if="$slots.actions" class="page-header-actions">
      <slot name="actions" />
    </div>
  </header>
</template>
