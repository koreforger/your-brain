<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import {
  VueFlow, BaseEdge, Background, Handle, Position, type VueFlowInstance,
  type EdgeMouseEvent,
} from '@xyflow/vue'
import '@xyflow/vue/base.css'
import { Download, ArrowDown, ArrowUpRight, CircleCheck, CircleDashed, Crosshair, Ellipsis, GitFork, Maximize, Minus, Plus } from '@lucide/vue'
import type { Link, Relationships } from '../relationships'
import { arrange, type DependencyEdge, type ThoughtNode } from '../graphLayout'
import ContextMenu from './ContextMenu.vue'
import { statuses } from '../status'
import { colours } from '../preferences'

const props = defineProps<{ data: Relationships; selected: string; completed: boolean }>()
const emit = defineEmits<{ export: [id: string]; manage: [id: string, unlink?: Link]; open: [id: string]; reveal: [] }>()
const focus = ref(props.selected)
const graph = computed(() => arrange(props.data, focus.value, props.completed))
const canvas = ref<HTMLElement>()
const instance = shallowRef<VueFlowInstance<ThoughtNode, DependencyEdge>>()
const zoom = ref(100)
const menu = ref<{ x: number; y: number; id: string }>()
const owner = computed(() => props.data.thoughts.find(t => t.id === focus.value))
const hiddenCompleted = computed(() => {
  if (props.completed) return false
  const visible = new Set(graph.value.nodes.map(n => n.id))
  const done = new Set(props.data.thoughts.filter(t => t.done).map(t => t.id))
  return props.data.dependencies.some(({ source, target }) => {
    const other = source === focus.value ? target : target === focus.value ? source : ''
    return done.has(other) && !visible.has(other)
  })
})
const menuItem = computed(() => props.data.thoughts.find(t => t.id === menu.value?.id))
const fitOptions = { padding: 16, maxZoom: 1.08 }
let observer: ResizeObserver
function fit() {
  instance.value?.fitView(fitOptions)
}
function center(zoom = 1) {
  const node = graph.value.nodes.find(n => n.id === focus.value)
  if (node) instance.value?.setCenter(node.position.x + node.width! / 2, node.position.y + node.height! / 2, { zoom })
}
function frame() {
  if (!canvas.value || !instance.value) return
  const { clientHeight, clientWidth } = canvas.value
  const crowded = graph.value.nodes.some(n =>
    (n.position.x + n.width!) * .72 > clientWidth - 32 ||
    (n.position.y + n.height!) * .72 > clientHeight - 32)
  if (crowded) center(Math.min(.9, Math.max(.65, (clientHeight - 10) / 402)))
  else fit()
}
defineExpose({ manageFocus: () => emit('manage', focus.value) })
function context(event: MouseEvent, id: string) {
  event.preventDefault()
  menu.value = { x: event.clientX, y: event.clientY, id }
}
function edgeMenu({ event, edge }: EdgeMouseEvent) {
  event.preventDefault()
  emit('manage', edge.source, { source: edge.source, target: edge.target })
}
watch(() => props.selected, id => { focus.value = id })
watch(() => props.data, data => {
  if (!data.thoughts.some(t => t.id === focus.value)) focus.value = props.selected
})
watch(graph, async () => {
  await nextTick()
  frame()
})
onMounted(() => {
  observer = new ResizeObserver(frame)
  observer.observe(canvas.value!)
})
onBeforeUnmount(() => observer.disconnect())
</script>

