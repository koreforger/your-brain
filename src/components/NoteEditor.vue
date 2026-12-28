<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { EditorView } from '@codemirror/view'
import { openSearchPanel, closeSearchPanel } from '@codemirror/search'
import { Bell, Search, Ellipsis, Trash2 } from '@lucide/vue'
import { Check, ChevronDown, Code2, Copy, Download, Eye, FilePlus2, FileText, Link2, Maximize2, Minimize2,
  PanelRightOpen, Pencil, Redo2, Replace, Undo2, X } from '@lucide/vue'
import { undo, redo, undoDepth, redoDepth, isolateHistory } from '@codemirror/commands'
import { writingExtensions } from '../editor'
import { useAutosave } from '../autosave'
import { previewMarkdown } from '../preview'
import type { EditorNote } from '../workspaces'
import { canApplyRewrite } from '../ai'
import ContextMenu from './ContextMenu.vue'

const props = defineProps<{ note: EditorNote; index: number; count: number; maximized: boolean; active: boolean }>()
const emit = defineEmits<{
  action: [action: 'add' | 'replace' | 'create' | 'rename' | 'close' | 'maximize' | 'relevants' | 'remind' | 'export' | 'delete']
  activate: []
}>()
const menu = ref<{ x: number; y: number }>()
const actions = ref<HTMLButtonElement>()
function showMenu() {
  const rect = actions.value!.getBoundingClientRect()
  menu.value = {x: rect.right - 228, y: rect.bottom + 5}
}
function stamp(withTime: boolean) {
  if (mode.value !== 'raw' || !view.hasFocus) return
  const now = new Date()
  const pad = (n:number) => String(n).padStart(2,'0')
  const date = [now.getFullYear(),pad(now.getMonth()+1),pad(now.getDate())].join('-')
  const time = [now.getHours(),now.getMinutes(),now.getSeconds()].map(pad).join(':')
  view.dispatch({...view.state.replaceSelection(date + (withTime ? ' ' + time : '') + ':\n'), scrollIntoView:true, userEvent:'input.type'})
}
const clipboardError = ref(false)
const host = ref<HTMLElement>()
const rendered = ref<HTMLElement>()
const mode = ref(props.note.mode)
const html = ref('')
let previewTop = props.note.previewTop
let previewLeft = props.note.previewLeft
let view: EditorView
let restoreFrame: number
let clickTimer: number | undefined
let disposed = false
const { dirty, problem, changed, flush, cancelTimers } = useAutosave(props.note, () => view, () => ({
  mode: mode.value, previewTop, previewLeft,
}))

function focus() {
  if (mode.value === 'preview') rendered.value?.focus({ preventScroll: true })
  else view?.focus()
}
const scroll = () => changed(false)
function previewScroll() {
  if (!rendered.value || mode.value !== 'preview') return
  previewTop = rendered.value.scrollTop
  previewLeft = rendered.value.scrollLeft
  changed(false)
}
function restorePreview() {
  if (!rendered.value) return
  rendered.value.scrollTop = previewTop
  rendered.value.scrollLeft = previewLeft
}
async function toggleMode() {
  if (mode.value === 'raw') {
    closeSearchPanel(view)
    html.value = previewMarkdown(view.state.doc.toString())
    mode.value = 'preview'
  } else {
    previewScroll()
    mode.value = 'raw'
    html.value = ''
  }
  changed(false)
  await nextTick()
  if (mode.value === 'preview') restorePreview()
  focus()
  void flush()
}

function context(e: MouseEvent) {
  if ((e.target as Element).closest('dialog, .cm-panels') || e.shiftKey) return
  if (mode.value === 'raw' && !view.state.selection.main.empty && host.value?.contains(e.target as Node)) return
  clearTimeout(clickTimer)
  e.preventDefault()
  emit('activate')
  menu.value = { x: e.clientX, y: e.clientY }
}
function titleClick(e: MouseEvent) {
  clearTimeout(clickTimer)
  if (!e.detail || props.count === 1) return emit('action', 'replace')
  if (e.detail === 1) clickTimer = window.setTimeout(() => emit('action', 'replace'), 360)
}
function maximize() {
  clearTimeout(clickTimer)
  if (props.count > 1) emit('action', 'maximize')
}
async function copyMarkdown() {
  try {
    await navigator.clipboard.writeText(view.state.doc.toString())
    clipboardError.value = false
  } catch { clipboardError.value = true }
}

