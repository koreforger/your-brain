<script setup lang="ts">
import { statuses, type Status } from '../status'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, Check, CircleAlert, Copy, FileText, Folder, FolderOpen, GitFork, Link2, LoaderCircle, Sparkle } from '@lucide/vue'
import Modal from './Modal.vue'
import { message } from '../thoughts'

interface Item {
  id: string
  title: string
  dependency: boolean
  relevant: boolean
  status: Status
  documents: number
}
interface Preview { token: string; folder: string; items: Item[] }
interface Destination { path: string; exists: boolean; copy: string | null; backup: string | null }
interface Receipt { path: string; backup: string | null }
const props = defineProps<{ workspace: string; id: string }>()
const emit = defineEmits<{ dismiss: []; working: [value: boolean] }>()
const preview = shallowRef<Preview>()
const conflict = shallowRef<Destination>()
const receipt = shallowRef<Receipt>()
const activity = ref('')
const error = ref('')
const copied = ref(false)
const title = computed(() => receipt.value ? 'Export complete' : conflict.value ? 'Folder already exists' : 'Export thought')
const docs = computed(() => preview.value?.items.reduce((count, item) => count + item.documents, 0) ?? 0)
const duplicates = computed(() => {
  const titles = new Set<string>(), repeated = new Set<string>()
  for (const item of preview.value?.items ?? []) {
    if (titles.has(item.title)) repeated.add(item.title)
    titles.add(item.title)
  }
  return repeated
})
function working(label: string) {
  activity.value = label
  emit('working', !!label)
}
async function perform(label: string, task: () => Promise<void>) {
  if (activity.value) return
  error.value = ''
  working(label)
  try { await task() }
  catch (e) { error.value = message(e) }
  finally { working('') }
}
function prepare() {
  return perform('Gathering documents…', async () => {
    preview.value = await invoke<Preview>('prepare_export', { workspace: props.workspace, id: props.id })
  })
}
async function write(mode: 'new' | 'replace' | 'copy') {
  working('Writing Markdown…')
  conflict.value = undefined
  receipt.value = await invoke<Receipt>('export_thought', { token: preview.value!.token, mode })
}
function choose() {
  return perform('Choosing folder…', async () => {
    const choice = await invoke<Destination | null>('choose_export_folder', { token: preview.value!.token })
    if (!choice) return
    if (choice.exists) conflict.value = choice
    else await write('new')
  })
}
function reveal() {
  return perform('Opening folder…', () => invoke('show_export', { token: preview.value!.token }))
}
async function copyPath() {
  try {
    await navigator.clipboard.writeText(receipt.value!.path)
    copied.value = true
  } catch { error.value = 'Select the folder path and press Ctrl+C to copy it.' }
}
onMounted(prepare)
onBeforeUnmount(() => {
  if (preview.value) void invoke('release_export', { token: preview.value.token }).catch(() => {})
})
</script>