<template>
  <div class="map">
    <div ref="canvas" class="canvas" aria-label="Dependency diagram">
      <VueFlow :nodes="graph.nodes" :edges="graph.edges" :nodes-draggable="false"
        :nodes-connectable="false" :elements-selectable="false" :delete-key-code="null"
        :nodes-focusable="false" :edges-focusable="false" :min-zoom=".08" :max-zoom="2"
        :pan-activation-key-code="null" :selection-key-code="null" :zoom-on-double-click="false"
        @init="instance = $event; frame()" @viewport-change="zoom = Math.round($event.zoom * 100)"
        @edge-context-menu="edgeMenu" @pane-context-menu="context($event, focus)">
        <Background :gap="24" :size="1" color="#8998dc31" />
        <template #node-thought="{ data: card, id }">
          <div class="card" :style="colours(id)" :class="{ focused: card.focus, finished: card.item.done }"
            @contextmenu.stop.prevent="context($event, id)">
            <Handle type="target" :position="Position.Top" />
            <button class="open" :aria-label="'Open ' + card.item.title" :title="card.item.title" @click.stop="emit('open', id)">
              <span class="state" :style="{color:statuses[card.item.status].colour}">
                <CircleCheck v-if="card.item.done" :size="14" />
                <CircleDashed v-else :size="14" />
                {{ statuses[card.item.status].label }}
                <small v-if="card.duplicate">{{ id.slice(0, 6) }}</small>
              </span>
              <span class="title">{{ card.item.title }}</span>
            </button>
            <button class="more" :aria-label="'Menu for ' + card.item.title" title="Thought menu"
              @click.stop="context($event, id)"><Ellipsis :size="16" /></button>
            <Handle type="source" :position="Position.Bottom" />
          </div>
        </template>
        <template #edge-requires="edge">
          <BaseEdge :id="edge.id" :path="edge.data!.path" :style="edge.style" :marker-end="edge.markerEnd" :interaction-width="20" />
        </template>
      </VueFlow>
    </div>
    <div class="legend">
      <button v-if="focus !== selected" class="return" @click="focus = selected">Back to selection</button>
      <button v-else-if="hiddenCompleted" class="return" @click="emit('reveal')">Show completed</button>
      <span v-else-if="!graph.edges.length">{{ completed ? 'No dependencies here' : 'No visible dependencies' }}</span>
      <span v-else title="Arrows point to prerequisites. Right-click a node to focus the graph on it."><ArrowDown :size="14" />{{ graph.more ? 'Focused view' : 'Points to prerequisite' }}</span>
      <div class="tools">
        <button class="icon-button" title="Zoom out" aria-label="Zoom out" @click="instance?.zoomOut()"><Minus :size="15" /></button>
        <button class="zoom" title="Center at 100%" @click="center()">{{ zoom }}%</button>
        <button class="icon-button" title="Zoom in" aria-label="Zoom in" @click="instance?.zoomIn()"><Plus :size="15" /></button>
        <button class="icon-button" title="Fit graph" aria-label="Fit graph" @click="fit"><Maximize :size="15" /></button>
      </div>
    </div>
    <ContextMenu v-if="menu && menuItem" :x="menu.x" :y="menu.y" :label="menuItem.title" @dismiss="menu = undefined">
      <button role="menuitem" @click="emit('open', menu.id)"><ArrowUpRight /> Open thought</button>
      <button role="menuitem" @click="emit('manage', menu.id)"><GitFork /> Manage dependencies</button>
      <button v-if="menu.id !== owner?.id" role="menuitem" @click="focus = menu.id"><Crosshair /> Focus graph here</button>
      <button v-else role="menuitem" @click="fit"><Maximize /> Fit graph</button>
      <hr />
      <button role="menuitem" @click="emit('export',menu.id)"><Download /> Export thought…</button>
    </ContextMenu>
  </div>
</template>

<style scoped>
.map { min-height: 0; flex: 1; display: flex; flex-direction: column; isolation: isolate; }
.canvas { flex: 1; position: relative; min-height: 0; }
.canvas :deep(.vue-flow) { position: absolute; inset: 0; }
.canvas :deep(.vue-flow__attribution) { background: #131728; color: #a7b0ce; border-radius: 5px; margin: 4px 9px; }
.canvas :deep(.vue-flow__attribution a) { color: inherit; }
.canvas :deep(.vue-flow__edge-interaction) { pointer-events: stroke; cursor: context-menu; }
.canvas :deep(.vue-flow__edge:hover .vue-flow__edge-path) { filter: drop-shadow(0 0 4px var(--accent)); }
.card {
  pointer-events: auto;
  height: 100%; width: 100%; border-radius: 14px; position: relative;
  background: linear-gradient(135deg, #21283c, #111523 85%);
  border: 1px solid #434c69; box-shadow: 0 8px 28px #01040e66, inset 0 1px #ffffff09;
}
.card.focused {
  border-color: var(--accent);
  background: linear-gradient(120deg, color-mix(in srgb, var(--accent) 22%, #15182a), #171b30);
  box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 9%, transparent), 0 0 42px color-mix(in srgb, var(--accent) 16%, transparent);
}
.card:hover, .card:focus-within { border-color: var(--accent); filter: brightness(1.15); }
.card :deep(.vue-flow__handle) { opacity: 0; pointer-events: none; }
.open { width: 100%; height: 100%; flex-direction: column; align-items: start; justify-content: start; padding: 12px 14px; gap: 7px; }
.state { display: flex; align-items: center; gap: 6px; color: var(--accent); font-size: 11px; font-weight: 520; }
.state small { color: #bbc1d4; font-size: 10px; }
.title { font-size: 15px; line-height: 19px; font-weight: 550; text-align: left; letter-spacing: -.015em; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: anywhere; overflow: hidden; }
.finished .state { color: #73dfbb; }
.finished:not(.focused) { background: linear-gradient(120deg,#173037,#101c29); border-color: #377167; }
.more { position: absolute; right: 7px; top: 6px; width: 26px; height: 26px; color: #bac4e3; }
.more:hover, .zoom:hover { background: #ffffff10; color: white; }
.return { background: #222943; padding: 8px 12px; font-size: 12px; color: var(--accent); }
.legend, .legend span, .tools { display: flex; align-items: center; }
.legend { padding: 8px 19px 15px; justify-content: space-between; font-size: 12px; color: #adb5ce; gap: 6px; }
.legend span { gap: 5px; }
.tools { border: 1px solid #ffffff16; background: #111522; border-radius: 10px; box-shadow: 0 5px 16px #0003; }
.zoom { font-variant-numeric: tabular-nums; width: 47px; height: 32px; font-size: 12px; }
@media(max-width: 840px) { .legend { padding: 8px 10px; font-size: 11px; } }
</style>
