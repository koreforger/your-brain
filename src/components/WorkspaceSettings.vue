<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { message } from '../thoughts'

defineProps<{ count: number }>()
defineEmits<{ manage: [] }>()
const limit = ref(5)
const ready = ref(false)
const busy = ref(false)
const error = ref('')
const saved = ref(false)
async function load() {
  busy.value = true
  try { limit.value = await invoke<number>('workspace_limit'); ready.value = true; error.value = '' }
  catch (e) { error.value = message(e) }
  finally { busy.value = false }
}
async function save() {
  if (busy.value || !Number.isInteger(limit.value) || limit.value < 1 || limit.value > 100) return
  busy.value = true
  error.value = ''
  saved.value = false
  try { limit.value = await invoke<number>('workspace_limit', {value:limit.value}); saved.value = true }
  catch (e) { error.value = message(e) }
  finally { busy.value = false }
}
onMounted(load)
</script>
<template>
  <form @submit.prevent="save">
    <label for="workspace-limit">Maximum workspaces on this PC</label>
    <input id="workspace-limit" v-model.number="limit" autofocus type="number" min="1" max="100" step="1" required :disabled="busy || !ready" @input="saved = false" />
    <p>Default: 5. Currently {{ count }}. All existing workspaces stay visible when you lower this limit. Increase it to create, download or restore more.</p>
    <p v-if="error" class="problem" role="alert">{{ error }} <button v-if="!ready" type="button" @click="load">Retry</button></p>
    <p v-if="saved" role="status">Workspace limit saved.</p>
    <div class="form-buttons">
      <button class="secondary" type="button" :disabled="busy" @click="$emit('manage')">Manage workspaces</button>
      <button class="primary" :disabled="busy || !ready">Save limit</button>
    </div>
  </form>
</template>
<style scoped>
p { color:#aeb8d3; font-size:13px; line-height:1.5; }
.problem { color:#ffb3b7; }
</style>
