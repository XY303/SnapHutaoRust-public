<script setup>
defineProps({
  options: { type: Array, required: true },
  modelValue: { type: [String, Number], required: true },
});
defineEmits(['update:modelValue']);
</script>

<template>
  <div class="chip-group">
    <button
      v-for="opt in options"
      :key="opt.value"
      type="button"
      :class="['chip', { active: opt.value === modelValue }]"
      @click="$emit('update:modelValue', opt.value)"
    >
      {{ opt.label }}
    </button>
  </div>
</template>
