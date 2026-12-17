<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Check, Circle } from '@lucide/vue'
import Modal from './Modal.vue'
import { loadRelationships } from '../relationships'
import { statuses, type Status } from '../status'
import { message } from '../thoughts'
import type { Target } from '../preferences'
const props = defineProps<{ target: Target; workspace: string }>()
const emit = defineEmits<{ close: []; changed: [] }>()
const current = ref<Status>()
const saving = ref(false)
const problem = ref('')
const options = ref<HTMLElement>()
onMounted(async () => {
  try {
    const data = await loadRelationships(props.workspace)
    const item = data.thoughts.find(t => t.id === props.target.id)
    if (!item) throw Error('This thought is unavailable.')
    current.value = item.status
    await nextTick()
    options.value?.querySelector<HTMLButtonElement>('[aria-pressed=true]')?.focus()
  } catch (e) { problem.value = message(e) }
})
function move(e: KeyboardEvent) {
  const buttons = Array.from(options.value!.querySelectorAll('button'))
  const index = buttons.indexOf(e.target as HTMLButtonElement)
  const next = ({ Home: 0, End: buttons.length-1, ArrowDown: index+1, ArrowUp: index-1 } as Record<string,number>)[e.key]
  if (next == null || index < 0) return
  e.preventDefault()
  buttons[(next + buttons.length) % buttons.length]?.focus()
}
async function choose(status: Status) {
  if (saving.value || !current.value) return
  if (status === current.value) return emit('close')
  saving.value = true
  try {
    await invoke('set_thought_status', { workspace: props.workspace, id: props.target.id, expected: current.value, status })
    emit('changed')
    emit('close')
  } catch (e) { problem.value = message(e) }
  finally { saving.value = false }
}
</script>
<template>
  <Modal title="Change status" :busy="saving" @dismiss="emit('close')">
    <p>{{ target.title }}</p>
    <div ref="options" class="choices" @keydown="move" v-if="current">
      <button v-for="(opt, code) in statuses" :key="code" class="choice" :disabled="saving"
        :aria-pressed="code === current" @click="choose(code)">
        <Circle :size="10" :color="opt.colour" :fill="opt.colour" />
        <span>{{ opt.label }}</span><Check v-if="current === code" :size="16" />
      </button>
    </div>
    <p v-if="problem" class="problem" role="alert">{{ problem }}</p>
  </Modal>
</template>
<style scoped>
p { font-size:14px; color:#bdc3da; overflow-wrap:anywhere }
.choice:focus-visible { outline:2px solid var(--accent); outline-offset:-2px }
</style>
