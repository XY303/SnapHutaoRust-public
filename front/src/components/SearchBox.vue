<script setup>
defineProps({
  modelValue: { type: String, default: '' },
  placeholder: { type: String, default: '搜索...' },
});
defineEmits(['update:modelValue']);
</script>

<template>
  <div class="search-box">
    <span class="search-box-icon" aria-hidden="true">🔍</span>
    <input
      type="text"
      class="input"
      :value="modelValue"
      :placeholder="placeholder"
      @input="$emit('update:modelValue', $event.target.value)"
    />
    <button
      v-if="modelValue"
      type="button"
      class="search-box-clear"
      title="清除"
      @click="$emit('update:modelValue', '')"
    >
      ×
    </button>
  </div>
</template>
