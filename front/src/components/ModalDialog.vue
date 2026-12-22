<script setup>
import { onMounted, onUnmounted } from 'vue';
import AppIcon from './AppIcon.vue';

const props = defineProps({
  modelValue: Boolean,
  title: { type: String, required: true },
  wide: Boolean,
  dialogClass: String,
  origin: { type: Object, default: null },
});
const emit = defineEmits(['update:modelValue']);

function close() {
  emit('update:modelValue', false);
}

function onKey(e) {
  if (e.key === 'Escape' && props.modelValue) close();
}

onMounted(() => document.addEventListener('keydown', onKey));
onUnmounted(() => document.removeEventListener('keydown', onKey));
</script>

<template>
  <Teleport to="body">
    <Transition name="modal-fade">
      <div v-if="modelValue" class="modal-backdrop">
        <div class="modal-scrim" @click="close" />
        <div
          :class="['modal-dialog', { wide }, dialogClass]"
          role="dialog"
          aria-modal="true"
        >
          <div class="modal-header">
            <h2 class="modal-title">{{ title }}</h2>
            <button type="button" class="btn btn-ghost btn-sm modal-close-btn" aria-label="关闭" @click="close">
              <AppIcon name="close" :size="16" :stroke-width="2" />
            </button>
          </div>
          <div class="modal-body">
            <slot :close="close" />
          </div>
          <div v-if="$slots.footer" class="modal-footer">
            <slot name="footer" :close="close" />
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.modal-close-btn {
  width: 28px;
  min-width: 28px;
  min-height: 28px;
  padding: 0;
}
</style>
