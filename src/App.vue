<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ChevronDown, ChevronRight, CircleAlert, FileText, GitFork, Lightbulb, Plus, RefreshCw, Search } from '@lucide/vue'
import AiSettings from './components/AiSettings.vue'
import ConversionDialog from './components/ConversionDialog.vue'
import WorkspaceSettings from './components/WorkspaceSettings.vue'
import DailyChecklist from './components/DailyChecklist.vue'
import ShortcutGuide from './components/ShortcutGuide.vue'
import WorkspaceDialog from './components/WorkspaceDialog.vue'
import { listen } from '@tauri-apps/api/event'
import { invoke } from '@tauri-apps/api/core'
import { clock, colours, due, pinned, setPreference, refreshSettings, type Target } from './preferences'
import { message } from './thoughts'
import StatusDialog from './components/StatusDialog.vue'
import PreferencesDialog from './components/PreferencesDialog.vue'
import ReminderDialog from './components/ReminderDialog.vue'
import ReminderTray from './components/ReminderTray.vue'
import ExportDialog from './components/ExportDialog.vue'
import WritingDesk from './components/WritingDesk.vue'
import ThoughtPicker from './components/ThoughtPicker.vue'
import ThoughtManager from './components/ThoughtManager.vue'
import RelationshipDialog from './components/RelationshipDialog.vue'
import { useWorkspaces } from './workspaces'
import TitleBar from './components/TitleBar.vue'
import Modal from './components/Modal.vue'
import SyncDialog from './components/SyncDialog.vue'
import { useCloud } from './cloud'
import NeuralSky from './components/NeuralSky.vue'
import brain from './assets/neural.png'

const titles = {
  ai: 'AI rewriting',
  workspaces: 'Workspace settings',
  links: 'Relevant thoughts',
  thought: 'New thought',
  find: 'Switch thought',
  create: 'New workspace',
  switch: 'Switch workspace',
  appearance: 'Appearance',
  reminder: 'Reminder',
  keys: 'Keyboard shortcuts',
  sync: 'Workspace sync',
  settings: 'Application settings',
  status: 'Change status',
}
type Panel = keyof typeof titles
const panel = ref<Panel>()
const name = ref('')
const input = ref<HTMLInputElement>()
const { state, active, load, switchTo, create, pending, error, newThought, openThought, leaveThought, deleteThought, changePanel, convert } = useWorkspaces()
const editor = ref<InstanceType<typeof WritingDesk>>()
const checklist = ref<InstanceType<typeof DailyChecklist>>()
const dailyVisible = ref(false)
const note = computed(() => state.value?.editor)
const visibility = ref<Record<string, boolean>>({})
const showCompleted = computed(() => {
  const id = state.value?.activeId ?? ''
  return visibility.value[id] ?? (localStorage.getItem('completed:' + id) === 'true')
})
function rememberVisibility(value: boolean) {
  const id = state.value!.activeId
  visibility.value[id] = value
  localStorage.setItem('completed:' + id, String(value))
}
const navigating = ref(false)
const exportId = ref('')
const exporting = ref(false)
const busy = computed(() => exporting.value || pending.value || navigating.value || !!editor.value?.working || !!checklist.value?.working)
const dataVersion = ref(0)
const conversion=ref<{source:string;document?:string}>()
const conversionError=ref('')
async function startConversion(promote=false,source?:string){
  if(busy.value || conversion.value || !state.value || (!target.value && !source))return
  const doc=promote ? editor.value?.focusedDocument() : undefined
  if(promote && !doc)return
  navigating.value=true
  try{
    if(editor.value && !await editor.value.flush())return
    conversionError.value=''
    conversion.value={source:doc?.ownerId ?? source ?? target.value!.id,document:doc?.documentId}
  }finally{navigating.value=false}
}
async function finishConversion(args:Record<string,unknown>){
  if(busy.value)return
  if(await convert(args)){
    conversion.value=undefined;dataVersion.value++
    await refresh();await nextTick();restoreFocus()
  }else{conversionError.value=error.value;error.value=''}
}
let lastContextClose=0
async function closeContext(){
  if(performance.now()-lastContextClose<250 || busy.value)return
  lastContextClose=performance.now()
  if(conversion.value){conversion.value=undefined;await nextTick();restoreFocus();return}
  if(panel.value){dismiss();return}
  if(note.value)await editor.value?.closeFocused()
}
async function quit(){
  if(busy.value)return
  navigating.value=true
  try{
    if(editor.value && !await editor.value.flush())return
    await getCurrentWindow().destroy()
  }finally{navigating.value=false}
}
const { cloud, remotes, operation, problem: syncProblem, label: cloudLabel, run: sync, connection, connectionError, verify } = useCloud(
  () => state.value?.activeId,
  () => !busy.value && (panel.value === 'sync' || (!panel.value && !document.querySelector('dialog[open]'))),
  async () => {
    if (busy.value) return false
    navigating.value = true
    if (editor.value && !await editor.value.flush()) {
      navigating.value = false
      return false
    }
    return true
  },
  async changed => {
    try {
      if (changed.length) {
        const current = state.value?.activeId
        if (await load() && current && changed.includes(current)) dataVersion.value++
        await refresh()
      }
    } finally {
      navigating.value = false
      if (changed.length && !panel.value) { await nextTick(); restoreFocus() }
    }
  }
)

