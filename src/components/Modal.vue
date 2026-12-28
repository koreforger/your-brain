<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { X } from '@lucide/vue'

defineProps<{ title: string; busy?: boolean; wide?: boolean }>()
const emit = defineEmits<{ dismiss: [] }>()
const dialog = ref<HTMLDialogElement>()

function dismiss() {
  dialog.value?.close()
  emit('dismiss')
}
onMounted(() => dialog.value?.showModal())
onBeforeUnmount(() => dialog.value?.close())
</script>

<template>
  <dialog ref="dialog" :class="{wide}" aria-labelledby="dialog-title" @cancel.prevent="!busy && dismiss()"
    @click.self="!busy && dismiss()">
    <div class="sheet">
      <header>
        <h2 id="dialog-title">{{ title }}</h2>
        <button class="icon-button" :disabled="busy" title="Close" aria-label="Close dialog" @click="dismiss"><X :size="17" /></button>
      </header>
      <slot />
    </div>
  </dialog>
</template>

<style scoped>
dialog {
  color: inherit;
  padding: 0;
  width: min(420px, 90vw);
  max-height: 85vh;
  background: linear-gradient(145deg, #191d2c, #10121c 85%);
  border: 1px solid #ffffff24;
  border-radius: 18px;
  box-shadow: 0 25px 100px #0009, inset 0 1px #ffffff06;
}
.sheet { padding: 24px; }
dialog.wide { width:min(1100px,95vw); }
dialog::backdrop { background: #03050c9e; backdrop-filter: blur(12px); }
header { display: flex; align-items: center; justify-content: space-between; margin: -4px -6px 20px 0; }
h2 { font-size: 20px; margin: 0; letter-spacing: -.65px; font-weight: 570; }
@media (max-height: 600px) {
  dialog { max-height: 94vh; }
  .sheet { padding: 17px 21px; }
  header { margin-bottom: 12px; }
}
</style>
