<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { Download, Sparkles } from '@lucide/vue'
import { invoke } from '@tauri-apps/api/core'
import type { EditorSession } from '../workspaces'
import { message } from '../thoughts'

const props = defineProps<{ session: EditorSession; busy: boolean; activeTitle?: string }>()
const emit = defineEmits<{ open: [id: string]; create: []; export: []; save: [id: string]; ai: []; demote: []; promote: [] }>()
const conversions=ref<HTMLDetailsElement>()
function conversion(action:'demote'|'promote') { if(conversions.value)conversions.value.open=false;if(action==='demote')emit('demote');else emit('promote') }
const files = ref<{id:string; title:string; ownerId:string}[]>([])
const error = ref('')
async function load() {
  try {
    files.value = (await invoke<typeof files.value>('list_documents', {thought:props.session.thoughtId})).filter(f => f.ownerId === props.session.thoughtId)
    error.value = ''
  } catch (e) { error.value = message(e) }
}
onMounted(load)
watch(() => props.session, load)
</script>
<template>
  <div class="files" aria-label="Files owned by this thought">
    <strong>Files <small>{{ files.length }}</small></strong>
    <div class="inventory">
      <div v-for="file in files" :key="file.id" class="file">
        <button :disabled="busy" :title="file.title + ' · Open document'" @click="emit('open',file.id)">{{ file.title }}<small v-if="session.panels.some(p => p.documentId === file.id)">open</small></button>
        <button class="save" :disabled="busy" :aria-label="'Export ' + file.title + ' as Markdown'" title="Save as Markdown file" @click="emit('save',file.id)"><Download :size="13" /></button>
      </div>
      <button v-if="error" class="problem" @click="load">{{ error }} · Retry</button>
    </div>
    <details ref="conversions" class="conversions"><summary>Convert…</summary><div>
      <button :disabled="busy" title="Hold Ctrl, press T then Down" @click="conversion('demote')">Thought into another thought · Ctrl+T+↓</button>
      <button :disabled="busy || !session.panels.length" title="Hold Ctrl, press T then Up" @click="conversion('promote')">Document to new thought · Ctrl+T+↑</button>
    </div></details>
    <button class="ai" :disabled="busy || !session.panels.length" :title="'AI rewrite: ' + activeTitle + ' · Other open documents provide context'" @click="emit('ai')"><Sparkles :size="13" />AI</button>
    <button :disabled="busy" title="New file (Ctrl+N)" @click="emit('create')">+ New file</button>
    <button :disabled="busy" title="Export this thought and its direct relationships as Markdown" @click="emit('export')">Export thought…</button>
  </div>
</template>
<style scoped>
.files { display:flex; align-items:center; gap:12px; padding:7px 16px; min-width:0; background:#101421; border-bottom:1px solid #ffffff13; font-size:12px; }
strong { font-weight:550; white-space:nowrap; }
small { color:#929fbf; font-size:10px; margin-left:5px; }
.inventory { flex:1; min-width:0; display:flex; gap:6px; overflow:auto; scrollbar-width:thin; }
.file { display:flex; flex:none; background:#ffffff07; border-radius:6px; }
button { color:#b8c5e5; padding:5px 7px; white-space:nowrap; }
.file button:first-child { max-width:200px; overflow:hidden; text-overflow:ellipsis; display:block; }
button:hover { background:#ffffff0c; color:var(--accent); }
.ai { color:var(--accent); border:1px solid #a6b7ff38; border-radius:7px; gap:5px; }
.save { border-left:1px solid #ffffff12; border-radius:0 6px 6px 0; }
.conversions {position:relative;flex:none}.conversions summary{cursor:pointer;white-space:nowrap;padding:5px}.conversions>div{position:absolute;right:0;top:100%;z-index:8;background:#191d2c;border:1px solid #ffffff24;border-radius:10px;padding:8px;box-shadow:0 10px 30px #0008}.conversions button{display:block;text-align:left;font-size:12px}
</style>
