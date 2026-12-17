<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef, watch } from 'vue'
import { ArrowLeft, ArrowUpRight, Link2Off, Pencil, Plus, Search } from '@lucide/vue'
import { cycleTargets, duplicateTitles } from '../dependencies'
import { changeRelationship, loadRelationships, type Change, type Link, type Relationships, type Topic } from '../relationships'
import { message, useRows } from '../thoughts'
import Modal from './Modal.vue'

const props = defineProps<{
  kind: 'dependencies' | 'relevants'
  workspace: string
  owner: string
  initial?: Relationships
  unlink?: Link
}>()
const emit = defineEmits<{ close: []; changed: [data: Relationships]; open: [id: string] }>()
const relevant = props.kind === 'relevants'
const data = shallowRef(props.initial)
const busy = ref(false)
const error = ref('')
const query = ref('')
const search = ref<HTMLInputElement>()
const note = ref<HTMLTextAreaElement>()
const reason = ref('')
const target = ref<Topic>()
const removing = ref(props.unlink)
const topics = computed(() => new Map(data.value?.thoughts.map(t => [t.id, t])))
const owner = computed(() => topics.value.get(props.owner))
const repeated = computed(() => duplicateTitles(data.value?.thoughts ?? []))
const links = computed(() => data.value?.[props.kind] ?? [])
const outgoing = computed(() => links.value.filter(l => l.source === props.owner))
const incoming = computed(() => relevant ? [] : links.value.filter(l => l.target === props.owner))
const attached = computed(() => new Set(outgoing.value.map(l => l.target)))
const blocked = computed(() => relevant ? new Set<string>() : cycleTargets(data.value?.dependencies ?? [], props.owner))
const choices = computed(() => {
  const term = query.value.toLocaleLowerCase().trim()
  return data.value?.thoughts.filter(t => t.id !== props.owner && !attached.value.has(t.id)
    && (t.title.toLocaleLowerCase().includes(term) || t.id.startsWith(term))) ?? []
})
const { rows, more, reset } = useRows(choices)
watch(query, reset)
const title = computed(() => {
  if (removing.value) return relevant ? 'Remove background link?' : 'Remove dependency?'
  if (target.value) return attached.value.has(target.value.id) ? 'Edit reason' : 'Add relevant thought'
  return relevant ? 'Relevant thoughts' : 'Dependencies'
})

function label(id: string) {
  const topic = topics.value.get(id)
  if (!topic) return ''
  return topic.title + (repeated.value.has(topic.title) ? ' · ' + id.slice(0, 6) : '')
}
function getReason(id: string) {
  return data.value?.relevants.find(l => l.source === props.owner && l.target === id)?.reason ?? ''
}

async function load() {
  error.value = ''
  try {
    data.value = await loadRelationships(props.workspace)
    await nextTick()
    search.value?.focus()
  }
  catch (e) { error.value = message(e) }
}
onMounted(() => { if (!data.value) load() })

async function apply(link: Link, change: Change) {
  if (busy.value) return
  error.value = ''
  busy.value = true
  try {
    const updated = await changeRelationship(props.workspace, link, change)
    emit('changed', updated)
    emit('close')
  } catch (e) {
    error.value = message(e)
  } finally {
    busy.value = false
  }
}

async function choose(item: Topic) {
  if (!relevant) {
    await apply({ source: props.owner, target: item.id }, { action: 'addDependency' })
    return
  }
  target.value = item
  reason.value = getReason(item.id)
  await nextTick()
  note.value?.focus()
}

async function back() {
  if (props.unlink) return emit('close')
  target.value = undefined
  removing.value = undefined
  error.value = ''
  await nextTick()
  search.value?.focus()
}
</script>

