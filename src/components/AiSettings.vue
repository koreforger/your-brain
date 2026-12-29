<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { defaultModels, type AiSettings, type AiModelInfo } from '../ai'
import ModelOrder from './ModelOrder.vue'
import { message } from '../thoughts'

const props = defineProps<{ initial?: AiSettings; continueLabel?: string }>()
const emit = defineEmits<{ saved: [settings: AiSettings] }>()
const settings = ref<AiSettings>()
const models = ref(defaultModels())
const catalog=ref<AiModelInfo[]>([])
const catalogLoading=ref(false)
const catalogError=ref('')
async function loadCatalog(refresh=false){catalogLoading.value=true;catalogError.value='';try{catalog.value=await invoke('list_ai_models',{refresh})}catch(e){catalogError.value=message(e)}finally{catalogLoading.value=false}}
const prompt = ref('')
const key = ref('')
const busy = ref(false)
const error = ref('')
const saved = ref(false)
function apply(value: AiSettings) {
  settings.value = value
  models.value = value.models.map(m=>({...m}))
  prompt.value = value.prompt
}
async function load() {
  busy.value = true
  error.value = ''
  try { apply(props.initial ?? await invoke<AiSettings>('ai_settings')) }
  catch (e) { error.value = message(e) }
  finally { busy.value = false }
}
async function save(clearKey = false) {
  if (busy.value || !settings.value || !prompt.value.trim()) return
  busy.value = true
  error.value = ''
  saved.value = false
  try {
    const result = await invoke<AiSettings>('save_ai_settings', {
      models:models.value, prompt:prompt.value, key:clearKey ? null : key.value || null, clearKey,
    })
    key.value = ''
    apply(result)
    saved.value = true
    if (!clearKey) emit('saved',result)
  } catch (e) { error.value = message(e) }
  finally { busy.value = false }
}
onMounted(()=>{void load();void loadCatalog()})
</script>

<template>
  <form class="ai-settings" @submit.prevent="save()">
    <p>Rewrites use OpenRouter. The focused document and every other open document are sent to OpenRouter and its model provider. Other files in the thought are not included.</p>
    <template v-if="settings">
      <label for="openrouter-key">OpenRouter API key</label>
      <input id="openrouter-key" v-model="key" type="password" maxlength="4096" autocomplete="off" spellcheck="false" :disabled="busy" :placeholder="settings.hasKey ? 'Key saved · enter a replacement if needed' : 'Paste your OpenRouter API key'" @input="saved = false" />
      <p class="hint" v-if="settings.sharedKey">One OpenRouter key for this group and all its models. Saving or removing it updates every trusted device. It is encrypted before it reaches Firebase.</p>
      <p class="hint" v-else>The key is kept in Windows Credential Manager. Create or upgrade an encrypted group to share one key with your other devices.</p>
      <label>Models and fallback order</label>
      <ModelOrder v-model="models" :catalog="catalog" :loading="catalogLoading" :problem="catalogError" :disabled="busy" @refresh="loadCatalog(true)" @update:model-value="saved=false"/>
      <label for="ai-prompt">Default rewrite prompt</label>
      <textarea id="ai-prompt" v-model="prompt" rows="8" maxlength="16000" :disabled="busy" @input="saved = false"></textarea>
      <button type="button" class="reset" :disabled="busy" @click="prompt = settings.defaultPrompt; saved = false">Reset prompt</button>
      <p class="hint">You can adjust this prompt for one attempt in the rewrite review. No document changes until you accept a proposal.</p>
      <p v-if="saved" role="status">AI settings saved.</p>
      <div class="form-buttons">
        <button v-if="settings.hasKey" type="button" class="secondary" :disabled="busy" @click="save(true)">{{settings.sharedKey?'Remove group key':'Remove saved key'}}</button>
        <button class="primary" :disabled="busy || !prompt.trim() || !models.some(m=>m.enabled) || !models.length || (!!continueLabel && !settings.hasKey && !key.trim())">{{ busy ? 'Saving…' : continueLabel || 'Save AI settings' }}</button>
      </div>
    </template>
    <p v-else-if="busy" role="status">Loading AI settings…</p>
    <p v-if="error" class="problem" role="alert">{{ error }} <button v-if="!settings" type="button" @click="load">Retry</button></p>
  </form>
</template>

<style scoped>
p { color:#b2bdd4; font-size:13px; line-height:1.5; }
.hint { font-size:12px; color:#929fbd; }
select,textarea { width:100%; padding:10px; border:1px solid #ffffff24; border-radius:9px; background:#0b0f1b; color:#eef1fc; font:inherit; }
select { margin-bottom:15px; color-scheme:dark; }
textarea { resize:vertical; min-height:120px; max-height:30vh; user-select:text; }
.reset { color:var(--accent); font-size:12px; padding:6px 0; }
.problem { color:#ffb3b7; }
</style>