async function startExport(id: string) {
  if (busy.value || exportId.value) return
  navigating.value = true
  try {
    if (editor.value && !await editor.value.flush()) {
      await nextTick()
      return
    }
    exportId.value = id
  } finally {
    navigating.value = false
    await nextTick()
    if (!exportId.value) editor.value?.focus()
  }
}
async function endExport() {
  exportId.value = ''
  await nextTick()
  editor.value?.focus()
}
async function removeThought(id: string) {
  if (!await deleteThought(id)) {
    const reason = error.value
    error.value = ''
    throw new Error(reason || 'Could not delete this thought.')
  }
  await refresh()
}
const selection = ref<Target>()
const target = computed(() => note.value ? { id: note.value.thoughtId, title: note.value.title } : state.value?.thoughts ? selection.value : undefined)
const reminderTarget = ref<(Target & { workspace: string })>()
function remind(item = target.value, workspace = state.value?.activeId) {
  if (busy.value || !item || !workspace || panel.value) return
  // Freeze the identity when the user acts, including a reminder from another workspace.
  reminderTarget.value = { id: item.id, title: item.title, workspace }
  panel.value = 'reminder'
}
const tray = ref<InstanceType<typeof ReminderTray>>()
const manager = ref<InstanceType<typeof ThoughtManager>>()
const hotkeyFailed = ref(false)
const statusError = ref('')
function restoreFocus() {
  if (document.querySelector('dialog[open]')) return
  if (note.value) editor.value?.focus()
  else manager.value?.focus()
}
async function refresh() {
  try { await refreshSettings() } catch (e) { statusError.value = message(e) }
}
async function show(id: Panel, initial = '') {
  if (busy.value) return
  if (id === 'sync' && !state.value) return
  if (id === 'sync' && connection.value === 'idle') void verify()
  if ((id === 'sync' || id === 'switch') && !operation.value) void sync('status')
  if (state.value) error.value = ''
  name.value = initial
  panel.value = id
  await nextTick()
  if (id === 'create' || id === 'thought') input.value?.focus()
  if (id === 'switch') document.querySelector<HTMLButtonElement>('dialog .choice[aria-current="true"]')?.focus()
}

async function manageWorkspace(change:'rename'|'delete'|'restore',id:string,value:string){
  if (busy.value || operation.value) return false
  await sync(change,id,value,true)
  return !syncProblem.value
}

async function dismiss() {
  reminderTarget.value = undefined
  if (panel.value === 'sync' && cloud.value?.detail) void sync('status')
  panel.value = undefined
  if (state.value) error.value = ''
  await nextTick()
  restoreFocus()
}

async function navigate(action: () => Promise<boolean>) {
  if (busy.value) return
  navigating.value = true
  try {
    if (editor.value && !await editor.value.flush()) {
      panel.value = undefined
    } else if (await action()) {
      panel.value = undefined
    }
  } finally {
    navigating.value = false
    await nextTick()
    if (!panel.value) restoreFocus()
    else input.value?.focus()
  }
}

function save() {
  if (!name.value.trim()) return
  navigate(() => panel.value === 'thought' ? newThought(name.value) : create(name.value))
}

