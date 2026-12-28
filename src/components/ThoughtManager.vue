<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import ContextMenu from './ContextMenu.vue'
import { invoke } from '@tauri-apps/api/core'
import ReminderButton from './ReminderButton.vue'
import { filters, initialFilter, matchesStatus, statuses, type Status, type StatusFilter } from '../status'
import { shortTime } from '../reminders'
import { Pin, PinOff, Trash2, Palette } from '@lucide/vue'
import { previewMarkdown } from '../preview'
import { clock, colours, pinned, settings, setPreference, type Target, type Edit } from '../preferences'
import { Download, BookOpen, Network, Link2, GitFork } from '@lucide/vue'
import RelationshipDialog from './RelationshipDialog.vue'
import { loadRelationships, type Relationships, type Link } from '../relationships'
import { ArrowUpRight, Check, CircleCheck, CircleDot, CirclePause, Lightbulb, ChevronDown, ListFilter, FileText, Flag, Pencil, Plus, RotateCcw, Search, X } from '@lucide/vue'
import { flagHue, message, updateThought, useRows, useThoughts, type Thought } from '../thoughts'
import ThoughtDetails from './ThoughtDetails.vue'
import NeuralSky from './NeuralSky.vue'
import brain from '../assets/neural.png'

const DependencyGraph = defineAsyncComponent(() => import('./DependencyGraph.vue'))

const props = defineProps<{ workspace: string; showCompleted: boolean; busy: boolean; remove: (id: string) => Promise<void> }>()
const emit = defineEmits<{ selected: [item?: Target]; refresh: []; remind: [item: Target]; appearance: []; export: [id: string]; demote: [id:string]; create: []; open: [id: string]; visibility: [show: boolean] }>()
const { query, results, problem, loading, duplicates, reload } = useThoughts(props.workspace, true)
const storageKey = 'status-filter:' + props.workspace
const filter = ref<StatusFilter>(initialFilter(localStorage.getItem(storageKey), props.showCompleted))
const completed = computed(() => filter.value === 'ALL' || filter.value === 'DONE')
const symbols = { IDEA: Lightbulb, IN_PROGRESS: CircleDot, ON_HOLD: CirclePause, DONE: CircleCheck }
watch(filter, value => localStorage.setItem(storageKey, value))
const flag = ref('')
const search = ref<HTMLInputElement>()
const list = ref<HTMLElement>()
const chosen = ref('')
const menu = ref<{ x: number; y: number; item: Thought }>()
function context(event: MouseEvent, item: Thought) {
  if (saving.value || loading.value || props.busy) return
  chosen.value = item.id
  menu.value = { x: event.clientX, y: event.clientY, item }
}
const editing = ref<Thought>()
const saving = ref(false)
const failure = ref('')
const items = computed(() => results.value.items.filter(t =>
  matchesStatus(t.status,filter.value) && (!flag.value || t.flags.includes(flag.value))))
const filtered = computed(() => !!(query.value || flag.value || !['OPEN','ALL'].includes(filter.value)))
function clearFilters() {
  query.value = ''
  flag.value = ''
  filter.value = 'ALL'
}
function changeStatus(item: Thought, event: Event) {
  const control = event.target as HTMLSelectElement
  const status = control.value as Status
  control.value = item.status
  void setStatus(item, status)
}
async function setStatus(item: Thought, status: Status) {
  if (status === item.status || saving.value || loading.value || props.busy) return
  chosen.value = item.id
  saving.value = true
  failure.value = ''
  try {
    await invoke('set_thought_status', { workspace: props.workspace, id: item.id, expected: item.status, status })
  } catch (e) {
    failure.value = message(e)
  } finally {
    saving.value = false
    void syncLinks()
    reload()
    focus()
  }
}
const { rows, more, reveal, reset } = useRows(items)
const current = computed(() => items.value.find(t => t.id === chosen.value) ?? items.value[0])
const deleting = ref(false)
const dragging = ref('')
const drop = ref('')
const after = ref(false)
const html = computed(() => previewMarkdown(current.value?.excerpt ?? ''))
watch(current, item => emit('selected', item), { immediate: true })
const pinCount = computed(() => items.value.filter(t => pinned(t.id)).length)
function focus() { list.value?.focus({preventScroll:true}) }
defineExpose({ focus, togglePin: () => current.value && pin(current.value),
  refreshStatus: () => { reload(); void syncLinks() } })
