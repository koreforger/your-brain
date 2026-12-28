<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { message } from '../thoughts'
import type { EditorSession, PanelChange } from '../workspaces'
import AiRewrite from './AiRewrite.vue'
import ThoughtFiles from './ThoughtFiles.vue'
import DocumentDialog from './DocumentDialog.vue'
import NoteEditor from './NoteEditor.vue'

const props = defineProps<{
  session: EditorSession
  commit: (slot: number, change: PanelChange) => Promise<void>
}>()
const emit = defineEmits<{ remind: []; relevants: []; export: []; home: []; demote: []; promote: [] }>()
type DialogAction = 'add' | 'replace' | 'create' | 'rename' | 'delete'
type Axis = 'x' | 'y'
type Panel = InstanceType<typeof NoteEditor>
const desk = ref<HTMLElement>()
const panes = new Map<string, Panel>()
function bind(id: string, el: unknown) {
  if (el) panes.set(id, el as Panel)
  else panes.delete(id)
}
const count = computed(() => props.session.panels.length)
const active = ref(props.session.panels[0]?.documentId ?? '')
const maximized = ref('')
const working = ref(false)
const dialog = ref<{ slot: number; action: DialogAction; closingPrimary?: boolean }>()
const aiDocument = ref('')
const failure = ref('')
const splitError = ref('')
const tones = ['var(--accent)', '#7cdad0', '#c6a3fc', '#efb58f']

