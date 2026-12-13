<script setup>
const props = defineProps({
  modelValue: Boolean,
  disabled: Boolean,
  ariaLabel: { type: String, default: '开关' },
});
const emit = defineEmits(['update:modelValue']);

function onToggle() {
  if (props.disabled) return;
  emit('update:modelValue', !props.modelValue);
}
</script>

<template>
  <button
    type="button"
    role="switch"
    :disabled="disabled"
    :aria-checked="modelValue ? 'true' : 'false'"
    :aria-disabled="disabled ? 'true' : undefined"
    :aria-label="ariaLabel"
    :class="['toggle', { checked: modelValue, disabled }]"
    @click="onToggle"
  />
</template>