async function arrange(item: Thought, request: Edit) {
  if (saving.value || loading.value || props.busy) return
  chosen.value = item.id
  failure.value = ''
  saving.value = true
  try {
    await setPreference(props.workspace, item.id, request)
    reload()
    focus()
  } catch (e) { failure.value = message(e) }
  finally { saving.value = false }
}
function remind(item: Thought) {
  if (props.busy || saving.value) return
  chosen.value = item.id
  emit('remind', item)
}
function scheduled(id: string) {
  const at = settings.value[id]?.remindAt
  return at ? shortTime(at, clock.value) : ''
}
function pin(item: Thought) { void arrange(item, {kind:'pin', pinned: !pinned(item.id)}) }
function startDrag(event: DragEvent, item: Thought) {
  if (!event.dataTransfer || !pinned(item.id)) return
  dragging.value = item.id
  event.dataTransfer.effectAllowed = 'move'
  event.dataTransfer.setData('text/plain', item.id)
}
function over(event: DragEvent, item: Thought) {
  if (!dragging.value || item.id === dragging.value || !pinned(item.id)) return
  event.preventDefault()
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  after.value = event.clientY > rect.top + rect.height / 2
  drop.value = item.id
}
function finish(target: string) {
  const item = items.value.find(t => t.id === dragging.value)
  if (item && drop.value === target && pinned(target)) void arrange(item, {kind:'move', target, after: after.value})
  dragging.value = drop.value = ''
}
const tab = ref<'details' | 'graph'>()
const relationships = shallowRef<Relationships>()
const graphView = ref<InstanceType<typeof DependencyGraph>>()
const relationError = ref('')
const dialog = ref<{ kind: 'dependencies' | 'relevants'; owner: string; unlink?: Link }>()
const graphVisible = computed(() => tab.value ? tab.value === 'graph' : !!relationships.value?.dependencies.length)
const relevantCount = computed(() => relationships.value?.relevants.filter(l => l.source === current.value?.id).length ?? 0)
let revision = 0

async function syncLinks() {
  const request = ++revision
  relationError.value = ''
  try {
    const data = await loadRelationships(props.workspace)
    if (request === revision) relationships.value = data
  } catch (e) {
    if (request === revision) relationError.value = message(e)
  }
}
onMounted(() => {
  void syncLinks()
  if (document.activeElement === document.body) focus()
})