// Clamp what is drawn to the current viewport without overwriting a wider window's layout.
const split = ref({ x: props.session.splitX, y: props.session.splitY })
const minimum = ref({ x: .12, y: .14 })
function clamp(axis: Axis, value: number) {
  const min = minimum.value[axis]
  return Math.max(min, Math.min(1 - min, value))
}
const position = computed(() => ({
  x: clamp('x', split.value.x),
  y: clamp('y', split.value.y),
}))
const axes = computed<Axis[]>(() => maximized.value || count.value < 2 ? [] : count.value === 2 ? ['x'] : ['x','y'])
let observer: ResizeObserver
let pendingSplit = false
let saving: Promise<boolean> | undefined
async function saveChanges() {
  while (pendingSplit) {
    pendingSplit = false
    try {
      await invoke('save_splits', {
        thought: props.session.thoughtId, expected: props.session.panels.map(p => p.documentId),
        ...split.value,
      })
      splitError.value = ''
    } catch (e) {
      pendingSplit = true
      splitError.value = message(e)
      return false
    }
  }
  return true
}
async function saveSplits(): Promise<boolean> {
  if (!pendingSplit && !saving) return true
  saving ??= saveChanges().finally(() => { saving = undefined })
  return await saving && (!pendingSplit || saveSplits())
}
function setSplit(axis: Axis, value: number) {
  split.value[axis] = clamp(axis, value)
  pendingSplit = true
}
function start(e: PointerEvent) {
  if (e.button !== 0 || working.value) return
  const handle = e.currentTarget as HTMLElement
  handle.setPointerCapture(e.pointerId)
}
function drag(e: PointerEvent, axis: Axis) {
  if (working.value || !(e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) return
  const box = desk.value!.getBoundingClientRect()
  setSplit(axis, axis === 'x' ? (e.clientX - box.x) / box.width : (e.clientY - box.y) / box.height)
}
function adjust(e: KeyboardEvent, axis: Axis) {
  const keys = axis === 'x' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown']
  const direction = keys.indexOf(e.key)
  if (direction === -1 && e.key !== 'Enter') return
  e.preventDefault()
  setSplit(axis, direction === -1 ? .5 : position.value[axis] + (direction ? .025 : -.025))
  void saveSplits()
}

function focus() {
  if(count.value)panes.get(active.value)?.focus()
  else desk.value?.querySelector<HTMLElement>('.empty-desk')?.focus()
}
async function flush() {
  const ids = props.session.panels.map(p => p.documentId)
  const [geometry, results] = await Promise.all([
    saveSplits(), Promise.all(ids.map(id => panes.get(id)?.flush())),
  ])
  const failed = results.findIndex(ok => !ok)
  if (failed !== -1) {
    maximized.value = ''
    active.value = ids[failed]!
  }
  return geometry && failed === -1
}
async function change(slot: number, request: PanelChange) {
  if (working.value) return
  working.value = true
  failure.value = ''
  let target = active.value
  try {
    if (!await flush()) {
      target = active.value
      dialog.value = undefined
      return
    }
    await props.commit(slot, request)
    await nextTick()
    if (request.action !== 'rename') maximized.value = ''
    split.value = { x: props.session.splitX, y: props.session.splitY }
    target = request.action === 'delete' && props.session.panels.some(p => p.documentId === target)
      ? target : (props.session.panels[request.action === 'close' || request.action === 'dismiss' ? 0 : slot] ?? props.session.panels[0])?.documentId ?? ''
    dialog.value = undefined
  } catch (e) {
    failure.value = message(e)
  } finally {
    working.value = false
    await nextTick()
    if (!dialog.value) {
      // Closing a native dialog restores its opener. Move focus after that restoration.
      active.value = target
      focus()
    }
  }
}
async function dismiss() {
  dialog.value = undefined
  failure.value = ''
  await nextTick()
  focus()
}
function action(slot: number, command: DialogAction | 'maximize' | 'close' | 'relevants' | 'remind' | 'export') {
  if (working.value || dialog.value || desk.value?.closest('[inert]')) return
  const panel = props.session.panels[slot]
  if (!panel && command !== 'create') return
  if (panel) active.value = panel.documentId
  if (command === 'maximize') {
    maximized.value = maximized.value ? '' : active.value
    void nextTick(focus)
  } else if (command === 'close') {
    if (count.value === 1) emit('home')
    else if (slot === 0 && !props.session.panels.slice(1).some(p => p.ownerId === props.session.thoughtId)) {
      dialog.value = { slot, action: 'replace', closingPrimary: true }
    } else void change(slot, { action: 'close' })
  } else if (command === 'export') {
    emit('export')
  } else if (command === 'relevants') {
    emit('relevants')
  } else if (command === 'remind') {
    emit('remind')
  } else {
    failure.value = ''
    dialog.value = { slot, action: command }
  }
}
function selectPanel(id: string) {
  dialog.value = undefined
  if (maximized.value) maximized.value = id
  void nextTick(() => { active.value = id; focus() })
}
async function rewrite() {
  if (working.value || dialog.value || aiDocument.value || desk.value?.closest('[inert]')) return
  const id = active.value
  working.value = true
  failure.value = ''
  try {
    if (!await flush()) return
    aiDocument.value = id
  } finally { working.value = false }
}
async function acceptRewrite(original: string, markdown: string) {
  const pane = panes.get(aiDocument.value)
  if (!pane) throw new Error('The original document is no longer open. Discard this proposal and open it again.')
  working.value = true
  try { await pane.applyRewrite(original, markdown) }
  finally { working.value = false }
}
async function closeRewrite() {
  aiDocument.value = ''
  await nextTick()
  focus()
}
async function openFile(id: string) {
  if (working.value || desk.value?.closest('[inert]')) return
  if (props.session.panels.some(p => p.documentId === id)) return selectPanel(id)
  await change(0, { action:'show', id })
}
const fileNotice = ref('')
async function saveFile(id: string) {
  if (working.value || desk.value?.closest('[inert]')) return
  working.value = true
  fileNotice.value = ''
  try {
    if (!await flush()) return
    const path = await invoke<string | null>('export_document', { id })
    if (path) fileNotice.value = 'Saved Markdown: ' + path
  } catch (e) { failure.value = message(e) }
  finally { working.value = false }
}
function newFile() { action(0, 'create') }
function focusedDocument() { return props.session.panels.find(p => p.documentId === active.value) }
async function closeFocused() {
  if (working.value || dialog.value || aiDocument.value || document.querySelector('dialog[open]')) return
  if (!count.value) { emit('home'); return }
  const slot = props.session.panels.findIndex(p => p.documentId === active.value)
  await change(Math.max(0,slot), { action: 'dismiss' })
}
function stamp(time: boolean) { panes.get(active.value)?.stamp(time) }
function shortcut(event: KeyboardEvent) {
  if (event.target instanceof Element && event.target.closest('.daily')) return
  if (event.defaultPrevented || event.isComposing || event.metaKey ||
    working.value || desk.value?.closest('[inert]') || document.querySelector('dialog[open]')) return
  const slot = props.session.panels.findIndex(p => p.documentId === active.value)
  if (slot < 0) return
  const pane = panes.get(active.value)
  const ctrl = event.ctrlKey && !event.shiftKey
  if (event.ctrlKey && !event.altKey && event.key === 'Tab') {
    event.preventDefault()
    const panels = props.session.panels
    const next = (slot + (event.shiftKey ? -1 : 1) + panels.length) % panels.length
    selectPanel(panels[next]!.documentId)
    return
  }
  if (ctrl && event.altKey && /^Digit[1-4]$/.test(event.code)) {
    event.preventDefault()
    const target = props.session.panels[Number(event.code.slice(-1))-1]
    if (target) selectPanel(target.documentId)
    return
  }
  if (event.altKey) return
  if (ctrl && ['KeyW','KeyO'].includes(event.code)) {
    event.preventDefault()
    action(slot,event.code === 'KeyW' ? 'close' : 'replace')
    return
  }
  if (event.ctrlKey && event.shiftKey && event.key === 'Delete') {
    event.preventDefault(); action(slot,'delete'); return
  }
  if (event.key === 'F11') {
    event.preventDefault()
    if (count.value > 1) action(slot,'maximize')
    return
  }
  if (event.key === 'F2') {event.preventDefault(); action(slot,'rename'); return}
  if (event.key === 'ContextMenu' || event.key === 'F10' && event.shiftKey) {
    event.preventDefault(); pane?.showMenu(); return
  }
  if (event.key === 'Escape' && maximized.value) {
    if (desk.value?.querySelector('.note.full .cm-panels')) return
    event.preventDefault()
    action(slot, 'maximize')
  } else if (event.ctrlKey && event.shiftKey) {
    if (event.code === 'KeyP') {
      event.preventDefault()
      void panes.get(active.value)?.toggleMode()
    } else if (event.code === 'KeyB' || event.code === 'KeyD') {
      event.preventDefault()
      if (event.code === 'KeyD') action(slot, 'create')
      else action(slot, count.value < 4 ? 'add' : 'replace')
    }
  }
}
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    if (!entry) return
    minimum.value = {
      x: Math.min(.45, Math.max(.12, 210 / entry.contentRect.width)),
      y: Math.min(.45, Math.max(.14, 125 / entry.contentRect.height)),
    }
  })
  observer.observe(desk.value!)
  window.addEventListener('keydown', shortcut, true)
})
onBeforeUnmount(() => {
  observer.disconnect()
  window.removeEventListener('keydown', shortcut, true)
})
defineExpose({ flush, focus, working, stamp, newFile, focusedDocument, closeFocused })
</script>

