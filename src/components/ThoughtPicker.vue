<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { Check, Lightbulb, Plus, Search } from '@lucide/vue'
import { statuses } from '../status'
import { useRows, useThoughts } from '../thoughts'

const props = defineProps<{
  workspace: string
  showCompleted: boolean
  current?: string
  busy: boolean
  exclude?: string
  allowCreate?: boolean
}>()
const emit = defineEmits<{ open: [id: string]; create: [title: string] }>()
const { results, query, loading, completed, duplicates, problem, reload } = useThoughts(props.workspace, props.showCompleted)
const visible = computed(() => results.value.items.filter(item=>item.id!==props.exclude))
const field=ref<HTMLInputElement>()
onMounted(()=>field.value?.focus())
const { rows, more, reveal, reset } = useRows(visible)
const selected = ref(0)
let enterPending = false
watch(query, () => { enterPending = false })
watch(results, () => {
  const items=visible.value
  reset()
  selected.value = !query.value && items.length > 1 && items[0]?.id === props.current ? 1 : 0
  if (enterPending) {
    enterPending = false
    choose()
  }
})

async function step(n: number) {
  const count = visible.value.length
  if (!count) return
  selected.value = (selected.value + n + count) % count
  reveal(selected.value)
  await nextTick()
  document.getElementById('thought-' + selected.value)?.scrollIntoView({ block: 'nearest' })
}

function choose() {
  if (props.busy || problem.value) return
  if (loading.value) { enterPending = true; return }
  const thought = visible.value[selected.value]
  if (thought) emit('open', thought.id)
  else if(props.allowCreate!==false)emit('create', query.value.trim())
}
</script>

<template>
  <div class="filter">
    <Search :size="16" />
    <input ref="field" v-model="query" autofocus aria-label="Search thoughts and documents" placeholder="Find a thought or document…"
      autocomplete="off" @keydown.down.prevent="step(1)" @keydown.up.prevent="step(-1)"
      @keydown.enter.prevent="!$event.isComposing && choose()" />
  </div>
  <label class="show-done"><input type="checkbox" v-model="completed" /> Show completed</label>
  <p v-if="problem" class="problem" role="alert">{{ problem }} <button @click="reload">Retry</button></p>
  <template v-else-if="!loading">
    <div v-if="visible.length" class="choices" @scroll="more">
      <button v-for="(item, i) in rows" :id="'thought-' + i" :key="item.id" class="choice"
        :disabled="busy" :class="{ selected: selected === i }" @click="emit('open', item.id)">
        <Lightbulb :size="17" /><span>{{ item.title }}<small :style="{color:statuses[item.status].colour}"> · {{ statuses[item.status].label }}</small>
          <small v-if="query && item.excerpt" class="excerpt">{{ item.excerpt }}</small>
        </span>
        <small v-if="duplicates.has(item.title)">{{ item.id.slice(0, 6) }}</small>
        <Check v-if="current === item.id" :size="15" />
      </button>
    </div>
    <p v-else>No matching thoughts.</p>
    <button v-if="allowCreate!==false" class="choice add" :disabled="busy" @click="emit('create', query.trim())"><Plus :size="17" />New thought</button>
  </template>
</template>

<style scoped>
.filter { position: relative; margin-bottom: 14px; }
.filter svg { position: absolute; top: 13px; left: 13px; color: #abb6d0; }
.filter input { padding-left: 38px; }
.choice span { min-width: 0; }
.excerpt { display: block; text-overflow: ellipsis; overflow: hidden; white-space: nowrap; }
.show-done { margin-bottom: 12px; }
.choices { max-height: min(42vh, 300px); }
.selected { background: #a7b2ff12; color: var(--accent); }
small, p:not(.problem) { color: #a6b1c9; }
</style>
