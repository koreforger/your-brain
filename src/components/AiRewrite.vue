<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Check, Code2, Eye, LoaderCircle, RotateCcw, Settings2 } from '@lucide/vue'
import Modal from './Modal.vue'
import AiSettings from './AiSettings.vue'
import { defaultModels, modelLabel, tryModelsInOrder, type ModelConfig, type ModelAttempt, type AiSettings as Settings, type PreparedRewrite, type RewriteDraft } from '../ai'
import { previewMarkdown } from '../preview'
import { message } from '../thoughts'

const props = defineProps<{
  thought: string
  document: string
  accept: (original: string, markdown: string) => Promise<void>
}>()
const emit = defineEmits<{ close: [] }>()
const prepared = ref<PreparedRewrite>()
const draft = ref<RewriteDraft>()
const prompt = ref('')
const models=ref<ModelConfig[]>(defaultModels())
const model = ref<string>(models.value[0]!.id)
const enabledModels=computed(()=>models.value.filter(m=>m.enabled))
const attempts=ref<ModelAttempt[]>([])
const currentAttempt=computed(()=>attempts.value.find(a=>a.status==='trying'))
const loading = ref(true)
const generating = ref(false)
const accepting = ref(false)
const configuring = ref(false)
const raw = ref(false)
const error = ref('')
const promptOpen = ref(false)
let disposed = false
const originalHtml = computed(() => previewMarkdown(prepared.value?.original ?? ''))
const proposedHtml = computed(() => previewMarkdown(draft.value?.markdown ?? ''))
function configure(settings: Settings) {
  if (prepared.value) prepared.value.settings = settings
  prompt.value = settings.prompt
  models.value=settings.models.map(m=>({...m}))
  model.value=enabledModels.value[0]?.id ?? ''
  configuring.value = false
  void generate()
}
async function generate() {
  if (!prepared.value || generating.value || accepting.value || !prompt.value.trim()) return
  generating.value = true
  error.value = ''
  attempts.value=[]
  try {
    const token=prepared.value.token,runPrompt=prompt.value
    const ordered=[...enabledModels.value.filter(m=>m.id===model.value),...enabledModels.value.filter(m=>m.id!==model.value)].map(m=>({...m}))
    const result=await tryModelsInOrder({models:ordered,original:prepared.value.original,cancelled:()=>disposed,
      request:id=>invoke<RewriteDraft>('generate_ai_rewrite',{token,model:id,prompt:runPrompt}),
      update:attempt=>{const index=attempts.value.findIndex(a=>a.model===attempt.model);if(index<0)attempts.value.push(attempt);else attempts.value[index]=attempt},
    })
    if(!disposed){if(result)draft.value=result;else error.value=ordered.length?'No enabled model returned a complete rewrite. See the attempts below, adjust the list or prompt, and try again.':'Enable at least one model in AI settings.'}
  } catch (e) { if (!disposed) error.value = message(e) }
  finally { if (!disposed) generating.value = false }
}
async function prepare() {
  loading.value = true
  error.value = ''
  try {
    const result = await invoke<PreparedRewrite>('prepare_ai_rewrite',{thought:props.thought,document:props.document})
    if (disposed) { void invoke('release_ai_rewrite',{token:result.token}).catch(() => {}); return }
    prepared.value = result
    prompt.value = result.settings.prompt
    models.value=result.settings.models.map(m=>({...m}))
    model.value=enabledModels.value[0]?.id ?? ''
    if (!result.settings.hasKey) configuring.value = true
    else void generate()
  } catch (e) { if (!disposed) error.value = message(e) }
  finally { if (!disposed) loading.value = false }
}
async function accept() {
  if (!draft.value || !prepared.value || generating.value || accepting.value) return
  accepting.value = true
  error.value = ''
  try { await props.accept(prepared.value.original,draft.value.markdown); emit('close') }
  catch (e) { error.value = message(e) }
  finally { accepting.value = false }
}
onMounted(prepare)
onBeforeUnmount(() => {
  disposed = true
  if (prepared.value) void invoke('release_ai_rewrite',{token:prepared.value.token}).catch(() => {})
})
</script>

