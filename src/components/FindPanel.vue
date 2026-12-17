<script setup lang="ts">
import { ref, onBeforeUnmount, onMounted, nextTick } from 'vue'
import { ChevronDown, ChevronRight, ChevronUp, X } from '@lucide/vue'
import type { EditorView } from '@codemirror/view'
import { SearchQuery, getSearchQuery, setSearchQuery, closeSearchPanel, findNext, findPrevious, replaceNext, replaceAll } from '@codemirror/search'

const props = defineProps<{ view: EditorView }>()
const initial = getSearchQuery(props.view.state)
const term = ref(initial.search)
const replacement = ref(initial.replace)
const sensitive = ref(initial.caseSensitive)
const expanded = ref(false)
const count = ref('')
const field = ref<HTMLInputElement>()
let timer: number | undefined

function refresh() {
  const { state } = props.view
  const query = getSearchQuery(state)
  term.value = query.search
  replacement.value = query.replace
  sensitive.value = query.caseSensitive
  clearTimeout(timer)
  count.value = ''
  if (!query.valid) return
  timer = window.setTimeout(() => {
    const cursor = query.getCursor(state)
    let matches = 0
    while (matches < 1000 && !cursor.next().done) matches++
    count.value = matches === 1000 ? '999+' : String(matches)
  }, 140)
}
function commit() {
  const query = new SearchQuery({ search: term.value, replace: replacement.value, caseSensitive: sensitive.value, literal: true })
  props.view.dispatch({ effects: setSearchQuery.of(query) })
}
function move(reverse = false) {
  if (term.value) (reverse ? findPrevious : findNext)(props.view)
}
function replace(all: boolean) {
  if (term.value) (all ? replaceAll : replaceNext)(props.view)
}
function focus() {
  field.value?.focus()
  field.value?.select()
}
function key(e: KeyboardEvent) {
  if (e.isComposing) return
  if (e.key === 'Escape') closeSearchPanel(props.view)
  else if (e.key === 'Enter' && e.target instanceof HTMLInputElement) {
    if (e.target === field.value) move(e.shiftKey)
    else replace(false)
  } else if (e.key === 'F3') move(e.shiftKey)
  else if (e.ctrlKey && e.code === 'KeyF') focus()
  else return
  e.stopPropagation()
  e.preventDefault()
}
onMounted(() => { refresh(); nextTick(focus) })
onBeforeUnmount(() => clearTimeout(timer))
defineExpose({ refresh })
</script>

<template>
  <div class="find" role="search" @keydown="key">
    <div class="line">
      <button title="Show or hide replace" aria-label="Toggle replace" :aria-expanded="expanded" @click="expanded = !expanded">
        <ChevronDown v-if="expanded" /><ChevronRight v-else />
      </button>
      <div class="entry">
        <input ref="field" v-model="term" main-field="true" aria-label="Find in document" placeholder="Find" @input="commit" />
        <small aria-live="polite" :title="count + ' matches'">{{ count }}</small>
      </div>
      <button title="Match case" aria-label="Match case" :aria-pressed="sensitive" @click="sensitive = !sensitive; commit()">Aa</button>
      <button title="Previous match (Shift+Enter)" aria-label="Previous match" @click="move(true)"><ChevronUp /></button>
      <button title="Next match (Enter)" aria-label="Next match" @click="move()"><ChevronDown /></button>
      <button title="Close search (Esc)" aria-label="Close search" @click="closeSearchPanel(view)"><X /></button>
    </div>
    <div v-if="expanded" class="line">
      <input v-model="replacement" aria-label="Replace with" placeholder="Replace with" @input="commit" />
      <button :disabled="!term" @click="replace(false)">Replace</button>
      <button :disabled="!term" @click="replace(true)">Replace all</button>
    </div>
  </div>
</template>

<style scoped>
.find { padding: 7px 10px; font: 13px 'Geist Variable', sans-serif; color: #cbd5f0; }
.line { display: flex; gap: 4px; align-items: center; max-width: 740px; margin: auto; }
.line + .line { margin-top: 5px; padding-left: 32px; }
.entry { position: relative; min-width: 0; flex: 1; }
small { position: absolute; right: 8px; top: 7px; color: var(--tone); pointer-events: none; }
input { padding: 5px 9px; min-width: 0; border-radius: 6px; height: 29px; }
.entry input { padding-right: 39px; }
button { flex: none; height: 27px; min-width: 28px; border-radius: 6px; font-size: 12px; white-space: nowrap; }
.line + .line button { padding: 0 9px; color: var(--tone); background: #ffffff09; }
.line + .line button:hover { background: #ffffff19; }
button:hover, button[aria-pressed=true] { background: #ffffff13; color: white; }
svg { width: 16px; height: 16px; }
@container (max-width: 380px) {
  .find { padding: 5px; }
  .line { gap: 2px; }
  .line + .line { padding-left: 0; flex-wrap: wrap; }
  .line + .line input { flex: 1; }
  .line + .line button { padding: 0 5px; }
  button { min-width: 23px; }
  small { display: none; }
  .entry input { padding-right: 5px; }
}
</style>