<template>
  <div class="writing-area">
  <ThoughtFiles :session="session" :busy="working" :active-title="session.panels.find(p => p.documentId === active)?.documentTitle" @ai="rewrite" @open="openFile" @create="action(0,'create')" @export="emit('export')" @save="saveFile" @demote="emit('demote')" @promote="emit('promote')" />
  <div ref="desk" class="desk" :class="{ columns: count >= 2, rows: count >= 3, three: count === 3 }"
    :style="{ '--x': position.x * 100 + '%', '--y': position.y * 100 + '%' }">
    <div v-if="!count" class="empty-desk" tabindex="0" autofocus><p>All documents are closed. Your files are saved above.</p><button class="secondary" @click="emit('home')">Return to workspace · Alt+F4</button></div>
    <NoteEditor v-for="(panel,i) in session.panels" :key="panel.documentId"
      :ref="el => bind(panel.documentId, el)" :note="panel" :index="i" :count="count"
      :active="active === panel.documentId" :maximized="maximized === panel.documentId"
      :inert="working || (!!maximized && maximized !== panel.documentId)"
      :class="{ hidden: maximized && maximized !== panel.documentId, full: maximized === panel.documentId }"
      :style="{ '--tone': tones[i] }"
      @activate="active = panel.documentId" @action="action(i, $event)" />
    <div v-for="axis in axes" :key="axis" class="divider" :class="axis" :inert="working" role="separator"
      :aria-label="axis === 'x' ? 'Panel widths' : 'Panel heights'" tabindex="0"
      :aria-valuenow="Math.round(position[axis] * 100)" :aria-valuemin="Math.round(minimum[axis] * 100)"
      :aria-valuemax="Math.round((1 - minimum[axis]) * 100)" :aria-orientation="axis === 'x' ? 'vertical' : 'horizontal'"
      title="Drag to resize · Double-click to reset"
      @pointerdown="start" @pointermove="drag($event, axis)" @lostpointercapture="saveSplits"
      @dblclick="setSplit(axis, .5); saveSplits()" @keydown="adjust($event, axis)"></div>
    <AiRewrite v-if="aiDocument" :thought="session.thoughtId" :document="aiDocument" :accept="acceptRewrite" @close="closeRewrite" />
    <DocumentDialog v-if="dialog" v-bind="dialog" :session="session" :busy="working" :failure="failure"
      @close="dismiss" @focus="selectPanel" @change="change" @home="dialog = undefined; emit('home')" />
    <button v-if="fileNotice" class="navigation-error" @click="fileNotice = ''">{{ fileNotice }} · Dismiss</button>
    <button v-if="splitError" class="navigation-error" @click="saveSplits">{{ splitError }} · Retry</button>
    <button v-else-if="failure && !dialog" class="navigation-error" @click="failure = ''">{{ failure }} · Dismiss</button>
  </div>
  </div>