async function toggleDaily() {
  dailyVisible.value = !dailyVisible.value
  if (dailyVisible.value) await checklist.value?.focus()
  else restoreFocus()
}
const prefix = ref<'KeyT'|'KeyD'>()
let timer: number | undefined
let started = 0
let owner: EventTarget | null = null
const notice = ref('')
function cancelChord() {
  clearTimeout(timer)
  notice.value = ''
  prefix.value = undefined
  owner = null
}
function hint(text: string) {
  cancelChord()
  notice.value = text
  timer = window.setTimeout(cancelChord, 2500)
}
watch([() => target.value?.id, () => state.value?.activeId, panel], cancelChord)
async function togglePin() {
  if (manager.value) return manager.value.togglePin()
  if (!note.value || !state.value) return
  const id = note.value.thoughtId
  const pin = !pinned(id)
  try {
    await setPreference(state.value.activeId, id, {kind:'pin', pinned:pin})
    hint(pin ? 'Thought pinned' : 'Thought unpinned')
  } catch (e) { statusError.value = message(e) }
}
async function syncNow() {
  if (operation.value || !state.value) return
  if (connection.value !== 'online') return show('sync')
  const local = cloud.value?.workspaces.find(w => w.id === state.value?.activeId)
  if (!local?.linked || local.detached || local.paused) return show('sync')
  await sync('run', undefined, undefined, true)
  if (syncProblem.value) void show('sync')
  else hint(cloudLabel.value)
}
function chord(event: KeyboardEvent) {
  if (event.key === 'Control') return false
  const code = event.code
  const ctrl = event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey
  const raw = !!note.value && event.target instanceof Element && !!event.target.closest('.cm-content')
  const previous = prefix.value && owner === event.target && performance.now()-started < 2500 ? prefix.value : undefined
  if (event.repeat && ctrl && (previous || code === 'KeyT' || raw && code === 'KeyD')) return true
  cancelChord()
  if (!ctrl) return false
  if (previous === 'KeyD' && raw && (code === 'KeyD' || code === 'KeyT')) {
    editor.value?.stamp(code === 'KeyT')
    return true
  }
  if (previous === 'KeyT' && target.value) {
    if (code === 'KeyP') void togglePin()
    else if (code === 'KeyS') void show('status')
    else if (code === 'KeyM') remind()
    else if (code === 'ArrowDown') void startConversion()
    else if (code === 'ArrowUp' && note.value) void startConversion(true)
    else return false
    return true
  }
  if (code === 'KeyT' && target.value || code === 'KeyD' && raw) {
    hint(code === 'KeyT' ? 'CTRL+T    ·    P Pin    ·    S Status    ·    M Reminder    ·    ↓ Move thought    ·    ↑ Promote document' : 'CTRL+D    ·    D Date    ·    T Timestamp')
    prefix.value = code
    owner = event.target
    started = performance.now()
    return true
  }
  return false
}

