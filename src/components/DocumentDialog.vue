<script setup lang="ts">
import { computed, onMounted, ref, shallowRef, watch, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { FilePlus2, FileText, Search, Plus, Trash2 } from '@lucide/vue'
import type { EditorSession, PanelChange } from '../workspaces'
import { message, useRows } from '../thoughts'
import Modal from './Modal.vue'

interface Choice {
  id: string
  title: string
  ownerId: string
  ownerTitle: string
  relevant: boolean
  done: boolean
}
const props = defineProps<{
  session: EditorSession
  slot: number
  closingPrimary?: boolean
  action: 'add' | 'replace' | 'create' | 'rename' | 'delete'
  busy: boolean
  failure: string
}>()
const emit = defineEmits<{ close: []; home: []; focus: [id: string]; change: [slot: number, change: PanelChange] }>()
const mode = ref(props.action)
const titles = { add: 'Open beside', replace: 'Switch document', create: 'New document', rename: 'Rename document', delete: 'Delete document?' }
const current = computed(() => props.session.panels[props.slot]!)
const name = ref(mode.value === 'rename' ? current.value.documentTitle.replace(/\.md$/i, '') : '')
const beside = ref(!props.closingPrimary && props.session.panels.length < 4)
const ownerOnly = computed(() => mode.value === 'replace' && props.slot === 0)
const other = ref(false)
const removing = ref<Choice>()
const owned = computed(() => choices.value.filter(c => c.ownerId === props.session.thoughtId))
function confirmDelete(item: Choice) {
  removing.value = item
  mode.value = 'delete'
}
const query = ref('')
const field = ref<HTMLInputElement>()
const choices = shallowRef<Choice[]>([])
const loading = ref(false)
const error = ref('')
const opened = computed(() => new Set(props.session.panels.map(p => p.documentId)))
const repeated = computed(() => {
  const seen = new Set<string>(), duplicates = new Set<string>()
  for (const c of choices.value) {
    const key = c.ownerTitle + '\n' + c.title
    if (seen.has(key)) duplicates.add(key)
    seen.add(key)
  }
  return duplicates
})
const filtered = computed(() => {
  const words = query.value.toLowerCase().trim().split(/\s+/)
  return choices.value.filter(c => {
    if ((ownerOnly.value || !other.value) !== (c.ownerId === props.session.thoughtId)) return false
    const match = (c.ownerTitle + ' ' + c.title + ' ' + c.id).toLowerCase()
    return words.every(w => match.includes(w))
  })
})
const { rows, reset, more, reveal } = useRows(filtered)
watch([query, mode], reset)
const selected = ref('')
function first() { selected.value = filtered.value.find(c => !opened.value.has(c.id))?.id ?? filtered.value[0]?.id ?? '' }
function deleteSelected() {
  const item = owned.value.find(c => c.id === selected.value)
  if (item && !props.busy && !other.value) confirmDelete(item)
}
watch(filtered, first)

async function load() {
  loading.value = true
  error.value = ''
  try {
    choices.value = await invoke<Choice[]>('list_documents', { thought: props.session.thoughtId })
    if (props.action === 'delete') removing.value = owned.value.find(i => i.id === current.value.documentId)
    if (props.action === 'add' && owned.value.every(c => opened.value.has(c.id))) other.value = true
  } catch (e) { error.value = message(e) }
  finally { loading.value = false }
}
onMounted(() => {
  if (mode.value !== 'create' && mode.value !== 'rename') load()
  field.value?.select()
})
watch(mode, async () => {
  query.value = ''
  await nextTick()
  field.value?.focus()
})

function choose(id: string) {
  if (props.busy || !id) return
  if (opened.value.has(id)) return emit('focus',id)
  const slot = mode.value === 'add' ? props.session.panels.length : props.slot
  emit('change', slot, { action: 'show', id })
}
async function step(delta: number) {
  const available = filtered.value
  const index = available.findIndex(c => c.id === selected.value)
  const next = available[Math.max(0, Math.min(available.length - 1, index + delta))]
  if (!next) return
  selected.value = next.id
  reveal(filtered.value.indexOf(next))
  await nextTick()
  document.querySelector('.documents .selected')?.scrollIntoView({ block: 'nearest' })
}

function submit() {
  if (props.busy || !name.value.trim()) return
  const action = mode.value === 'rename' ? 'rename' : 'create'
  const slot = action === 'create' && beside.value ? props.session.panels.length : props.slot
  emit('change', slot, { action, title: name.value })
}
</script>

<template>
  <Modal :title="titles[mode]" :busy="busy" @dismiss="emit('close')">
    <template v-if="mode === 'delete'">
      <p v-if="loading">Checking document…</p>
      <p v-else-if="error" class="problem">{{ error }} <button @click="load">Retry</button></p>
      <template v-else-if="removing">
        <p>Permanently delete <strong>{{ removing.title }}</strong> from <strong>{{ session.title }}</strong>? This also closes it in any other thoughts. This can’t be undone.</p>
        <p v-if="owned.length === 1">This is the last document. A blank Notes.md will take its place.</p>
        <div class="form-buttons">
          <button autofocus class="secondary" :disabled="busy" @click="emit('close')">Cancel</button>
          <button class="danger" :disabled="busy" @click="emit('change',slot,{action:'delete',id:removing.id})">Delete permanently</button>
        </div>
      </template>
      <p v-else>To delete this document, open the thought that owns it. Close this panel to remove it from view.</p>
    </template>
    <form v-else-if="mode === 'create' || mode === 'rename'" @submit.prevent="submit">
      <p v-if="mode === 'rename'">Owned by <strong>{{ current.title }}</strong>. The new name appears everywhere this document is open.</p>
      <p v-else>Create a Markdown document in <strong>{{ session.title }}</strong>.</p>
      <label for="document-name">Document name</label>
      <div class="field">
        <input id="document-name" ref="field" v-model="name" :readonly="busy" autofocus autocomplete="off" placeholder="Untitled" />
        <span>.md</span>
      </div>
      <template v-if="mode === 'create'">
        <label v-if="session.panels.length < 4" class="show-done">
          <input v-model="beside" type="checkbox" /> Open in a new panel
        </label>
        <p v-if="!beside">Replaces {{ current.documentTitle }} in this panel. The original stays in its thought.</p>
      </template>
      <div class="form-buttons">
        <button type="button" class="secondary" :disabled="busy" @click="emit('close')">Cancel</button>
        <button class="primary" :disabled="busy || !name.trim()">{{ mode === 'rename' ? 'Rename' : 'Create document' }}</button>
      </div>
    </form>
    <template v-else>
      <template v-if="closingPrimary && mode === 'replace'">
        <p>The other panels are references. Keep one document from <strong>{{ session.title }}</strong> open by choosing a replacement, or return to the workspace.</p>
        <button class="secondary" :disabled="busy" @click="emit('home')">Back to workspace</button>
      </template>
      <p v-else-if="mode === 'replace'">Choose a document for <strong>panel {{ slot+1 }}</strong>. {{ current.documentTitle }} stays saved. Open documents switch focus.</p>
      <p v-else>Opens a new panel. Changes are saved to the original document.</p>
      <div class="scopes">
        <button :aria-pressed="!other" @click="other = false; field?.focus()">This thought · {{ owned.length }}</button>
        <button v-if="!ownerOnly" :aria-pressed="other" @click="other = true; field?.focus()">Other thoughts</button>
      </div>
      <p v-if="other">This opens a reference without adding a relationship.</p>
      <div class="searchbox">
        <Search :size="15" />
        <input ref="field" v-model="query" autofocus placeholder="Find a document or thought…" aria-label="Find a document or thought"
          @keydown.ctrl.shift.delete.prevent="$event.key === 'Delete' && deleteSelected()"
          @keydown.up.prevent="step(-1)" @keydown.down.prevent="step(1)" @keydown.enter.prevent="!$event.isComposing && choose(selected)" />
      </div>
      <p v-if="loading">Loading documents…</p>
      <p v-else-if="error" class="problem" role="alert">{{ error }} <button @click="load">Retry</button></p>
      <div v-else :key="query + mode + other" class="choices documents" @scroll="more">
        <div v-for="item in rows" :key="item.id" class="pick">
        <button class="choice" :class="{ selected: item.id === selected }"
          :disabled="busy" @click="choose(item.id)">
          <FileText :size="16" />
          <span>{{ item.title }} <small v-if="repeated.has(item.ownerTitle + '\n' + item.title)">· {{ item.id.slice(0,6) }}</small>
            <small class="owner">{{ item.ownerTitle }}{{ item.done ? ' · Done' : '' }}</small>
          </span>
          <small v-if="opened.has(item.id)">Panel {{ session.panels.findIndex(p => p.documentId === item.id)+1 }}</small>
          <small v-else-if="item.ownerId === session.thoughtId">{{ mode === 'replace' ? 'Switch' : 'Open' }}</small>
          <small v-else-if="item.relevant">Relevant</small>
        </button>
        <button v-if="!other" class="icon-button trash" :disabled="busy" :aria-label="'Delete ' + item.title" title="Delete document (Ctrl+Shift+Delete)" @click="confirmDelete(item)"><Trash2 :size="14" /></button>
        </div>
        <p v-if="!rows.length">No documents found.</p>
      </div>
      <div class="extras">
        <button v-if="mode === 'replace' && !closingPrimary && session.panels.length < 4" @click="mode = 'add'"><Plus :size="15" /> Open beside</button>
        <button @click="mode = 'create'"><FilePlus2 :size="15" /> New document</button>
      </div>
    </template>
    <p v-if="failure" class="problem" role="alert">{{ failure }}</p>
  </Modal>
</template>

<style scoped>
.danger { background:#ffabb4; color:#370612; font-weight:600; }
.pick,.scopes { display:flex; align-items:center; gap:4px; }
.pick .choice { min-width:0; flex:1; }
.trash { flex:none; }
.trash:hover { color:#ff929c; }
.scopes { margin-bottom: 12px; }
.scopes button { font-size:13px; color:#afb8d2; padding:7px 11px; }
.scopes button[aria-pressed=true] { background:#ffffff0c; color:var(--accent); }
p { color: #aeb6ce; font-size: 13px; line-height: 1.5; overflow-wrap: anywhere; }
strong { color: #edf0ff; font-weight: 560; }
p.problem { color: #ffb3b7; }
.field, .searchbox { position: relative; margin: 0 0 14px; }
.field span, .searchbox svg { position: absolute; right: 14px; top: 50%; transform: translateY(-50%); color: #a0aac1; }
.field input { padding-right: 50px; }
.searchbox svg { left: 13px; }
.searchbox input { padding-left: 38px; }
.documents { max-height: min(40vh, 330px); scrollbar-width: thin; }
.choice { font-size: 14px; padding: 10px; }
.choice.selected { background: #a7b2ff16; color: var(--accent); }
small { font-size: 11px; color: #aab4ce; }
.owner { display: block; font-size: 12px; margin-top: 2px; }
.extras { margin-top: 16px; border-top: 1px solid #ffffff17; padding-top: 12px; display: flex; gap: 18px; }
.extras button { padding: 6px 3px; color: var(--accent); font-size: 13px; gap: 6px; }
.extras button:hover { color: white; }
</style>