onMounted(() => {
  const note = props.note
  const from = Math.min(note.scrollFrom, note.markdown.length)
  view = new EditorView({
    parent: host.value,
    doc: note.markdown,
    scrollTo: EditorView.scrollIntoView(from, { y: 'start', yMargin: 0 }),
    selection: {
      anchor: Math.min(note.anchor, note.markdown.length),
      head: Math.min(note.cursor, note.markdown.length),
    },
    extensions: [
      writingExtensions,
      EditorView.updateListener.of(update => {
        if (!disposed && (update.docChanged || update.selectionSet)) changed(update.docChanged)
      }),
      EditorView.domEventHandlers({ blur: () => { if (!disposed) void flush() } }),
    ],
  })
  if (mode.value === 'preview') html.value = previewMarkdown(note.markdown)
  if (props.active) focus()
  // Wait for CodeMirror's virtual line measurements before restoring offsets.
  restoreFrame = requestAnimationFrame(() => {
    view.scrollDOM.scrollTop = view.lineBlockAt(from).top + note.scrollOffset
    view.scrollDOM.scrollLeft = note.scrollLeft
    view.scrollDOM.addEventListener('scroll', scroll)
    if (mode.value === 'preview') restorePreview()
  })
  window.addEventListener('blur', flush)
})
onBeforeUnmount(() => {
  disposed = true
  clearTimeout(clickTimer)
  cancelAnimationFrame(restoreFrame)
  cancelTimers()
  view.scrollDOM.removeEventListener('scroll', scroll)
  window.removeEventListener('blur', flush)
  view.destroy()
})
async function applyRewrite(original: string, markdown: string) {
  const current = view.state.doc.toString()
  if (!canApplyRewrite(current, original, markdown)) {
    throw new Error('The document changed after this rewrite started. Discard this proposal and request a new rewrite to preserve your latest edits.')
  }
  if (!await flush()) throw new Error(problem.value || 'Save the original document before accepting a rewrite.')
  if (current !== markdown) {
    view.dispatch({ changes:{from:0,to:view.state.doc.length,insert:markdown}, selection:{anchor:0},
      annotations:isolateHistory.of('full'), userEvent:'input.ai' })
    if (mode.value === 'preview') html.value = previewMarkdown(markdown)
  }
  if (!await flush()) {
    const reason = problem.value || 'Could not save the rewrite.'
    if (current !== markdown) {
      undo(view)
      if (mode.value === 'preview') html.value = previewMarkdown(view.state.doc.toString())
    }
    throw new Error(reason + ' The editor has kept the original text; the proposal is still available here.')
  }
  if (mode.value === 'raw') await toggleMode()
}
defineExpose({ flush, focus, toggleMode, stamp, showMenu, applyRewrite })
</script>