function shortcut(event: KeyboardEvent) {
  if(event.altKey && !event.ctrlKey && !event.shiftKey && event.key==='F4' && note.value){
    event.preventDefault();event.stopImmediatePropagation()
    if(!event.repeat)void closeContext()
    return
  }
  if (event.defaultPrevented || event.metaKey || event.isComposing || panel.value || busy.value || document.querySelector('dialog[open]')) {
    cancelChord()
    return
  }
  if (event.ctrlKey && event.altKey && !event.shiftKey && (event.code === 'KeyP' || event.key.toLowerCase() === 'p')) {
    event.preventDefault()
    event.stopImmediatePropagation()
    if (!event.repeat) void toggleDaily()
    return
  }
  if (chord(event)) {
    event.preventDefault()
    event.stopImmediatePropagation()
    return
  }
  if (event.ctrlKey && !event.shiftKey && !event.altKey && (/^Digit[1-9]$/.test(event.code) || /^[1-9]$/.test(event.key))) {
    event.preventDefault()
    event.stopImmediatePropagation()
    const workspace = state.value?.workspaces[Number(/^[1-9]$/.test(event.key) ? event.key : event.code.slice(-1))-1]
    if (workspace && workspace.id !== state.value?.activeId && !event.repeat) void navigate(() => switchTo(workspace.id))
    return
  }
  if (event.altKey) return
  if (event.key === 'F5' || (event.ctrlKey && event.code === 'KeyR')) {
    event.preventDefault()
    return
  }
  if (event.ctrlKey && event.shiftKey && (event.code === 'KeyY' || event.code === 'KeyA')) {
    event.preventDefault()
    if (event.repeat) return
    if (event.code === 'KeyA') void show('appearance')
    else void syncNow()
    return
  }
  if (event.key === 'F1' && !event.ctrlKey && !event.shiftKey) {
    event.preventDefault()
    void show('keys')
    return
  }
  if (event.ctrlKey && event.shiftKey && event.code === 'KeyM') {
    event.preventDefault()
    if (due.value.length) tray.value?.focus()
    return
  }
  if (event.ctrlKey && !event.shiftKey && event.key === ',') {
    event.preventDefault()
    void show('settings')
    return
  }
  if (!state.value) return
  if (note.value && event.ctrlKey && event.shiftKey && event.code === 'KeyE') {
    event.preventDefault()
    startExport(note.value.thoughtId)
  }
  if (note.value && event.ctrlKey && event.shiftKey && event.code === 'KeyL') {
    event.preventDefault()
    show('links')
  }
  if (event.ctrlKey && !event.shiftKey) {
    if (note.value && event.key === 'Backspace' &&
        !(event.target instanceof Element && event.target.closest('input, textarea, .cm-panels'))) {
      // Handle this before CodeMirror can delete the previous word.
      event.preventDefault()
      event.stopImmediatePropagation()
      if (!event.repeat) void navigate(leaveThought)
    } else if (event.code === 'KeyN' || event.key.toLowerCase() === 'n') {
      event.preventDefault()
      if (note.value) editor.value?.newFile()
      else show('thought')
    } else if (event.code === 'KeyK') {
      event.preventDefault()
      show('find')
    } else if (note.value && event.code === 'KeyS') {
      event.preventDefault()
      editor.value?.flush()
    }
  }
  if (event.ctrlKey && event.shiftKey && ['KeyN','KeyK'].includes(event.code)) {
    event.preventDefault()
    show(event.code === 'KeyN' ? 'create' : 'switch')
  }
}

let stopClose: (() => void) | undefined
async function initialize() {
  stopClose ??= await getCurrentWindow().onCloseRequested(async event => {
    if(busy.value || note.value || panel.value || conversion.value || document.querySelector('dialog[open]')){
      event.preventDefault()
      await closeContext()
    }
  }).catch(() => {
    error.value = 'Could not enable safe closing. Please retry.'
    return undefined
  })
  if (!stopClose) return
  await load()
  await refresh()
  if (state.value) void sync('status')
  void invoke<boolean>('hotkey_available').then(ok => { hotkeyFailed.value = ok === false }).catch(() => { hotkeyFailed.value = true })
}
let ticker: number
const unlisten: Array<() => void> = []
onMounted(() => {
  window.addEventListener('keydown', shortcut, true)
  window.addEventListener('blur', cancelChord)
  window.addEventListener('pointerdown', cancelChord, true)
  window.addEventListener('focusin', cancelChord, true)
  initialize()
  ticker = window.setInterval(() => { clock.value = Date.now() }, 5000)
  void listen('summoned', restoreFocus).then(stop => unlisten.push(stop))
  void listen('reminder-due', () => { clock.value = Date.now(); void refresh() }).then(stop => unlisten.push(stop))
})
onUnmounted(() => {
  clearInterval(ticker)
  unlisten.forEach(stop => stop())
  stopClose?.()
  window.removeEventListener('keydown', shortcut, true)
  window.removeEventListener('blur', cancelChord)
  window.removeEventListener('pointerdown', cancelChord, true)
  window.removeEventListener('focusin', cancelChord, true)
  cancelChord()
})
</script>

