<script setup>
defineProps({
  options: { type: Array, required: true },
  modelValue: { type: [String, Number], required: true },
});
defineEmits(['update:modelValue']);
</script>

<template>
  <div class="segmented" role="tablist">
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