<template>
  <Modal :title="title" :busy="!!activity" @dismiss="emit('dismiss')">
    <div class="export">
      <template v-if="receipt">
        <div class="hero success">
          <div class="symbol"><Check :size="23" /></div>
          <div><strong>{{ docs }} {{ docs === 1 ? 'document' : 'documents' }} exported</strong>
            <small>Start with <b>_context.md</b> for the full overview.</small></div>
        </div>
        <div class="path">
          <span>{{ receipt.path }}</span>
          <button class="icon-button" :aria-label="copied ? 'Copied' : 'Copy folder path'" @click="copyPath">
            <Check v-if="copied" :size="16" /><Copy v-else :size="16" />
          </button>
        </div>
        <p v-if="receipt.backup">Previous folder saved at <span class="selectable">{{ receipt.backup }}</span></p>
      </template>
      <template v-else-if="conflict">
        <div class="hero warning">
          <div class="symbol"><CircleAlert :size="23" /></div>
          <strong class="selectable">{{ conflict.path }}</strong>
        </div>
        <p>Keep both to save the new export at <span class="selectable">{{ conflict.copy }}</span>.</p>
        <p v-if="conflict.backup">Replace moves the entire previous folder to <span class="selectable">{{ conflict.backup }}</span> before putting the new export in its place.</p>
        <p v-else>The existing folder or file will stay untouched.</p>
      </template>
      <template v-else-if="preview">
        <div class="hero">
          <div class="symbol"><Folder :size="23" /></div>
          <div><strong :title="preview.folder">{{ preview.folder }}</strong>
            <small>{{ preview.items.length }} {{ preview.items.length === 1 ? 'thought' : 'thoughts' }} · {{ docs }} {{ docs === 1 ? 'document' : 'documents' }} · Markdown</small></div>
        </div>
        <div class="inventory" role="list" aria-label="Included thoughts" tabindex="0">
          <div v-for="item in preview.items" :key="item.id" class="item" role="listitem">
            <GitFork v-if="item.dependency" :size="17" class="dep" />
            <Link2 v-else-if="item.relevant" :size="17" class="link" />
            <Sparkle v-else :size="17" class="main" />
            <div class="details">
              <span :title="item.title">{{ item.title }}</span>
              <small>{{ item.dependency ? (item.relevant ? 'Dependency · Relevant' : 'Dependency') : item.relevant ? 'Relevant' : 'Primary thought' }}<template v-if="duplicates.has(item.title)"> · {{ item.id.slice(0,8) }}</template></small>
            </div>
            <small :style="{color:statuses[item.status].colour}">{{ statuses[item.status].label }}</small>
            <small class="count" :title="item.documents + ' documents'"><FileText :size="13" />{{ item.documents }}</small>
          </div>
        </div>
        <p>Includes direct links, even to completed thoughts. Start with <b>_context.md</b> for the document list and links.</p>
      </template>
      <p v-if="error" role="alert" class="problem">{{ error }}</p>
      <div v-if="activity" role="status" class="progress"><LoaderCircle :size="16" />{{ activity }}</div>
      <div v-else class="form-buttons">
        <template v-if="receipt">
          <button class="secondary" @click="emit('dismiss')">Done</button>
          <button class="primary" @click="reveal"><FolderOpen :size="16" /> Open folder</button>
        </template>
        <template v-else-if="conflict">
          <button class="back" @click="conflict = undefined">Back</button>
          <button v-if="conflict.backup" class="secondary" @click="perform('Writing Markdown…', () => write('replace'))">Replace</button>
          <button class="primary" @click="perform('Writing Markdown…', () => write('copy'))">Keep both</button>
        </template>
        <template v-else>
          <button class="secondary" @click="emit('dismiss')">Cancel</button>
          <button v-if="preview" class="primary" @click="choose">Choose folder <ArrowRight :size="16" /></button>
          <button v-else class="primary" @click="prepare">Retry</button>
        </template>
      </div>
    </div>
  </Modal>
</template>

<style scoped>
.export { font-size: 13px; overflow-wrap: anywhere; }
.hero, .item, .count, .path, .progress { display: flex; align-items: center; }
.hero {
  --tone: var(--accent);
  position: relative; gap: 13px; padding: 14px; border-radius: 12px;
  background: radial-gradient(ellipse 90% 150% at 5% 0%, color-mix(in srgb, var(--tone) 16%, transparent), transparent), #ffffff04;
  border: 1px solid color-mix(in srgb, var(--tone) 18%, transparent);
}
.symbol {
  flex: none; width: 39px; height: 39px; display: grid; place-items: center; color: var(--tone);
  border-radius: 11px; background: color-mix(in srgb, var(--tone) 13%, transparent);
  box-shadow: inset 0 1px #ffffff19;
}
.hero > div, .details { min-width: 0; }
.hero strong { font-size: 15px; font-weight: 560; letter-spacing: -.025em; }
.hero > div strong, .details span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
small { display: block; color: #aab4ca; font-size: 12px; line-height: 1.5; }
.hero small { margin-top: 3px; }
.inventory { max-height: min(32vh,270px); overflow: auto; scrollbar-width: thin; margin-top: 10px; }
.item { padding: 10px 7px; gap: 12px; border-bottom: 1px solid #ffffff0d; }
.details { flex: 1; }
.details span { font-size: 14px; margin-bottom: 2px; }
.count { gap: 5px; font-variant-numeric: tabular-nums; color: #bfcae1; }
.main, b { color: var(--accent); font-weight: 540; }
.success { --tone: #79e6c4; }
.warning { --tone: #f3be88; }
.dep { color: #beacff; }
.link { color: #72dcc9; }
p { line-height: 1.56; color: #aab4ca; margin: 15px 0 0; }
p.problem { color: #ffb3b7; }
.path { gap: 8px; padding: 9px 2px; margin-top: 8px; justify-content: space-between; }
.path button { flex: none; }
.selectable, .path span { user-select: text; color: #e4e9fa; }
.back { margin-right: auto; color: var(--accent); }
.progress { justify-content: center; color: var(--accent); gap: 8px; margin-top: 18px; min-height: 38px; }
.progress svg { animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(1turn); } }
@media (max-height: 610px) {
  .inventory { max-height: 184px; }
  .hero { padding: 9px; }
  .item { padding: 4px 7px; }
  .form-buttons, p { margin-top: 12px; }
}
</style>