<template>
  <section class="note" :class="{ multiple: count > 1 && !maximized, active }"
    :aria-label="note.documentTitle + ' in ' + note.title"
    @contextmenu="context" @focusin="emit('activate')" @pointerdown="emit('activate')">
    <div class="document-title">
      <button class="doc-name" :title="note.title + ' / ' + note.documentTitle + ' · Switch document (Ctrl+O) · Options (Shift+F10)' + (count > 1 ? ' · Double-click to maximise or restore' : '')"
        @click="titleClick" @dblclick.prevent="maximize">
        <FileText :size="17" />
        <span class="doc-label">{{ note.documentTitle }}</span>
        <ChevronDown class="chevron" :size="13" />
      </button>
      <span v-if="index > 0" class="origin" :title="note.title" @dblclick="maximize">{{ note.title }}</span>
      <span class="status">
        <Minimize2 v-if="maximized" :size="14" aria-label="Maximised" />
        <template v-if="!problem">
          <span v-if="dirty">Saving…</span>
          <span v-else class="saved" title="Saved"><Check :size="14" /><span>Saved</span></span>
        </template>
      </span>
      <div class="doc-actions">
        <button :title="mode === 'raw' ? 'Preview Markdown (Ctrl+Shift+P)' : 'Edit Markdown (Ctrl+Shift+P)'"
          :aria-label="mode === 'raw' ? 'Preview Markdown' : 'Edit Markdown'" @click="toggleMode">
          <Eye v-if="mode === 'raw'" :size="16" /><Code2 v-else :size="16" />
          <span>{{ mode === 'raw' ? 'Preview' : 'Edit' }}</span>
        </button>
        <button ref="actions" title="Document actions (Shift+F10)" aria-label="Document actions" @click="showMenu"><Ellipsis :size="17" /></button>
        <button title="Close panel (Ctrl+W)" aria-label="Close panel" @click="emit('action','close')"><X :size="16" /></button>
      </div>
    </div>
    <div v-if="problem" class="failure" role="alert">
      <span>{{ problem }}</span>
      <button class="secondary" @click="flush">Retry</button>
    </div>
    <div class="paper">
      <div ref="host" class="editor" :class="{ invisible: mode !== 'raw' }" :inert="mode !== 'raw'"></div>
      <div ref="rendered" class="preview" tabindex="0" :class="{ invisible: mode !== 'preview' }"
        :inert="mode !== 'preview'" aria-label="Read-only Markdown preview" @scroll="previewScroll">
        <article v-if="html" v-html="html"></article>
        <p v-else-if="mode === 'preview'" class="empty-preview">This document is empty.</p>
      </div>
    </div>
    <button v-if="clipboardError" class="navigation-error" @click="clipboardError = false">Clipboard unavailable. Use Ctrl+A, Ctrl+C to copy. · Dismiss</button>
    <ContextMenu v-if="menu" v-bind="menu" :label="note.documentTitle" @dismiss="menu = undefined">
      <button role="menuitem" @click="emit('action','replace')"><Replace /> Switch document <small>Ctrl+O</small></button>
      <button v-if="count < 4" role="menuitem" @click="emit('action','add')"><PanelRightOpen /> Open beside <small>CTRL+SHIFT+B</small></button>
      <button role="menuitem" @click="emit('action','create')"><FilePlus2 /> New document</button>
      <button role="menuitem" @click="emit('action','rename')"><Pencil /> Rename</button>
      <hr />
      <button role="menuitem" @click="toggleMode">
        <template v-if="mode === 'raw'"><Eye /> Preview</template>
        <template v-else><Code2 /> Raw Markdown</template>
        <small>Ctrl+Shift+P</small>
      </button>
      <button v-if="count > 1" role="menuitem" @click="maximize">
        <template v-if="maximized"><Minimize2 /> Restore</template>
        <template v-else><Maximize2 /> Maximise</template>
      </button>
      <button role="menuitem" @click="copyMarkdown"><Copy /> Copy Markdown</button>
      <template v-if="mode === 'raw'">
        <button role="menuitem" @click="nextTick(() => openSearchPanel(view))"><Search /> Find &amp; replace <small>Ctrl+F</small></button>
        <button role="menuitem" :disabled="!undoDepth(view.state)" @click="undo(view)"><Undo2 /> Undo</button>
        <button role="menuitem" :disabled="!redoDepth(view.state)" @click="redo(view)"><Redo2 /> Redo</button>
      </template>
      <hr />
      <button v-if="index === 0" role="menuitem" @click="emit('action','remind')"><Bell /> Thought reminder… <small>CTRL+T+M</small></button>
      <button role="menuitem" @click="emit('action','relevants')"><Link2 /> Relevant thoughts…</button>
      <button role="menuitem" title="Export the current thought and its direct links (Ctrl+Shift+E)" @click="emit('action','export')"><Download /> Export thought…</button>
      <button role="menuitem" @click="emit('action','close')"><X /> Close panel <small>Ctrl+W</small></button>
      <button v-if="note.ownerId === note.thoughtId" role="menuitem" class="trash" @click="emit('action','delete')"><Trash2 /> Delete document…</button>
    </ContextMenu>
  </section>
</template>

