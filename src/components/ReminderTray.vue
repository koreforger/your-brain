<script setup lang="ts">
import { computed, ref } from 'vue'
import { BellRing, Clock3, Check, ChevronLeft, ChevronRight, CalendarClock } from '@lucide/vue'
import { due, setPreference, reminderTime, type Preference } from '../preferences'
import { message } from '../thoughts'

const emit = defineEmits<{ open: [id: string, workspace: string]; reschedule: [item: Preference] }>()
const selected = ref('')
const index = computed(() => Math.max(0, due.value.findIndex(entry => entry.id === selected.value)))
const item = computed(() => due.value[index.value])
function step(delta: number) {
  selected.value = due.value[(index.value + due.value.length + delta) % due.value.length]?.id ?? ''
  problem.value = ''
}
const busy = ref(false)
const problem = ref('')
const openButton = ref<HTMLButtonElement>()
defineExpose({ focus: () => openButton.value?.focus() })
async function resolve(snooze: boolean) {
  const alarm = item.value
  if (!alarm || busy.value) return
  busy.value = true
  problem.value = ''
  try {
    await setPreference(alarm.workspace, alarm.id, {
      kind: 'reminder', at: snooze ? Date.now() + 600000 : null, note: alarm.reminder,
      expectedAt: alarm.remindAt, expectedNote: alarm.reminder,
    })
  } catch (e) { problem.value = message(e) }
  finally { busy.value = false }
}
</script>
<template>
  <aside v-if="item" class="alarm" aria-label="Reminder" role="alert">
    <div class="when"><BellRing :size="15" /> Reminder · {{ reminderTime(item.id) }} <span v-if="due.length > 1" class="pages">
      <button aria-label="Previous reminder" :disabled="busy" @click="step(-1)"><ChevronLeft :size="14" /></button>
      {{ index + 1 }} / {{ due.length }}
      <button aria-label="Next reminder" :disabled="busy" @click="step(1)"><ChevronRight :size="14" /></button>
    </span></div>
    <strong>{{ item.title }}</strong>
    <p v-if="item.reminder">{{ item.reminder }}</p>
    <p v-if="problem" class="problem">{{ problem }}</p>
    <div class="actions">
      <button ref="openButton" class="primary" :disabled="busy" @click="emit('open',item.id,item.workspace)">Open thought</button>
      <button title="Snooze for 10 minutes" :disabled="busy" @click="resolve(true)"><Clock3 :size="14" /> 10 min</button>
      <button title="Choose a new date and time" aria-label="Reschedule reminder" :disabled="busy" @click="emit('reschedule',item)"><CalendarClock :size="16" /></button>
      <button :disabled="busy" @click="resolve(false)"><Check :size="14" /> Dismiss</button>
    </div>
  </aside>
</template>
<style scoped>
.alarm { position: fixed; z-index: 10; right: 19px; bottom: 20px; width: 388px; padding: 17px; border: 1px solid #aebbff4a; border-radius: 15px; background: linear-gradient(120deg,#20283e,#141828); box-shadow: 0 18px 50px #03050caa; overflow-wrap: anywhere; }
.when,.actions { display: flex; align-items: center; gap: 7px; font-size: 12px; }
.when { color: #ffbe76; margin-bottom: 9px; }
.pages { margin-left: auto; display: flex; align-items: center; font-variant-numeric: tabular-nums; color: #cbd3e8; }
.pages button { width: 23px; height: 25px; }
.pages button:hover { background: #ffffff10; }
strong,p { display: block; max-height: 15vh; overflow: auto; }
strong { font-size: 17px; font-weight: 550; }
p { margin: 5px 0; line-height: 1.5; color: #bec8dd; }
.actions { margin-top: 16px; justify-content: space-between; }
.actions button { font-size: 12px; height: 31px; padding: 0 9px; gap: 5px; }
.actions button:not(.primary):hover { background: #ffffff10; }
</style>
