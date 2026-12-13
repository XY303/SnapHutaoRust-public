<script setup>
import { onMounted, onUnmounted } from 'vue';

const props = defineProps({
  modelValue: Boolean,
  title: { type: String, required: true },
  wide: Boolean,
  dialogClass: String,
  origin: { type: Object, default: null },
});
const emit = defineEmits(['update:modelValue']);

function getFlyVector() {
  if (!props.origin || typeof props.origin.x !== 'number' || typeof props.origin.y !== 'number') {
    return { dx: 0, dy: 12, scale: 0.94, hasOrigin: false };
  }
  return {
    dx: Math.round(props.origin.x - window.innerWidth / 2),
    dy: Math.round(props.origin.y - window.innerHeight / 2),
    scale: 0.14,
    hasOrigin: true,
  };
}

function onEnter(el, done) {
  const dialog = el.querySelector('.modal-dialog');
  const scrim = el.querySelector('.modal-scrim');
  if (!dialog) {
    done();
    return;
  }
  const { dx, dy, scale, hasOrigin } = getFlyVector();

  scrim?.animate([{ opacity: 0 }, { opacity: 1 }], {
    duration: 220,
    easing: 'cubic-bezier(0.16, 1, 0.3, 1)',
    fill: 'forwards',
  });

  const anim = dialog.animate(
    [
      {
        transform: `translate(${dx}px, ${dy}px) scale(${scale})`,
        opacity: hasOrigin ? 0.35 : 0,
      },
      {
        transform: 'translate(0px, 0px) scale(1)',
        opacity: 1,
      },
    ],
    {
      duration: hasOrigin ? 300 : 220,
      easing: 'cubic-bezier(0.22, 1, 0.36, 1)',
      fill: 'forwards',
    },
  );
  anim.onfinish = () => done();
  anim.oncancel = () => done();
}

function onLeave(el, done) {
  const dialog = el.querySelector('.modal-dialog');
  const scrim = el.querySelector('.modal-scrim');
  if (!dialog) {
    done();
    return;
  }
  const { dx, dy, scale, hasOrigin } = getFlyVector();

  scrim?.animate([{ opacity: 1 }, { opacity: 0 }], {
    duration: hasOrigin ? 260 : 180,
    easing: 'ease-out',
    fill: 'forwards',
  });

  const keyframes = hasOrigin
    ? [
        { transform: 'translate(0px, 0px) scale(1)', opacity: 1, offset: 0 },
        {
          transform: `translate(${Math.round(dx * 0.72)}px, ${Math.round(dy * 0.72)}px) scale(0.36)`,
          opacity: 0.92,
          offset: 0.72,
        },
        {
          transform: `translate(${dx}px, ${dy}px) scale(${scale})`,
          opacity: 0,
          offset: 1,
        },
      ]
    : [
        { transform: 'translate(0px, 0px) scale(1)', opacity: 1 },
        { transform: `translate(${dx}px, ${dy}px) scale(${scale})`, opacity: 0 },
      ];

  const anim = dialog.animate(keyframes, {
    duration: hasOrigin ? 280 : 180,
    easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
    fill: 'forwards',
  });
  anim.onfinish = () => done();
  anim.oncancel = () => done();
}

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
    <Transition :css="false" @enter="onEnter" @leave="onLeave">
      <div v-if="modelValue" class="modal-backdrop">
        <div class="modal-scrim" @click="close" />
        <div
          :class="['modal-dialog', { wide }, dialogClass]"
          role="dialog"
          aria-modal="true"
        >
          <div class="modal-header">
            <h2 class="modal-title">{{ title }}</h2>
            <button type="button" class="btn btn-ghost btn-sm" aria-label="关闭" @click="close">×</button>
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