<template>
  <div class="shell" :style="colours(target?.id)">
    <TitleBar :cloud-label="cloudLabel" :daily-visible="dailyVisible" @cloud="show('sync')" @keys="show('keys')" @appearance="show('settings')" @today="toggleDaily" @quit="quit">
      <div v-if="active" class="crumbs workspace-crumbs">
        <ChevronRight :size="14" />
        <nav class="workspace-list" aria-label="Workspaces">
          <button v-for="(workspace,index) in state?.workspaces" :key="workspace.id" :aria-current="workspace.id === state?.activeId ? 'page' : undefined" :disabled="busy" :title="workspace.name + (index < 9 ? ' (Ctrl+' + (index+1) + ')' : '') + ' · Right-click to manage workspaces'" @click="workspace.id === state?.activeId ? note && navigate(leaveThought) : navigate(() => switchTo(workspace.id))" @contextmenu.prevent="show('switch')"><span>{{ workspace.name }}</span></button>
        </nav>
        <template v-if="note">
          <ChevronRight :size="14" />
          <button class="current thought-crumb" title="Switch thought (Ctrl+K) · Right-click for relevant thoughts" @click="show('find')" @contextmenu.prevent="show('links')"><span>{{ note.title }}</span><ChevronDown :size="14" /></button>
        </template>
      </div>
    </TitleBar>
    <DailyChecklist ref="checklist" :visible="dailyVisible" @close="dailyVisible = false; restoreFocus()" />
    <WritingDesk v-if="note" :key="note.thoughtId + dataVersion" ref="editor" :session="note" :commit="changePanel" :inert="navigating" @remind="remind()" @home="navigate(leaveThought)" @relevants="show('links')" @export="startExport(note.thoughtId)" @demote="startConversion()" @promote="startConversion(true)" />
    <main v-else>
      <NeuralSky v-if="!state?.thoughts" />
      <ThoughtManager v-if="state?.thoughts" ref="manager" @selected="selection = $event"
        @remind="remind($event)" @appearance="show('appearance')" @refresh="refresh" :key="state.activeId + dataVersion" :workspace="state.activeId"
        :show-completed="showCompleted" :busy="busy" :remove="removeThought" @export="startExport" @visibility="rememberVisibility"
        @create="show('thought')" @open="id => navigate(() => openThought(id))" @demote="id => startConversion(false,id)" />
      <section v-else-if="active && state" class="workspace" aria-labelledby="workspace-title">
        <img class="brain" :src="brain" alt="" draggable="false" />
        <div class="eyebrow">Workspace</div>
        <h1 id="workspace-title" :title="active.name">{{ active.name }}</h1>
        <div class="metrics">
          <span><Lightbulb />{{ state.thoughts }} {{ state.thoughts === 1 ? 'thought' : 'thoughts' }}</span>
          <span><FileText />{{ state.documents }} {{ state.documents === 1 ? 'document' : 'documents' }}</span>
          <span><GitFork />{{ state.dependencies }} {{ state.dependencies === 1 ? 'dependency' : 'dependencies' }}</span>
        </div>
        <div class="actions">
          <button class="primary" title="New thought (Ctrl+N)" @click="show('thought')"><Plus :size="18" /> New thought</button>
          <button class="secondary" title="Switch thought (Ctrl+K)" @click="show('find')"><Search :size="17" /> Switch thought</button>
        </div>
      </section>
      <section v-else-if="error" class="workspace" role="alert">
        <CircleAlert :size="32" />
        <h2>Couldn’t open your workspace</h2>
        <p class="problem">{{ error }}</p>
        <button class="secondary" @click="initialize"><RefreshCw :size="16" /> Retry</button>
      </section>
      <div v-else role="status" class="loading">Opening workspace…</div>
    </main>
    <ConversionDialog v-if="conversion && state" v-bind="conversion" :workspace="state.activeId" :busy="busy" :failure="conversionError" @convert="finishConversion" @close="conversion=undefined;restoreFocus()" />
    <button v-if="state && error && !panel" class="navigation-error" @click="error = ''">{{ error }} · Dismiss</button>
    <ExportDialog v-if="exportId && state" :id="exportId" :workspace="state.activeId" @working="exporting = $event" @dismiss="endExport" />
    <RelationshipDialog v-if="panel === 'links' && note && state" kind="relevants" :workspace="state.activeId" :owner="note.thoughtId"
      @close="dismiss" @open="id => { panel = undefined; navigate(() => openThought(id)) }" />
    <StatusDialog v-else-if="panel === 'status' && target && state" :target="target" :workspace="state.activeId"
      @changed="manager?.refreshStatus()" @close="dismiss" />
    <ReminderDialog v-else-if="panel === 'reminder' && reminderTarget" :target="reminderTarget" @close="dismiss" />
    <PreferencesDialog v-else-if="state && panel === 'appearance'"
      :workspace="state.activeId" :target="target" @close="dismiss" />
    <SyncDialog v-else-if="panel === 'sync' && state" :state="cloud" :available="remotes" :operation="operation"
      :connection="connection" :connection-error="connectionError" @retry="verify(true)"
      :problem="syncProblem" :active="state.activeId" @dismiss="dismiss" @run="(action,id,token) => sync(action,id,token,true)"
      @open="id => navigate(() => switchTo(id))" />
    <WorkspaceDialog v-else-if="panel==='switch' && state" :active="state.activeId" :items="state.workspaces"
      :busy="busy || !!operation" :cloud="cloud" :save="manageWorkspace" :problem="syncProblem || error"
      @close="dismiss" @open="id=>navigate(()=>switchTo(id))" @create="show('create')" />
    <Modal v-else-if="panel" :title="titles[panel]" :busy="busy" @dismiss="dismiss">
      <form v-if="panel === 'create' || panel === 'thought'" @submit.prevent="save">
        <label for="name">{{ panel === 'thought' ? 'Title' : 'Workspace name' }}</label>
        <input id="name" ref="input" v-model="name" autofocus autocomplete="off" :placeholder="panel === 'thought' ? 'What’s on your mind?' : 'e.g. Personal projects'"
          :maxlength="panel === 'create' ? 80 : undefined" :readonly="busy" @input="error = ''" />
        <p v-if="error" class="problem" role="alert">{{ error }}</p>
        <div class="form-buttons">
          <button type="button" class="secondary" :disabled="busy" @click="dismiss">Cancel</button>
          <button class="primary" :disabled="!name.trim() || busy">{{ panel === 'thought' ? 'Create thought' : 'Create workspace' }}</button>
        </div>
      </form>
      <template v-else-if="panel === 'find' && state">
        <ThoughtPicker :workspace="state.activeId" :show-completed="showCompleted" :current="note?.thoughtId" :busy="busy"
          @open="id => navigate(() => openThought(id))" @create="title => show('thought', title)" />
        <p v-if="error" class="problem" role="alert">{{ error }}</p>
      </template>
      <AiSettings v-else-if="panel === 'ai'" />
      <WorkspaceSettings v-else-if="panel === 'workspaces'" :count="state?.workspaces.length ?? 0" @manage="show('switch')" />
      <div v-else-if="panel === 'settings'" class="choices">
        <button class="choice" autofocus @click="show('appearance')"><span>Appearance</span><kbd>CTRL+SHIFT+A</kbd></button>
        <button class="choice" @click="show('ai')"><span>AI rewriting</span><ChevronRight :size="16" /></button>
        <button class="choice" @click="show('workspaces')"><span>Workspaces</span><ChevronRight :size="16" /></button>
        <button class="choice" @click="show('sync')"><span>Workspace sync &amp; devices</span><ChevronRight :size="16" /></button>
      </div>
      <ShortcutGuide v-else-if="panel==='keys'" :editor="!!note"/>
    </Modal>
    <div v-if="notice" role="status" class="key-hint">{{ notice }}</div>
    <ReminderTray ref="tray" @reschedule="item => remind(item,item.workspace)" @open="(id,workspace) => navigate(() => openThought(id,workspace))" />
    <button v-if="hotkeyFailed || statusError" class="navigation-error" @click="hotkeyFailed = false; statusError = ''">
      {{ statusError || 'Ctrl+Alt+Z is unavailable. Check for another app using it and restart Your Brain.' }} · Dismiss
    </button>
  </div>
</template>
<style scoped>
.workspace-crumbs { flex:0 1 auto; overflow:hidden; }
.workspace-crumbs > svg { flex:none; }
.workspace-list { display:flex; align-items:center; gap:3px; flex:0 1 auto; min-width:0; }
.workspace-list button { flex:0 1 auto; max-width:145px; min-width:0; height:28px; padding:0 9px; gap:0; border:1px solid #ffffff36; border-radius:14px; background:#ffffff04; }
.workspace-list button:hover { border-color:#ffffff5c; background:#ffffff0b; }
.workspace-list button span { min-width:0; max-width:none; }
.workspace-list button[aria-current] { color:var(--accent); background:#a6b7ff18; border-color:var(--accent); }
.thought-crumb { flex:0 1 auto; max-width:220px; height:28px; border:1px solid #ffffff24; border-radius:14px; }
.key-hint { position:fixed; z-index:50; bottom:24px; left:50%; transform:translateX(-50%); background:#191f36; border:1px solid #a5baff44; border-radius:12px; padding:10px 16px; color:#dae0ff; pointer-events:none; box-shadow:0 10px 35px #0006; font-size:13px; white-space:pre; }
</style>
