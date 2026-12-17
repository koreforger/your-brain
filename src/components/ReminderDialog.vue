<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { Bell, CalendarClock, Trash2 } from '@lucide/vue'
import { clock, settings, setPreference, type Target } from '../preferences'
import { fullTime, localFields, parseLocal, presetTime, shortcuts, type Preset } from '../reminders'
import { message } from '../thoughts'
import Modal from './Modal.vue'

const props = defineProps<{ target: Target & { workspace: string } }>()
const emit = defineEmits<{ close: [] }>()
const original = settings.value[props.target.id]
const previous = original?.remindAt ?? null
const note = ref(original?.reminder ?? '')
const editing = previous !== null && previous > Date.now()
const preset = ref<Preset | undefined>(editing ? undefined : previous ? 'soon' : 'hour')
const instant = ref(preset.value ? presetTime(preset.value, Date.now()) : previous!)
const fields = ref(localFields(instant.value))
const dateInput = ref<HTMLInputElement>()
const timeInput = ref<HTMLInputElement>()
const busy = ref(false)
const failure = ref('')
const today = computed(() => localFields(clock.value).date)
// Preserve seconds for relative shortcuts and existing alarms until manually edited.
const at = computed(() => {
  const saved = localFields(instant.value)
  return fields.value.date === saved.date && fields.value.time === saved.time
    ? instant.value : parseLocal(fields.value.date, fields.value.time)
})
const valid = computed(() => Number.isFinite(at.value) && at.value > clock.value)
function choose(id: Preset) {
  preset.value = id
  instant.value = presetTime(id, Date.now())
  fields.value = localFields(instant.value)
  failure.value = ''
}
function manual() {
  preset.value = undefined
  failure.value = ''
}
async function save(remove = false) {
  if (busy.value) return
  if (!remove && (!Number.isFinite(at.value) || at.value <= Date.now())) {
    clock.value = Date.now()
    failure.value = ''
    const field = fields.value.date === today.value ? timeInput : dateInput
    field.value?.focus()
    return
  }
  busy.value = true
  failure.value = ''
  try {
    await setPreference(props.target.workspace, props.target.id, {
      kind: 'reminder', at: remove ? null : at.value, note: remove ? '' : note.value.trim(),
      expectedAt: previous, expectedNote: original?.reminder ?? '',
    })
    emit('close')
  } catch (error) { failure.value = message(error) }
  finally { busy.value = false }
}
onMounted(async () => { await nextTick(); dateInput.value?.focus() })
</script>

<template>
  <Modal :title="previous ? 'Edit reminder' : 'Set reminder'" :busy="busy" @dismiss="emit('close')">
    <form @submit.prevent="save()" novalidate>
      <div class="subject"><Bell :size="16" /><strong>{{ target.title }}</strong></div>
      <div class="fields">
        <div>
          <label for="reminder-date">Date</label>
          <input id="reminder-date" type="date" ref="dateInput" v-model="fields.date"
            :min="today" max="9999-12-31" @input="manual" required />
        </div>
        <div>
          <label for="reminder-time">Time</label>
          <input id="reminder-time" type="time" ref="timeInput" v-model="fields.time" @input="manual" required />
        </div>
      </div>
      <div class="presets">
        <button v-for="option in shortcuts" :key="option.id" type="button" :aria-pressed="preset === option.id"
          :title="fullTime(presetTime(option.id,clock))" @click="choose(option.id)">{{ option.label }}</button>
      </div>
      <label for="reminder-note">Message <span>· Optional</span></label>
      <input id="reminder-note" type="text" v-model="note" placeholder="What should I remember?" maxlength="500" />
      <div class="summary" :class="{ invalid: !valid }" aria-live="polite">
        <CalendarClock :size="17" />
        {{ valid ? fullTime(at) + ' local time' : 'Choose a future date and time.' }}
      </div>
      <p>When the app is closed, reminders appear the next time you open it.</p>
      <p v-if="failure" class="problem" role="alert">{{ failure }}</p>
      <div class="form-buttons">
        <button type="button" v-if="previous" class="remove" :disabled="busy" @click="save(true)"><Trash2 :size="14" />Remove</button>
        <button type="button" class="secondary" :disabled="busy" @click="emit('close')">Cancel</button>
        <button class="primary" :disabled="busy">Save reminder</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.subject, .fields, .presets, .summary { display: flex; align-items: center; gap: 9px; }
.subject { margin: -6px 0 22px; color: var(--accent); }
strong { font-weight: 510; overflow-wrap: anywhere; max-height: 10vh; overflow: auto; }
input { color-scheme: dark; min-width: 0; }
.fields > div { flex: 1; min-width: 0; }
.fields > div:first-child { flex: 1.35; }
.fields input { padding-inline: 10px; font-variant-numeric: tabular-nums; }
.presets { gap: 6px; margin: 11px 0 22px; }
.presets button { font-size: 12px; color: #c6cde1; background: #ffffff08; border: 1px solid #ffffff10; border-radius: 8px; padding: 7px 0; flex: 1; white-space: nowrap; }
.presets button:hover { background: #ffffff12; }
.presets button[aria-pressed=true] { color: var(--accent); border-color: color-mix(in srgb,var(--accent) 32%,transparent); background: color-mix(in srgb,var(--accent) 10%,transparent); }
label span, p { font-size: 12px; color: #9ba6c0; }
.summary { margin-top: 18px; color: var(--accent); font-size: 13px; }
.summary.invalid, .problem { color: #ffacb3; }
p { line-height: 1.5; margin: 7px 0 0; }
.form-buttons .remove { color: #ffabb5; margin-right: auto; padding: 0; gap: 5px; font-size: 13px; }
.remove:hover { color: #ffd1d6; }
@media(max-height:570px) {
  .form-buttons, .summary { margin-top: 12px; }
  .subject, .presets { margin-bottom: 12px; }
  .fields input, #reminder-note { padding-block: 8px; }
}
</style>