<template>
  <Modal :title="prepared ? 'AI rewrite · ' + prepared.title : 'AI rewrite'" wide :busy="accepting" @dismiss="emit('close')">
    <AiSettings v-if="configuring" :initial="prepared?.settings" continue-label="Save & rewrite" @saved="configure" />
    <template v-else>
      <div v-if="prepared" class="scope">
        <div><strong>{{ prepared.owner }} / {{ prepared.title }}</strong><p>Only this document will be replaced if you accept.</p></div>
        <button class="secondary" :disabled="generating || accepting" @click="configuring = true"><Settings2 :size="14" /> AI settings</button>
      </div>
      <details v-if="prepared?.contextTitles.length" class="context"><summary>{{ prepared.contextTitles.length }} other open {{ prepared.contextTitles.length === 1 ? 'document' : 'documents' }} sent as context</summary><ul><li v-for="title in prepared.contextTitles" :key="title">{{ title }}</li></ul></details>
      <p class="disclosure">Open document text is sent to OpenRouter and each provider tried. Enabled models run once each in order until one returns a complete rewrite. Closing stops further attempts; it cannot retract a request already sent.</p>
      <div v-if="draft" class="view-controls"><span>Compare the facts before accepting. Accept is a single undoable edit.</span><button class="secondary" :disabled="accepting" @click="raw = !raw"><Eye v-if="raw" :size="14" /><Code2 v-else :size="14" />{{ raw ? 'Preview' : 'Markdown' }}</button></div>
      <div v-if="draft && prepared" class="comparison">
        <section><h3>Original</h3><textarea v-if="raw" readonly aria-label="Original Markdown" :value="prepared.original"></textarea><article v-else class="rendered" tabindex="0" aria-label="Original preview" v-html="originalHtml"></article></section>
        <section><h3>Proposed rewrite <small>{{ modelLabel(draft.model) }}</small></h3><textarea v-if="raw" readonly aria-label="Proposed Markdown" :value="draft.markdown"></textarea><article v-else class="rendered" tabindex="0" aria-label="Proposed preview" v-html="proposedHtml"></article></section>
      </div>
      <div v-if="loading || generating" class="progress" role="status"><LoaderCircle :size="18" />{{ loading ? 'Preparing saved documents…' : 'Trying ' + modelLabel(currentAttempt?.model ?? model) + '…' }}<small>Your original stays unchanged. Each model has a 90-second request timeout.</small></div>
      <details v-if="prepared" class="prompt" :open="promptOpen" @toggle="promptOpen = ($event.target as HTMLDetailsElement).open">
        <summary>Adjust prompt or model for this attempt</summary>
        <label for="rewrite-model">Start with</label><select id="rewrite-model" v-model="model" :disabled="generating || accepting"><option v-for="item in enabledModels" :key="item.id" :value="item.id">{{ modelLabel(item.id) }}</option></select>
        <label for="rewrite-prompt">One-time prompt</label><textarea id="rewrite-prompt" v-model="prompt" rows="5" maxlength="16000" :disabled="generating || accepting"></textarea>
        <p>The remaining enabled models follow in saved order. This starting model and prompt apply only to this attempt. Retry always starts from the original document.</p>
      </details>
      <p v-if="error" class="problem" role="alert">{{ error }}</p>
      <details v-if="attempts.length" class="attempts" :open="!!error" aria-label="Model attempt history"><summary>Model attempts · {{attempts.length}}<span v-if="draft && attempts.some(a=>a.status==='answered')"> · answered by {{modelLabel(draft.model)}}</span></summary><ol><li v-for="attempt in attempts" :key="attempt.model"><strong>{{modelLabel(attempt.model)}} — {{attempt.status}}</strong><p>{{attempt.message}}</p></li></ol></details>
      <p v-if="error && draft">The last completed proposal is still shown.</p>
      <div class="form-buttons">
        <button class="secondary" :disabled="accepting" @click="emit('close')">Discard &amp; close</button>
        <button v-if="!prepared && !loading" class="primary" @click="prepare">Retry</button>
        <button v-if="prepared" class="secondary" :disabled="generating || accepting || !prompt.trim()" @click="generate"><RotateCcw :size="14" />{{ draft ? 'Try again' : 'Retry rewrite' }}</button>
        <button v-if="draft" class="primary" :disabled="generating || accepting" @click="accept"><Check :size="16" />{{ accepting ? 'Saving…' : 'Accept rewrite' }}</button>
      </div>
    </template>
  </Modal>