</template>

<style scoped>
.writing-area { display:grid; grid-template-rows:auto minmax(0,1fr); min-height:0; min-width:0; overflow:hidden; }
.empty-desk { place-self:center; text-align:center; color:#b8c5e5; font-size:14px; padding:24px; }
.desk {
  min-width: 0; min-height: 0; display: grid; position: relative; isolation: isolate; overflow: hidden;
  grid-template: minmax(0,1fr) / minmax(0,1fr); gap: 1px; background: #303648;
}
.columns { grid-template-columns: minmax(0, calc(var(--x) - .5px)) minmax(0,1fr); }
.rows { grid-template-rows: minmax(0, calc(var(--y) - .5px)) minmax(0,1fr); }
.columns > .note:first-child { grid-area: 1 / 1; }
.columns > .note:nth-child(2) { grid-area: 1 / 2; }
.rows > .note:nth-child(3) { grid-area: 2 / 1; }
.rows > .note:nth-child(4), .three > .note:nth-child(3) { grid-area: 2 / 2; }
.three > .note:first-child { grid-column: 1 / -1; }
.three > .note:nth-child(2) { grid-area: 2 / 1; }
.hidden { visibility: hidden; }
.full { position: absolute; grid-area: auto !important; inset: 0; z-index: 2; }
.divider { position: absolute; z-index: 1; touch-action: none; outline: none; }
.divider::before, .divider::after { content: ''; position: absolute; border-radius: 8px; background: #59617a; transition: background .15s, box-shadow .15s; }
.divider::before { background: transparent; }
.x { left: var(--x); top: 0; bottom: 0; width: 10px; margin-left: -5px; cursor: col-resize; }
.three .x { top: var(--y); }
.y { top: var(--y); left: 0; right: 0; height: 10px; margin-top: -5px; cursor: row-resize; }
.x::before { inset: 0 4px; }
.y::before { inset: 4px 0; }
.x::after { width: 3px; height: 32px; left: 3.5px; top: calc(50% - 16px); }
.rows:not(.three) .x::after { top: calc(var(--y) / 2 - 16px); }
.y::after { height: 3px; width: 32px; top: 3.5px; left: calc(var(--x) / 2 - 16px); }
.divider:is(:hover, :focus-visible, :active)::before { background: color-mix(in srgb, var(--accent) 52%, transparent); }
.divider:is(:hover, :focus-visible, :active)::after { background: var(--accent); box-shadow: 0 0 14px var(--accent); }
</style>
