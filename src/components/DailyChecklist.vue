<script setup lang="ts">
import { nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { X, Trash2, ChevronLeft, ChevronRight } from '@lucide/vue'
import { message } from '../thoughts'

defineProps<{ visible: boolean }>()
const emit = defineEmits<{ close: [] }>()
type Item = { text: string; done: boolean }
function today() {
  const now = new Date()
  return `${now.getFullYear()}-${String(now.getMonth()+1).padStart(2,'0')}-${String(now.getDate()).padStart(2,'0')}`
}
const day = ref(today())
const items = ref<Item[]>([])
const draft = ref('')
const busy = ref(false)
const error = ref('')
const loaded = ref(false)
const field = ref<HTMLInputElement>()
async function load(value = day.value) {
  if (busy.value || !value) return
  busy.value = true
  error.value = ''
  try {
    const result = await invoke<Item[]>('daily_checklist', { day: value })
    day.value = value
    items.value = result
    draft.value = ''
    loaded.value = true
  } catch (e) { error.value = message(e) }
  finally { busy.value = false }
}
async function save(next: Item[], added = false) {
  if (busy.value || !loaded.value) return
  busy.value = true
  error.value = ''
  try {
    items.value = await invoke<Item[]>('daily_checklist', { day: day.value, items: next })
    if (added) draft.value = ''
  } catch (e) { error.value = message(e) }
  finally { busy.value = false; await nextTick(); if (added) field.value?.focus() }
}
function add() {
  if (draft.value.trim()) void save([...items.value, { text: draft.value.trim(), done: false }], true)
}
function step(delta: number) {
  const date = new Date(day.value + 'T12:00:00')
  date.setDate(date.getDate() + delta)
  void load(`${date.getFullYear()}-${String(date.getMonth()+1).padStart(2,'0')}-${String(date.getDate()).padStart(2,'0')}`)
}
async function focus() { await nextTick(); field.value?.focus() }
defineExpose({ focus, working: busy })
onMounted(() => load())
</script>

<template>
  <aside v-show="visible" class="daily" aria-label="Daily checklist" @keydown.esc.stop.prevent="emit('close')">
    <header><strong>Daily checklist</strong><button class="icon-button" title="Hide (Ctrl+Alt+P)" aria-label="Hide daily checklist" @click="emit('close')"><X :size="16" /></button></header>
    <div class="date">
      <button class="icon-button" :disabled="busy" aria-label="Previous day" @click="step(-1)"><ChevronLeft :size="16" /></button>
      <input type="date" aria-label="Checklist date" :value="day" :disabled="busy" @change="load(($event.target as HTMLInputElement).value)" />
      <button class="icon-button" :disabled="busy" aria-label="Next day" @click="step(1)"><ChevronRight :size="16" /></button>
      <button :disabled="busy" @click="load(today())">Today</button>
    </div>
    <p class="meta">{{ items.filter(i => i.done).length }} / {{ items.length }} done · Saved on this PC</p>
    <div class="tasks" :aria-busy="busy">
      <div v-for="(item,index) in items" :key="index" class="task">
        <label><input type="checkbox" :checked="item.done" :disabled="busy" @change="save(items.map((i,n) => n === index ? {...i,done:!i.done} : i))" /><span :class="{done:item.done}">{{ item.text }}</span></label>
        <button class="icon-button" :disabled="busy" :aria-label="'Delete reminder: ' + item.text" @click="save(items.filter((_,n) => n !== index))"><Trash2 :size="14" /></button>
      </div>
      <p v-if="loaded && !items.length" class="meta">A clear day. Add a quick reminder below.</p>
    </div>
    <form @submit.prevent="add"><input ref="field" v-model="draft" maxlength="1000" placeholder="Something to do…" aria-label="New checklist item" :disabled="busy || !loaded" /><button class="primary" :disabled="busy || !loaded || !draft.trim()">Add</button></form>
    <p v-if="busy" class="meta" role="status">Saving / loading…</p>
    <p v-if="error" class="problem" role="alert">{{ error }} <button v-if="!loaded" @click="load()">Retry</button></p>
  </aside>
</template>

<style scoped>
.daily { position:fixed; z-index:35; right:18px; top:61px; width:min(355px,calc(100vw - 36px)); padding:16px; border:1px solid #ffffff29; border-radius:15px; background:#151a29; box-shadow:0 20px 70px #0009; }
header,.date,form,.task { display:flex; align-items:center; gap:8px; }
header { justify-content:space-between; margin-bottom:8px; }
.date input { width:145px; padding:7px; color-scheme:dark; }
.date button:last-child { color:var(--accent); margin-left:auto; }
.meta { color:#aab4ca; font-size:12px; }
.tasks { max-height:40vh; overflow:auto; margin-bottom:12px; }
.task label { display:flex; align-items:flex-start; gap:9px; flex:1; min-width:0; padding:9px 0; cursor:pointer; }
.task input { width:auto; margin-top:3px; accent-color:var(--accent); }
.task span { overflow-wrap:anywhere; line-height:1.5; user-select:text; }
.done { text-decoration:line-through; color:#8993ac; }
form input { min-width:0; flex:1; padding:9px; }
form button { padding:10px; }
.problem { font-size:12px; }
</style>