</template>

<style scoped>
.scope,.view-controls { display:flex; justify-content:space-between; align-items:center; gap:12px; }
.scope strong { overflow-wrap:anywhere; }
p,.context,summary { font-size:12px; color:#aebbd5; line-height:1.5; }
p { margin:5px 0; }
.scope button { flex:none; padding:7px 10px; font-size:12px; }
.context { margin:6px 0; }
summary { cursor:pointer; color:var(--accent); }
.disclosure { margin-bottom:12px; }
.view-controls { color:#aebbd5; font-size:12px; margin:9px 0; }
.view-controls button { padding:6px 9px; font-size:12px; flex:none; }
.comparison { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr); gap:12px; }
.comparison section { min-width:0; border:1px solid #ffffff20; border-radius:10px; overflow:hidden; }
h3 { font-size:12px; font-weight:550; color:#aebbd5; padding:10px 14px; margin:0; border-bottom:1px solid #ffffff15; }
.rendered,.comparison textarea { height:min(32vh,360px); overflow:auto; padding:15px; user-select:text; scrollbar-width:thin; font-size:14px; line-height:1.7; overflow-wrap:anywhere; }
h3 small { float:right; color:#8796b7; font-size:10px; font-weight:400; }
.rendered :deep(:is(h1,h2,h3,h4,h5,h6)) { white-space:normal; overflow:visible; max-width:none; text-overflow:clip; line-height:1.3; padding:0; margin:.8em 0 .5em; letter-spacing:-.02em; font-weight:600; border:0; color:#eef1fc; }
.rendered :deep(h1) { font-size:1.65em; }
.rendered :deep(h2) { font-size:1.4em; }
.rendered :deep(h3) { font-size:1.2em; }
.rendered :deep(p) { margin:.7em 0; }
.rendered :deep(pre) { overflow:auto; white-space:pre-wrap; }
.rendered :deep(table) { border-collapse:collapse; }
.rendered :deep(td),.rendered :deep(th) { border:1px solid #ffffff29; padding:5px 8px; }
.rendered :deep(a) { color:var(--accent); }
textarea,select { width:100%; color:#eef1fc; background:#0a0e18; border:1px solid #ffffff24; border-radius:8px; padding:9px; font:inherit; color-scheme:dark; }
.comparison textarea { border:0; border-radius:0; resize:none; font-family:Consolas,monospace; font-size:12px; }
.prompt { margin-top:14px; }
.prompt label { margin-top:12px; }
.prompt textarea { min-height:90px; max-height:22vh; resize:vertical; font-size:12px; user-select:text; }
.progress { display:flex; flex-wrap:wrap; align-items:center; justify-content:center; gap:9px; padding:28px 10px; color:var(--accent); font-size:14px; }
.progress svg { animation:spin 1s linear infinite; }
.progress small { flex-basis:100%; text-align:center; color:#aebbd5; font-size:12px; }
.problem { color:#ffb3b7; margin-top:12px; }
.attempts{margin:12px 0}.attempts ol{padding-left:22px;max-height:200px;overflow:auto}.attempts li{font-size:12px;color:#aebbd5;margin:9px 0;overflow-wrap:anywhere}.attempts strong{font-weight:500}
.form-buttons { position:sticky; bottom:0; z-index:1; background:#141827; padding:12px 0; margin-top:12px; }
@keyframes spin { to { transform:rotate(1turn); } }
@media(max-width:700px) { .comparison { grid-template-columns:1fr; } .rendered,.comparison textarea { height:23vh; } .form-buttons { flex-wrap:wrap; } }
</style>
