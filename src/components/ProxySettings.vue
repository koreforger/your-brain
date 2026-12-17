<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { ArrowLeft, Check, LoaderCircle } from '@lucide/vue'
import { message } from '../thoughts'

type Setting = { mode: 'system' | 'direct' } | { mode: 'manual'; address: string }
const emit = defineEmits<{ back: []; saved: []; verified: [] }>()
const mode = ref<Setting['mode']>('system')
const address = ref('')
const options = [
  { id: 'system', label: 'Use Windows settings', hint: 'Detect automatically, as Edge normally does.' },
  { id: 'manual', label: 'Manual proxy', hint: 'Use a specific server on this PC.' },
  { id: 'direct', label: 'No proxy', hint: 'Connect directly.' },
] as const
const current = computed<Setting>(() => mode.value === 'manual'
  ? { mode: 'manual', address: address.value.trim() }
  : { mode: mode.value })
const busy = ref<'read' | 'save' | 'test'>()
const error = ref('')
const result = ref('')
const saved = ref('')
const changed = computed(() => JSON.stringify(current.value) !== saved.value)
const valid = computed(() => mode.value !== 'manual' || !!address.value.trim())
const panel = ref<HTMLFormElement>()
watch([mode,address], () => { result.value = ''; error.value = '' }, { flush: 'sync' })
onMounted(async () => {
  busy.value = 'read'
  try {
    const setting = await invoke<Setting>('network_proxy', { action: 'read' })
    mode.value = setting.mode
    if (setting.mode === 'manual') address.value = setting.address
    saved.value = JSON.stringify(current.value)
  } catch (e) { error.value = message(e) }
  finally {
    busy.value = undefined
    await nextTick()
    panel.value?.querySelector<HTMLInputElement>('input:checked')?.focus()
  }
})
async function run(action: 'test' | 'save') {
  if (busy.value || !valid.value || (action === 'save' && !changed.value)) return
  busy.value = action
  result.value = ''
  error.value = ''
  try {
    const reply = await invoke<string>('network_proxy', { action, setting: current.value })
    if (action === 'save') {
      saved.value = JSON.stringify(current.value)
      emit('saved')
    } else {
      result.value = reply + (changed.value ? ' Save to apply.' : '')
      if (!changed.value) emit('verified')
    }
  } catch (e) { error.value = message(e) }
  finally { busy.value = undefined }
}
</script>

<template>
  <form ref="panel" @submit.prevent="run('save')">
    <button type="button" class="back" @click="emit('back')"><ArrowLeft :size="15"/>Workspace sync</button>
    <fieldset :disabled="!!busy">
      <legend>Connection for this PC</legend>
      <label v-for="option in options" :key="option.id" class="choice" :class="{ selected: option.id === mode }">
        <input v-model="mode" type="radio" name="proxy" :value="option.id"/>
        <span>{{ option.label }}<small>{{ option.hint }}</small></span>
      </label>
      <template v-if="mode==='manual'">
        <label class="address" for="proxy-host">Proxy address and port</label>
        <input id="proxy-host" v-model="address" maxlength="512" placeholder="proxy.example.com:8080" spellcheck="false" autocomplete="off" required />
        <p>HTTP or HTTPS. Leave out usernames and passwords.</p>
      </template>
    </fieldset>
    <p v-if="busy" role="status"><LoaderCircle class="spin" :size="14"/>{{ busy === 'test' ? 'Testing three services…' : busy==='read' ? 'Reading settings…' : 'Saving…' }}</p>
    <p v-else-if="error" class="error" role="alert">{{ error }}</p>
    <p v-else-if="result" class="success" role="status"><Check :size="15"/>{{ result }}</p>
    <p v-else>Test checks the connection without sending notes or a pairing key.</p>
    <div class="buttons">
      <button type="button" class="secondary" :disabled="!!busy || !valid" @click="run('test')">Test connection</button>
      <button class="primary" :disabled="!!busy || !valid || !changed">Save</button>
    </div>
  </form>
</template>

<style scoped>
.back { display:flex;align-items:center;gap:6px;font-size:13px;color:var(--accent);margin-bottom:18px;padding:0 }
fieldset { border:0;padding:0;margin:0;min-width:0 }
legend,.address { display:block;font-size:13px;color:#cad2ea;padding:0;margin:0 0 9px }
.choice { display:flex;gap:12px;align-items:center;font-size:14px;font-weight:510;margin:6px 0;cursor:pointer;padding:12px;border:1px solid #bfccff19;background:#aab2fa07;border-radius:12px }
.choice.selected { background:color-mix(in srgb,var(--accent) 9%,transparent);border-color:color-mix(in srgb,var(--accent) 48%,transparent) }
.choice:focus-within { outline:2px solid var(--accent); outline-offset:1px }
.choice input { margin:0;padding:0;width:16px;height:16px;accent-color:var(--accent);flex:none;box-shadow:none }
small { display:block;color:#b0bdd6;font-size:12px;font-weight:400;margin-top:4px }
.address { margin-top:16px }
p { display:flex;align-items:flex-start;gap:7px;font-size:13px;color:#b0bdd6;line-height:1.45;margin:14px 0 }
fieldset p { margin:6px 0 0;font-size:12px }
p svg { flex:none;margin-top:2px }
.buttons { display:flex;gap:10px }
.buttons button { flex:1;font-size:13px;padding:0 10px }
.success { color:#80e4c4 }
.error { color:#ffb4b4 }
.spin { animation:spin 1s linear infinite }
@keyframes spin { to { transform:rotate(360deg) } }
</style>
