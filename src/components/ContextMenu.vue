<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

const props = defineProps<{ x: number; y: number; label: string }>()
const emit = defineEmits<{ dismiss: [] }>()
const menu = ref<HTMLDialogElement>()
function close() {
  menu.value?.close()
  emit('dismiss')
}
function move(e: KeyboardEvent) {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return
  e.preventDefault()
  const buttons = [...menu.value!.querySelectorAll<HTMLButtonElement>('button:enabled')]
  const i = buttons.findIndex(b => b === document.activeElement)
  buttons[(i + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length]?.focus()
}
onMounted(() => {
  const el = menu.value!
  el.showModal()
  el.style.left = Math.max(6, Math.min(props.x, innerWidth - el.offsetWidth - 6)) + 'px'
  el.style.top = Math.max(6, Math.min(props.y, innerHeight - el.offsetHeight - 6)) + 'px'
  window.addEventListener('resize', close)
})
onBeforeUnmount(() => {
  window.removeEventListener('resize', close)
  menu.value?.close()
})
</script>

<template>
  <dialog ref="menu" :aria-label="label" @cancel.prevent="close" @click.self="close"
    @contextmenu.prevent="close" @keydown="move">
    <div role="menu" @click="close">
      <strong>{{ label }}</strong>
      <slot />
    </div>
  </dialog>
</template>

<style scoped>
dialog {
  position: fixed; inset: auto; margin: 0; padding: 0; color: #e5e9fa;
  width: 238px; max-height: calc(100vh - 16px); overflow: auto; scrollbar-width: thin; background: #171b29; border: 1px solid #ffffff21;
  border-radius: 12px; box-shadow: 0 16px 56px #0009;
}
dialog::backdrop { background: transparent; }
div { padding: 6px; }
strong { display: block; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; font-size: 12px; padding: 7px 10px; font-weight: 500; color: #a4aec6; }
div :deep(button) { width: 100%; padding: 8px 10px; font-size: 13px; justify-content: flex-start; border-radius: 7px; }
div :deep(button small) { margin-left: auto; color: #a0abc6; font-size: 11px; }
div :deep(button:hover), div :deep(button:focus-visible) { background: #ffffff0e; }
div :deep(svg) { width: 16px; height: 16px; color: var(--accent); }
div :deep(hr) { border: none; border-top: 1px solid #ffffff12; margin: 5px; }
@media (max-height: 540px) {
  div :deep(button) { padding-block: 6px; }
  div :deep(hr) { margin-block: 4px; }
}
</style>