<style scoped>
.note {
  --page: min(860px, 86cqw);
  --tone: var(--accent);
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  background: radial-gradient(ellipse 90% 280px at 45% 0%, color-mix(in srgb, var(--tone) 5%, transparent), transparent), #0b0e16;
}
.multiple {
  --page: min(900px, calc(100cqw - clamp(30px, 8cqw, 60px)));
  --writing-size: 15px;
  --writing-pad: 17px;
}
.multiple.active { box-shadow: inset 0 2px color-mix(in srgb, var(--tone) 72%, transparent); }
.document-title, .failure {
  width: var(--page);
  margin: 0 auto;
  display: flex;
  align-items: center;
  gap: 10px;
}
.document-title { flex: none; padding: clamp(20px, 5vh, 52px) 0 16px; border-bottom: 1px solid #ffffff13; }
.multiple .document-title { padding: 15px 0 12px; }
.doc-name {
  font-size: 17px; font-weight: 540; letter-spacing: -.025em; min-width: 0;
  color: #f2f4ff; padding: 2px 0; border-radius: 4px; gap: 8px;
}
.doc-name svg { color: var(--tone); }
.doc-name .chevron { color: #808ba6; margin-left: -3px; }
.doc-name:hover, .doc-name:hover .chevron { color: var(--tone); }
.doc-label, .origin { text-overflow: ellipsis; white-space: nowrap; overflow: hidden; }
.multiple .doc-name { font-size: 15px; }
.origin { font-size: 12px; color: #a6afc6; padding-left: 11px; border-left: 1px solid #ffffff29; max-width: 43%; }
.status, .status > span { display: flex; align-items: center; gap: 5px; }
.status { margin-left: auto; font-size: 12px; color: #949fb6; gap: 13px; }
.saved svg { color: #72d6b5; }
.view-mode { color: var(--tone); }
.doc-actions { display:flex; flex:none; align-items:center; gap:2px; }
.doc-actions button { color:#a3aec8; font-size:12px; gap:5px; border-radius:6px; height:26px; padding:0 6px; }
.doc-actions button:first-child { color:var(--tone); background:color-mix(in srgb,var(--tone) 8%,transparent); }
.doc-actions button:hover { background:#ffffff15; color:white; }
.doc-actions button:last-child:hover, .trash { color:#ff9ea5; }
@container (max-width: 470px) {
  .doc-actions span, .status .saved { display:none; }
  .doc-actions button { padding:0 4px; }
}
@container (max-width: 310px) {
  .origin,.status { display:none !important; }
  .doc-actions { margin-left:auto; }
  .doc-name > svg:first-child { display:none; }
}
.paper { position: relative; min-height: 0; flex: 1; user-select: text; }
.editor, .preview { position: absolute; inset: 0; }
.invisible { visibility: hidden; pointer-events: none; }
.failure { padding: 10px 0; color: #ffb3b7; justify-content: space-between; user-select: text; font-size: 13px; max-height: 45%; overflow: auto; }
.preview { overflow: auto; scrollbar-color: #33394b transparent; scrollbar-width: thin; outline: none; }
article, .empty-preview { width: var(--page); margin: 0 auto; padding: var(--writing-pad, 23px) 0 16vh; }
article { font-size: var(--writing-size, 16px); line-height: 1.72; color: #d2dbed; overflow-wrap: anywhere; }
.empty-preview { color: #98a2be; }
article :deep(:is(h1,h2,h3,h4,h5,h6)) {
  font-weight: 590; letter-spacing: -.028em; line-height: 1.3; margin: 1.2em 0 .55em;
  padding: 0; max-width: none; white-space: normal; color: #eff3ff;
}
article :deep(h1) { font-size: 1.88em; }
article :deep(h2) { font-size: 1.46em; }
article :deep(h3) { font-size: 1.2em; }
article :deep(p) { margin: 0 0 .9em; }
article :deep(ul), article :deep(ol) { padding-left: 1.45em; }
article :deep(li::marker), article :deep(a) { color: var(--tone); }
article :deep(a) { text-decoration: underline; text-underline-offset: 3px; }
article :deep(strong) { color: #f3f6ff; font-weight: 620; }
article :deep(code) { font: .91em/1.65 'Cascadia Mono', Consolas, monospace; background: #9faaf417; border-radius: 5px; padding: .12em .3em; color: #8de1d2; }
article :deep(pre) { overflow: auto; background: #070a12; border-radius: 9px; border: 1px solid #ffffff15; padding: 14px 17px; }
article :deep(pre code) { padding: 0; background: none; }
article :deep(blockquote) { border-left: 2px solid var(--tone); padding: 10px 16px; margin: 1em 0; background: color-mix(in srgb, var(--tone) 6%, transparent); color: #c3cdea; }
article :deep(blockquote > :last-child) { margin-bottom: 0; }
article :deep(table) { border-collapse: collapse; margin-bottom: 16px; width: 100%; }
article :deep(th), article :deep(td) { border: 1px solid #ffffff22; text-align: left; padding: 6px 10px; }
article :deep(th) { color: var(--tone); background: #ffffff06; }
article :deep(hr) { border: 0; height: 1px; background: #ffffff21; margin: 1.5em 0; }
article :deep(> :first-child) { margin-top: 0; }
@container (max-width: 600px) {
  .status > span > span { display: none; }
  .document-title { gap: 7px; }
  .status { gap: 7px; }
}
@container (max-width: 380px) {
  .origin { max-width: 30%; font-size: 11px; padding-left: 6px; }
  .doc-name { gap: 5px; }
  .doc-name .chevron { display: none; }
  .multiple .doc-name { font-size: 13px; }
}
</style>