function manage(owner: string, unlink?: Link) {
  dialog.value = { kind: 'dependencies', owner, unlink }
}
function changed(data: Relationships) {
  revision++
  relationships.value = data
  relationError.value = ''
  if (dialog.value?.kind === 'dependencies') tab.value = 'graph'
}
function openLinked(id: string) {
  dialog.value = undefined
  emit('open', id)
}
const date = new Intl.DateTimeFormat(undefined, { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' })

watch(completed, show => emit('visibility', show), {immediate:true})
let enterPending = false
watch([query, flag, filter], () => {
  enterPending = false
  chosen.value = ''
  reset()
  list.value?.scrollTo(0, 0)
})
watch(results, () => {
  const index = items.value.findIndex(t => t.id === chosen.value)
  if (index >= 0) {
    reveal(index)
    void nextTick(() => list.value?.querySelector('[aria-selected=true]')?.scrollIntoView({block:'nearest'}))
  }
  else if (chosen.value) {
    chosen.value = ''
    list.value?.scrollTo(0, 0)
  }
  if (enterPending && current.value) open(current.value)
  enterPending = false
})

function edit(item: Thought, remove = false) {
  deleting.value = remove
  if (saving.value || loading.value || props.busy) return
  chosen.value = item.id
  failure.value = ''
  editing.value = item
}

async function save(item: Thought, remove = false) {
  if (saving.value || props.busy) return
  saving.value = true
  failure.value = ''
  try {
    if (remove) await props.remove(item.id)
    else await updateThought(props.workspace, item)
    editing.value = undefined
    if (!remove) emit('refresh')
    void syncLinks()
    reload()
  } catch (e) {
    failure.value = message(e)
  } finally {
    saving.value = false
  }
}

function open(item: Thought) {
  if (!loading.value && !saving.value && !props.busy) emit('open', item.id)
}

async function move(direction: number) {
  const index = items.value.findIndex(item => item.id === current.value?.id)
  const target = items.value[Math.max(0, Math.min(items.value.length - 1, index + direction))]
  if (!target) return
  reveal(items.value.indexOf(target))
  chosen.value = target.id
  await nextTick()
  list.value?.querySelector<HTMLElement>('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' })
}

function shortcuts(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]')) return
  const picked = current.value
  if (picked && !props.busy && !loading.value && !saving.value) {
    if (event.target === list.value && event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey &&
      ['ArrowUp','ArrowDown'].includes(event.key) && pinned(picked.id)) {
      event.preventDefault()
      const down = event.key === 'ArrowDown'
      const other = items.value[items.value.indexOf(picked) + (down ? 1 : -1)]
      if (other && pinned(other.id)) void arrange(picked, {kind:'move', target:other.id, after:down})
      return
    }
    if (event.ctrlKey && event.shiftKey && event.key === 'Delete') {
      event.preventDefault(); edit(picked,true); return
    }
    if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
      event.preventDefault()
      const rect = list.value?.querySelector('[aria-selected=true]')?.getBoundingClientRect()
      menu.value = {x: (rect?.left ?? 0) + 45, y: rect?.top ?? 100, item:picked}
      return
    }
    if (event.key === 'F2') {event.preventDefault(); edit(picked); return}
  }
  if (event.ctrlKey && event.shiftKey && event.code === 'KeyE' && current.value) {
    event.preventDefault()
    if (!saving.value && !loading.value && !props.busy) emit('export', current.value.id)
    return
  }
  if (event.ctrlKey && event.code === 'KeyF') {
    event.preventDefault()
    search.value?.select()
    return
  }
  if (event.ctrlKey || event.altKey || event.metaKey) return
  if (event.key === 'Escape' && event.target === search.value) {
    query.value = ''
    list.value?.focus()
    return
  }
  if (event.target instanceof HTMLButtonElement && list.value?.contains(event.target) &&
      ['ArrowDown', 'ArrowUp', 'ArrowLeft'].includes(event.key)) {
    event.preventDefault()
    focus()
    if (event.key !== 'ArrowLeft') void move(event.key === 'ArrowDown' ? 1 : -1)
    return
  }
  if (event.target === list.value && event.key === 'ArrowRight') {
    event.preventDefault()
    list.value?.querySelector<HTMLButtonElement>('[aria-selected=true] button')?.focus()
    return
  }
  if (event.target instanceof HTMLSelectElement || event.target instanceof HTMLButtonElement) return
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    move(event.key === 'ArrowDown' ? 1 : -1)
  } else if (event.key === 'Enter' && (current.value || loading.value)) {
    event.preventDefault()
    if (loading.value) enterPending = true
    else if (current.value) open(current.value)
  } else if (event.key === 'F2' && current.value) {
    event.preventDefault()
    edit(current.value)
  }
}
onMounted(() => window.addEventListener('keydown', shortcuts))
onUnmounted(() => window.removeEventListener('keydown', shortcuts))
</script>

