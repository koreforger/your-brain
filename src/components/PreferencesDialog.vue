<script setup lang="ts">
import { ref, computed, nextTick, onMounted } from 'vue'
import { Check, Palette, RotateCcw } from '@lucide/vue'
import { base, palettes, settings, setPreference, type Edit, type Target } from '../preferences'
import { message } from '../thoughts'
import Modal from './Modal.vue'

const props = defineProps<{ target?: Target; workspace: string }>()
const emit = defineEmits<{ close: [] }>()
const custom = ref(!!props.target)
const original = computed(() => props.target ? settings.value[props.target.id] : undefined)
const selected = computed(() => custom.value ? original.value?.colour ?? '' : base.value)
const paletteGrid = ref<HTMLElement>()
const busy = ref(false)
const failure = ref('')
async function save(edit: Edit) {
  if (busy.value || !props.target) return
  busy.value = true
  failure.value = ''
  try { await setPreference(props.workspace, props.target.id, edit); emit('close') }
  catch (e) { failure.value = message(e) }
  finally { busy.value = false }
}
function choose(colour: string | null) {
  if (!custom.value && colour) {
    base.value = colour
    localStorage.setItem('palette', colour)
    emit('close')
  } else void save({ kind: 'colour', colour })
}
function focusColour() {
  paletteGrid.value?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')?.focus()
}
function move(event: KeyboardEvent) {
  if (!paletteGrid.value) return
  const options = Array.from(paletteGrid.value.querySelectorAll('button'))
  const step: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -3, ArrowDown: 3 }
  const n = options.indexOf(document.activeElement as HTMLButtonElement)
  if (event.key in step) options[(n + step[event.key]! + options.length) % options.length]?.focus()
  else if (event.key === 'Home') options[0]?.focus()
  else if (event.key === 'End') options.at(-1)?.focus()
  else return
  event.preventDefault()
}
onMounted(async () => { await nextTick(); focusColour() })
</script>
<template>
  <Modal title="Appearance" :busy="busy" @dismiss="emit('close')">
    <div v-if="target" class="scopes">
      <button :aria-pressed="custom" @click="custom = true">This thought</button>
      <button :aria-pressed="!custom" @click="custom = false">App default</button>
    </div>
    <p v-if="custom && target" class="subject"><Palette :size="15" />{{ target.title }}</p>
    <div ref="paletteGrid" class="options" @keydown="move">
      <button v-for="p in palettes" :key="p.label" :style="{ '--colour': p.accent }" :aria-pressed="selected === p.label"
        :disabled="busy" @click="choose(p.label)">
        <span><Check v-if="selected === p.label" :size="17" /></span>{{ p.label }}
      </button>
      <button v-if="custom" class="inherit" :aria-pressed="!selected" :disabled="busy" @click="choose(null)">
        <RotateCcw :size="14" /> Use app default · {{ base }}
      </button>
    </div>
    <p>Use the arrow keys to move, Enter to apply and Esc to cancel.</p>
    <p v-if="failure" class="problem" role="alert">{{ failure }}</p>
  </Modal>
</template>
<style scoped>
.scopes,.subject { display: flex; gap: 7px; align-items: center; }
.scopes { background: #090e19; padding: 4px; border-radius: 11px; margin-bottom: 14px; }
.scopes button { flex: 1; height: 32px; color: #afbbd2; font-size: 13px; }
.scopes button[aria-pressed=true] { background: #ffffff11; color: white; }
.options { display: grid; grid-template-columns: repeat(3,1fr); gap: 9px; }
.options button { background: #ffffff05; border: 1px solid #ffffff12; padding: 12px 5px; flex-direction: column; font-size: 13px; }
.options button[aria-pressed=true] { border-color: var(--colour,var(--accent)); }
.options button:hover,.options button:focus-visible { background: #ffffff10; }
.options span { display: grid; place-items: center; background: linear-gradient(135deg,#ffffff70,transparent 65%),var(--colour); color:#101520; width: 33px; height: 33px; border-radius: 50%; box-shadow: 0 4px 18px color-mix(in srgb,var(--colour) 24%,transparent); }
.options .inherit { grid-column: 1/-1; flex-direction: row; }
p { color: #a5afc5; line-height: 1.55; font-size: 12px; margin-bottom: 0; }
.subject { color: var(--accent); font-size: 14px; margin: 0 0 15px; overflow-wrap: anywhere; }
@media(max-height:540px) { .options button { padding: 7px; } .form-buttons { margin-top: 12px; } }
</style>