<template>
  <Modal :title="title" :busy="busy" @dismiss="emit('close')">
    <template v-if="!data">
      <button v-if="error" class="secondary" @click="load">Retry</button>
      <p v-else>Loading thoughts…</p>
    </template>
    <template v-else-if="removing">
      <p><strong>{{ label(removing.source) }}</strong> will no longer {{ relevant ? 'reference' : 'depend on' }}
        <strong>{{ label(removing.target) }}</strong>. Both thoughts and their documents will stay intact.</p>
      <div class="form-buttons">
        <button class="secondary" :disabled="busy" @click="back">Cancel</button>
        <button class="primary" :disabled="busy" @click="apply(removing, { action: relevant ? 'removeRelevant' : 'removeDependency' })">Remove link</button>
      </div>
    </template>
    <template v-else-if="target">
      <p><strong>{{ label(target.id) }}</strong> provides background for <strong>{{ label(props.owner) }}</strong>.</p>
      <label for="link-reason">Reason (optional)</label>
      <textarea id="link-reason" ref="note" v-model="reason" rows="4" placeholder="Why is this thought relevant?" :readonly="busy" />
      <div class="form-buttons">
        <button class="secondary" :disabled="busy" @click="back"><ArrowLeft :size="14" />Back</button>
        <button class="primary" :disabled="busy" @click="apply({ source: props.owner, target: target.id }, { action: 'setRelevant', reason })">
          {{ attached.has(target.id) ? 'Save reason' : 'Add relevant thought' }}
        </button>
      </div>
    </template>
    <template v-else-if="owner">
      <p v-if="relevant">Background for <strong>{{ label(owner.id) }}</strong>. These links don’t affect implementation order.</p>
      <p v-else>Choose what <strong>{{ label(owner.id) }}</strong> needs before it can be implemented.</p>
      <div v-if="outgoing.length || incoming.length" class="linked">
        <template v-for="group in [outgoing, incoming]" :key="group === outgoing ? 'out' : 'in'">
          <h3 v-if="group.length">{{ relevant ? 'Background' : group === outgoing ? 'Depends on' : 'Required by' }}</h3>
          <div v-for="link in group" :key="link.source + link.target" class="entry">
            <button class="label" :disabled="busy" title="Open thought" @click="emit('open', group === outgoing ? link.target : link.source)">
              <span>
                {{ label(group === outgoing ? link.target : link.source) }}
                <small v-if="topics.get(group === outgoing ? link.target : link.source)?.done"> · Done</small>
                <small v-if="relevant && getReason(link.target)" class="reason">{{ getReason(link.target) }}</small>
              </span>
              <ArrowUpRight :size="13" />
            </button>
            <button v-if="relevant" class="icon-button" :disabled="busy" title="Edit reason" aria-label="Edit reason" @click="choose(topics.get(link.target)!)"><Pencil :size="15" /></button>
            <button class="icon-button" :disabled="busy" title="Remove link" aria-label="Remove link" @click="removing = link"><Link2Off :size="15" /></button>
          </div>
        </template>
      </div>
      <h3>{{ relevant ? 'Add relevant thought' : 'Add dependency' }}</h3>
      <div class="filter">
        <Search :size="15" />
        <input ref="search" v-model="query" type="search" autofocus autocomplete="off" aria-label="Find a thought to link" placeholder="Find a thought…" :disabled="busy" />
      </div>
      <div :key="query" class="candidates" @scroll="more">
        <button v-for="item in rows" :key="item.id" class="choice" :disabled="busy || blocked.has(item.id)"
          :title="blocked.has(item.id) ? 'Already depends on this thought, directly or indirectly' : label(item.id)"
          @click="choose(item)">
          <span>{{ label(item.id) }}<small v-if="item.done"> · Done</small></span>
          <small v-if="blocked.has(item.id)">Would create a cycle</small>
          <Plus v-else :size="16" />
        </button>
        <p v-if="!rows.length">{{ query ? 'No matching thoughts.' : data.thoughts.length < 2 ? 'Create another thought in this workspace to link it.' : 'All other thoughts are linked.' }}</p>
      </div>
    </template>
    <p v-else>This thought is no longer available.</p>
    <p v-if="error" role="alert" class="problem">{{ error }}</p>
  </Modal>
</template>

<style scoped>
p { color: #b6bfd6; line-height: 1.55; overflow-wrap: anywhere; margin: 0 0 15px; }
strong { font-weight: 550; color: #ecf0ff; }
h3 { color: var(--accent); font-size: 12px; margin: 6px 0 8px; font-weight: 550; }
.linked, .candidates { overflow: auto; scrollbar-width: thin; scrollbar-color: #424a62 transparent; }
.linked { max-height: 22vh; margin-bottom: 15px; border-bottom: 1px solid #ffffff12; padding-bottom: 9px; }
.entry { display: flex; align-items: center; padding: 2px; }
.entry:hover { background: #ffffff05; border-radius: 8px; }
.label { flex: 1; min-width: 0; text-align: left; overflow-wrap: anywhere; justify-content: start; padding: 7px 6px; }
.label:hover { color: var(--accent); }
small { font-size: 12px; color: #a8b2ce; }
.reason { display: block; margin-top: 4px; line-height: 1.5; white-space: pre-wrap; }
.filter { position: relative; margin-bottom: 8px; }
.filter svg { position: absolute; left: 12px; top: 13px; color: #9ca8bc; }
input { padding-left: 36px; }
.candidates { max-height: min(29vh, 240px); min-height: 68px; padding: 3px; }
.choice { padding: 9px; }
.choice small { flex-shrink: 0; }
.choice svg { color: var(--accent); }
textarea { width: 100%; resize: vertical; border-radius: 9px; background: #0b0e18; border: 1px solid #ffffff24; padding: 12px; color: inherit; font: inherit; outline-color: var(--accent); }
p.problem { color: #ffb3b7; margin-top: 10px; }
</style>