<template>
  <div class="library">
    <aside>
      <header>
        <h1>Thoughts</h1>
        <button class="primary" title="New thought (Ctrl+N)" @click="emit('create')"><Plus :size="16" /> New thought</button>
      </header>
      <div class="search">
        <Search :size="16" />
        <input ref="search" v-model="query" placeholder="Search thoughts and documents" aria-label="Search thoughts and documents" autocomplete="off" />
        <button v-if="query" class="icon-button" title="Clear search" @click="query = ''; search?.focus()"><X :size="15" /></button>
      </div>
      <div class="filters">
        <div class="flags">
          <ListFilter :size="14" />
          <select v-model="filter" aria-label="Filter by status" title="Open includes Idea, In progress and On hold">
            <option v-for="(name,key) in filters" :key="key" :value="key">{{ name }}</option>
          </select>
        </div>
        <div class="flags">
          <Flag :size="13" />
          <select v-model="flag" aria-label="Filter by flag">
            <option value="">All flags</option>
            <option v-for="name in results.flags" :key="name">{{ name }}</option>
          </select>
        </div>
      </div>
      <div class="caption">{{ filtered ? 'Results' : pinCount ? 'Pinned' : 'Recently opened' }} <span>{{ pinCount && !filtered ? pinCount : items.length }}</span></div>
      <div ref="list" class="rows" tabindex="0" role="grid" aria-label="Thoughts" @scroll="more"
        :aria-activedescendant="current ? 'row-' + current.id : undefined" :aria-busy="loading">
        <template v-for="(item,i) in rows" :key="item.id">
        <div v-if="pinCount && i === pinCount && !filtered" class="caption recent" role="presentation">Recently opened <span>{{ items.length - pinCount }}</span></div>
        <div :id="'row-' + item.id" role="row" :style="colours(item.id)" :draggable="pinned(item.id)"
          :class="{ 'drop-before': drop === item.id && !after, 'drop-after': drop === item.id && after, pinned: pinned(item.id) }"
          @dragstart="startDrag($event,item)" @dragover="over($event,item)" @drop.prevent="finish(item.id)" @dragend="dragging = drop = ''"
          :aria-selected="current?.id === item.id" class="row"
          @click="chosen = item.id; list?.focus({preventScroll:true})" @dblclick="open(item)" @contextmenu.prevent="context($event, item)">
          <span class="indicator" role="gridcell"><Pin v-if="pinned(item.id)" :size="16" class="grip" fill="currentColor" aria-label="Pinned" />
          <component v-else :is="symbols[item.status]" :style="{color:statuses[item.status].colour}" :size="16" aria-hidden="true" /></span>
          <div role="gridcell">
            <div class="name" :title="item.title">{{ item.title }}</div>
            <div class="meta">
              <span class="status-chip" :style="{color: statuses[item.status].colour}" @click.stop @dblclick.stop>
                {{ statuses[item.status].label }} <ChevronDown :size="12" />
                <select :value="item.status" :aria-label="'Status of ' + item.title" :title="'Change status of ' + item.title + ' (CTRL+T+S)'"
                  :tabindex="current?.id === item.id ? 0 : -1" :disabled="saving || loading || busy"
                  @focus="chosen = item.id" @change="changeStatus(item, $event)">
                  <option v-for="(state,key) in statuses" :key="key" :value="key">{{ state.label }}</option>
                </select>
              </span>
              <span v-if="duplicates.has(item.title)">· {{ item.id.slice(0, 6) }}</span>
              <span v-for="f in item.flags.slice(0, 2)" :key="f" class="tag" :style="{ '--hue': flagHue(f) }">{{ f }}</span>
              <span v-if="item.flags.length > 2" class="more-flags">+{{ item.flags.length - 2 }}</span>
              <span v-if="item.flags.length" class="flag-count" :title="item.flags.join(', ')"><Flag :size="11" />{{ item.flags.length }}</span>
            </div>
            <div v-if="settings[item.id]?.remindAt" class="time" :class="{ now: settings[item.id]!.remindAt! <= clock }">{{ scheduled(item.id) }}</div>
            <div v-if="query && !loading && item.excerpt" class="match">{{ item.excerpt }}</div>
          </div>
          <span role="gridcell">
            <ReminderButton :item="item" :selected="current?.id === item.id" @remind="remind(item)" />
          </span>
        </div>
        </template>
        <p v-if="!loading && !items.length && !problem" class="empty">
          {{ filtered ? 'No matching thoughts.' : 'No open thoughts.' }}
        </p>
      </div>
    </aside>
    <section class="workspace-pane">
      <NeuralSky />
      <div v-if="current && !problem" class="switcher">
        <div class="tabs">
          <button :aria-pressed="graphVisible" @click="tab = 'graph'"><Network :size="15" /> Dependencies</button>
          <button :aria-pressed="!graphVisible" @click="tab = 'details'"><BookOpen :size="15" /> Details</button>
        </div>
        <button class="link-button" title="Manage dependencies for the focused thought" aria-label="Add dependency" @click="graphView ? graphView.manageFocus() : manage(current.id)">
          <GitFork :size="15" /> <span>Add dependency</span><Plus class="compact" :size="14" />
        </button>
      </div>
      <div v-if="relationError" class="problem" role="alert">{{ relationError }} <button @click="syncLinks">Retry</button></div>
      <p v-if="failure && !editing" role="alert" class="problem">{{ failure }}</p>
      <DependencyGraph v-if="graphVisible && current && !problem && relationships" ref="graphView"
        :data="relationships" :selected="current.id" :completed="completed"
        @manage="manage" @open="openLinked" @export="emit('export', $event)" @reveal="filter = 'ALL'" />
      <div v-else class="detail">
      <article>
        <img class="art" :src="brain" alt="" draggable="false" />
        <div v-if="problem" role="alert" class="problem">{{ problem }} <button class="secondary" @click="reload">Retry</button></div>
        <template v-else-if="current">
          <div class="subtitle">
            <span :style="{color:statuses[current.status].colour}">{{ statuses[current.status].label }}</span>
            <time>Opened {{ date.format(current.opened) }}</time>
          </div>
          <div class="heading">
            <h2>{{ current.title }}</h2>
            <button class="icon-button" :aria-pressed="pinned(current.id)" :title="pinned(current.id) ? 'Unpin (CTRL+T+P)' : 'Pin (CTRL+T+P)'" @click="pin(current)">
              <PinOff v-if="pinned(current.id)" :size="17" /><Pin v-else :size="17" />
            </button>
            <button class="icon-button trash" title="Delete thought" aria-label="Delete thought" @click="edit(current,true)"><Trash2 :size="16" /></button>
          </div>
          <p v-if="current.description" class="summary">{{ current.description }}</p>
          <div v-if="current.flags.length" class="assigned">
            <span v-for="f in current.flags" :key="f" class="tag" :style="{ '--hue': flagHue(f) }">{{ f }}</span>
          </div>
          <div class="document"><FileText :size="15" />{{ current.document }}</div>
          <div v-if="html" class="excerpt" v-html="html"></div>
          <div v-else class="excerpt">No notes yet.</div>
          <button class="relevants" @click="dialog = { kind: 'relevants', owner: current.id }">
            <Link2 :size="15" /> Relevant thoughts <span>{{ relevantCount }}</span>
          </button>
          <button class="relevants export" :disabled="saving || loading" title="Export thought (Ctrl+Shift+E)" @click="emit('export',current.id)">
            <Download :size="15" /> Export thought
          </button>
          <div class="commands">
            <button class="primary" :disabled="loading || saving" title="Open thought (Enter)" @click="open(current)">Open thought <ArrowUpRight :size="16" /></button>
            <button class="secondary" :disabled="loading || saving" title="Edit title, status and flags (F2)" @click="edit(current)"><Pencil :size="14" /> Edit</button>
            <button class="toggle" :disabled="saving || loading" @click="setStatus(current, current.status === 'DONE' ? 'IN_PROGRESS' : 'DONE')">
              <RotateCcw v-if="current.status === 'DONE'" :size="15" /><Check v-else :size="16" />{{ current.status === 'DONE' ? 'Reopen' : 'Mark done' }}
            </button>
          </div>
        </template>
        <template v-else-if="!loading">
          <h2>{{ filtered ? 'No matches' : 'All caught up' }}</h2>
          <button v-if="filtered" class="secondary" @click="clearFilters">Clear filters</button>
          <button v-else class="secondary" @click="filter = 'ALL'">Show all statuses</button>
        </template>
      </article>
      </div>
    </section>
    <ContextMenu v-if="menu" :x="menu.x" :y="menu.y" :label="menu.item.title" @dismiss="menu = undefined">
      <button role="menuitem" @click="open(menu.item)"><ArrowUpRight /> Open thought <small>Enter</small></button>
      <button role="menuitem" @click="edit(menu.item)"><Pencil /> Edit thought <small>F2</small></button>
      <hr />
      <button role="menuitem" @click="pin(menu.item)"><Pin /> {{ pinned(menu.item.id) ? 'Unpin' : 'Pin to top' }} <small>CTRL+T+P</small></button>
      <button role="menuitem" @click="emit('appearance')"><Palette /> Appearance… <small>CTRL+SHIFT+A</small></button>
      <button role="menuitem" @click="manage(menu.item.id)"><GitFork /> Manage dependencies</button>
      <button role="menuitem" @click="dialog = { kind: 'relevants', owner: menu.item.id }"><Link2 /> Relevant thoughts</button>
      <hr />
      <button role="menuitem" @click="emit('export', menu.item.id)"><Download /> Export thought…</button>
      <button role="menuitem" @click="emit('demote',menu.item.id);menu=undefined"><FileText /> Convert into another thought… <small>Ctrl+T+↓</small></button>
      <button role="menuitem" class="trash" @click="edit(menu.item,true)"><Trash2 /> Delete thought…</button>
    </ContextMenu>
    <RelationshipDialog v-if="dialog" v-bind="dialog" :workspace="workspace" :initial="relationships"
      @changed="changed" @close="dialog = undefined" @open="openLinked" />
    <ThoughtDetails v-if="editing" :deleting="deleting" :item="editing" :options="results.flags" :error="failure" :busy="saving"
      @cancel="editing = undefined; failure = ''" @save="save" @remove="item => save(item, true)" />
  </div>
