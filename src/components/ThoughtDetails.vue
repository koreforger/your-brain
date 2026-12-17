<script setup lang="ts">
import { ref, computed } from 'vue'
import { Check, Plus, Trash2, X } from '@lucide/vue'
import { statuses } from '../status'
import { flagHue, type Thought } from '../thoughts'
import Modal from './Modal.vue'

const props = defineProps<{ item: Thought; options: string[]; busy: boolean; error: string; deleting: boolean }>()
const emit = defineEmits<{ cancel: []; save: [thought: Thought]; remove: [thought: Thought] }>()
const confirming = ref(props.deleting)
const title = ref(props.item.title)
const description = ref(props.item.description ?? '')
const status = ref(props.item.status)
const flags = ref([...props.item.flags])
const draft = ref('')
const suggestions = computed(() => props.options.filter(name => !flags.value.includes(name) &&
  name.toLowerCase().includes(draft.value.trim().toLowerCase())))

function add(value: string) {
  const name = value.trim()
  if (!name) return
  const same = (other: string) => name.toLowerCase() === other.toLowerCase()
  if (!flags.value.some(same)) flags.value.push(props.options.find(same) ?? name)
  draft.value = ''
}

function save() {
  if (props.busy || !title.value.trim()) return
  add(draft.value)
  emit('save', { ...props.item, title: title.value.trim(), description: description.value.trim(), status: status.value, flags: flags.value })
}
</script>

<template>
  <Modal :title="confirming ? 'Delete thought?' : 'Edit thought'" :busy="busy" @dismiss="emit('cancel')">
    <div v-if="confirming" class="confirmation">
      <p><strong>{{ item.title }}</strong> · {{ item.id.slice(0, 6) }}</p>
      <p>This permanently deletes the thought, its own documents and links. Dependencies and relevant thoughts keep all their documents. This can’t be undone.</p>
      <p v-if="error" class="problem" role="alert">{{ error }}</p>
      <div class="form-buttons">
        <button class="secondary" :disabled="busy" @click="deleting ? emit('cancel') : confirming = false">Cancel</button>
        <button class="danger" :disabled="busy" @click="emit('remove', item)">Delete permanently</button>
      </div>
    </div>
    <form v-else @submit.prevent="save">
      <label for="thought-title">Title</label>
      <input id="thought-title" v-model="title" autofocus autocomplete="off" />
      <label for="thought-description">Description <span>Optional</span></label>
      <textarea id="thought-description" v-model="description" rows="2" placeholder="What’s the idea?"></textarea>
      <div class="status" role="group" aria-label="Status">
        <button v-for="(value,key) in statuses" :key="key" type="button" :style="{ '--tint':value.colour }"
          :aria-pressed="status === key" @click="status = key">
          <Check v-if="status === key" :size="14" />{{ value.label }}
        </button>
      </div>
      <label for="new-flag">Flags</label>
      <div v-if="flags.length" class="tags">
        <button v-for="flag in flags" :key="flag" type="button" class="tag" :style="{ '--hue': flagHue(flag) }"
          :aria-label="'Remove ' + flag" @click="flags = flags.filter(f => f !== flag)">{{ flag }} <X :size="13" /></button>
      </div>
      <div class="add-flag">
        <input id="new-flag" v-model="draft" placeholder="Add a flag…" autocomplete="off"
          @keydown.enter.prevent="!$event.isComposing && add(draft)" />
        <button type="button" class="icon-button" aria-label="Add flag" :disabled="!draft.trim()" @click="add(draft)"><Plus :size="17" /></button>
      </div>
      <div v-if="suggestions.length" class="suggestions">
        <button v-for="flag in suggestions" :key="flag" type="button" @click="add(flag)"><Plus :size="12" />{{ flag }}</button>
      </div>
      <p v-if="error" class="problem" role="alert">{{ error }}</p>
      <div class="form-buttons">
        <button type="button" class="icon-button trash" :disabled="busy" aria-label="Delete thought" title="Delete thought" @click="confirming = true"><Trash2 :size="16" /></button>
        <button type="button" class="secondary" :disabled="busy" @click="emit('cancel')">Cancel</button>
        <button class="primary" :disabled="busy || !title.trim()">Save changes</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
label[for=thought-description] { margin-top: 14px; }
label span { color: #98a2bc; font-size: 12px; margin-left: 5px; }
textarea {
  display: block; width: 100%; min-height: 55px; max-height: 23vh; padding: 9px 12px;
  font: inherit; line-height: 1.45; color: inherit; resize: vertical; border-radius: 9px;
  background: #0c0f19; border: 1px solid #ffffff24; outline: none; scrollbar-width: thin;
}
textarea:focus { border-color: var(--accent); }
.status { display: grid; grid-template-columns: .8fr 1.35fr 1fr .8fr; background: #0c0f1a; padding: 4px; border-radius: 10px; margin: 18px 0; }
.status button { height: 33px; gap: 4px; font-size: 12px; white-space: nowrap; color: #afb7d0; }
.status button[aria-pressed=true] { background: color-mix(in srgb,var(--tint) 12%,transparent); color: var(--tint); }
.tags, .suggestions { display: flex; flex-wrap: wrap; gap: 6px; max-height: 108px; overflow: auto; }
.tags { margin-bottom: 10px; }
.add-flag { position: relative; }
.add-flag button { position: absolute; right: 5px; top: 5px; }
.add-flag input { padding-right: 40px; }
.suggestions { margin-top: 10px; }
.suggestions button { font-size: 12px; background: #ffffff09; gap: 5px; padding: 5px 9px; color: #c7cce0; overflow-wrap: anywhere; }
.suggestions button:hover { background: #ffffff17; }
.form-buttons .trash { color: #ffa4a8; margin-right: auto; padding: 0; }
.danger { background: #ffafb2; color: #341114; font-weight: 600; }
.confirmation { overflow-wrap: anywhere; line-height: 1.55; color: #d9deed; }
@media (max-height: 600px) {
  .status { margin: 10px 0; }
  .suggestions, .tags { max-height: 52px; }
  .form-buttons { margin-top: 12px; }
}
</style>