</template>

<style scoped>
.library {
  display: grid;
  position: absolute;
  inset: 0;
  grid-template-columns: clamp(292px, 36%, 475px) minmax(0, 1fr);
  border-bottom: 1px solid #ffffff0e;
}
aside {
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 26px 20px 0;
  background: #0d101a;
  border-right: 1px solid #ffffff10;
}
header, .filters, .caption, .row, .meta, .subtitle, .commands, .document, .assigned, .flags {
  display: flex;
  align-items: center;
}
header, .filters { justify-content: space-between; }
h1 { margin: 0; font-size: 24px; padding: 0; font-weight: 570; }
header button { height: 34px; font-size: 13px; padding: 0 12px; gap: 5px; border-radius: 8px; }
.search { position: relative; margin: 21px 0 12px; }
.search > svg, .search button { position: absolute; top: 50%; transform: translateY(-50%); }
.search > svg { left: 12px; color: #969eb5; }
.search input { padding: 10px 30px 10px 36px; font-size: 13px; background: #ffffff04; border-color: #ffffff18; }
.search button { right: 2px; }
.filters { gap: 10px; }
.flags { position: relative; min-width: 0; flex: 1; border: 1px solid #ffffff16; background: #ffffff04; border-radius: 8px; padding: 4px 7px; color: #bac1d5; }
.flags:focus-within { border-color: var(--accent); }
.flags svg { pointer-events:none; position: absolute; left: 10px; pointer-events: none; }
select { padding: 4px 0 4px 20px; width: 100%; color: inherit; background: transparent; font: inherit; font-size: 12px; border: none; cursor: pointer; }
option { background: #151927; }
.caption { text-transform: uppercase; color: #939db6; letter-spacing: .13em; font-size: 10px; font-weight: 620; gap: 9px; padding: 26px 0 11px; }
.caption span { color: var(--accent); font-variant-numeric: tabular-nums; }
.rows { min-height: 0; overflow: auto; padding: 0 9px 12px; margin: 0 -10px; scrollbar-width: thin; scrollbar-color: #34394a transparent; }
.rows:focus-visible { outline: 1px solid #ffffff26; border-radius: 10px; }
.row { padding: 12px; gap: 11px; cursor: pointer; border-radius: 10px; margin-bottom: 3px; border: 1px solid transparent; }
.row:hover { background: #ffffff05; }
.caption.recent { padding: 14px 9px 10px; }
.row.pinned { cursor: grab; }
.row.drop-before { border-top: 2px solid var(--accent); }
.row.drop-after { border-bottom: 2px solid var(--accent); }
.grip { transform: rotate(24deg); }
.heading { display:flex; align-items:center; gap:5px; }
.heading h2 { flex:1; min-width:0; }
.heading .icon-button { flex:none; }
.trash:hover { color:#ff989f; }
.excerpt :deep(:is(h1,h2,h3,h4,h5,h6,p,ul,ol,pre,blockquote)) { font-size: inherit; margin: 0; line-height: inherit; letter-spacing: normal; max-width: none; white-space: normal; }
.excerpt :deep(:is(h1,h2,h3,h4,h5,h6,strong)) { color: #eff1ff; font-weight: 620; }
.excerpt :deep(a),.excerpt :deep(code) { color: var(--accent); }
.excerpt :deep(blockquote) { border-left: 2px solid var(--accent); padding-left: 10px; }
.row[aria-selected=true] { background: color-mix(in srgb, var(--accent) 10%, transparent); border-color: color-mix(in srgb, var(--accent) 21%, transparent); }
.indicator { display: flex; color: var(--accent); align-self: flex-start; margin-top: 2px; }
.row > div { min-width: 0; flex: 1; container-type: inline-size; }
.name, .match, .meta .tag { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.name { font-size: 14px; font-weight: 530; letter-spacing: -.01em; color: #e6e9f5; }
.meta, .match { color: #9ba5bc; font-size: 12px; margin-top: 6px; }
.status-chip { position:relative; display:inline-flex; align-items:center; gap:3px; flex:none; border-radius:4px; padding:2px 1px; }
.status-chip:hover, .status-chip:focus-within { background:#ffffff12; }
.status-chip:focus-within { outline:1px solid currentColor; outline-offset:-1px; }
.status-chip select { position:absolute; inset:0; opacity:0; padding:0; height:100%; }
.time { margin-top:4px; font-size:11.5px; color: var(--accent); font-variant-numeric: tabular-nums; }
.time.now { color: #ffbe76; }
.meta { overflow: hidden; gap: 7px; min-height: 19px; white-space: nowrap; }
.flag-count { display: none; }
@container (max-width: 220px) {
  .meta .tag, .more-flags { display: none; }
  .flag-count { display: inline-flex; gap: 3px; align-items: center; }
}
.meta .tag { padding: 1px 6px; font-size: 10.5px; }
.empty { color: #999fb2; }
.workspace-pane { min-height: 0; display: flex; flex-direction: column; position: relative; isolation: isolate; }
.switcher { position: relative; display: flex; justify-content: space-between; align-items: center; padding: 17px 20px 10px; gap: 8px; }
.tabs { display: flex; gap: 3px; border-radius: 11px; padding: 3px; background: #090c15aa; border: 1px solid #ffffff14; }
.tabs button, .link-button, .relevants { font-size: 13px; padding: 8px 11px; color: #abb6cf; gap: 7px; }
.tabs button[aria-pressed=true] { background: #a2aff51c; color: #edf0ff; box-shadow: inset 0 1px #ffffff0a; }
.tabs button:hover, .link-button:hover, .relevants:hover { color: white; background: #ffffff0a; }
.link-button, .relevants { color: var(--accent); }
.link-button { border: 1px solid #ffffff17; background: #ffffff04; }
.compact { display: none; }
.relevants { padding: 6px 7px; margin: 10px 0 0 -7px; }
.relevants.export { margin-left: 6px; }
.relevants span { font-size: 11px; border-radius: 5px; padding: 1px 5px; background: #ffffff10; }
.detail { position: relative; min-height: 0; overflow: auto; display: flex; flex: 1; scrollbar-width: thin; }
.workspace-pane > .problem { position: relative; padding: 0 20px; }
article { position: relative; margin: auto; padding: 0 0 5vh; width: min(78%, 660px); overflow-wrap: anywhere; }
.art {
  display: block;
  width: min(100%, 42vh);
  margin: 0 auto 1vh;
  mix-blend-mode: screen;
  filter: hue-rotate(var(--shift));
  mask-image: radial-gradient(ellipse 50% 49%, black 70%, transparent);
}
.subtitle { color: #9ea8c1; font-size: 12px; gap: 12px; flex-wrap: wrap; }
.subtitle span { color: var(--accent); font-weight: 530; }
.subtitle time { border-left: 1px solid #ffffff25; padding-left: 12px; }

h2 { margin: 9px 0 16px; font-size: clamp(26px, 3vw, 40px); line-height: 1.16; font-weight: 540; letter-spacing: -.044em; }
.assigned { gap: 6px; flex-wrap: wrap; margin-bottom: 14px; }
.summary { font-size: 15px; color: #c0cbe5; line-height: 1.55; white-space: pre-wrap; user-select: text; }
.document { gap: 7px; color: #b7c0d9; font-size: 13px; padding-top: 20px; margin-top: 22px; border-top: 1px solid #ffffff17; }
.excerpt { margin-top: 10px; font-size: 15px; line-height: 1.65; color: #a5afc8; display: -webkit-box; -webkit-line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; user-select: text; }
.commands { flex-wrap: wrap; margin-top: 28px; gap: 10px; }
.commands button { height: 39px; padding: 0 15px; font-size: 13px; }
.toggle { color: #bfcae0; }
.toggle:hover { background: #ffffff0c; color: white; }
@media (max-width: 850px) {
  .switcher { padding: 10px 12px 5px; }
  .link-button span { display: none; }
  .compact { display: block; }
  .tabs button { font-size: 12px; padding: 7px 9px; }
  aside { padding: 18px 14px 0; }
  article { width: 88%; }
  .commands { gap: 6px; }
  .commands button { padding: 0 9px; gap: 5px; }
}
@media (max-height: 620px) {
  article { padding: 13px 0; }
  .commands { margin-top: 14px; }
  .document { padding-top: 10px; margin-top: 9px; }
  .excerpt { -webkit-line-clamp: 2; }
  .art { display: none; }
  .caption { padding-top: 14px; }
}
</style>
