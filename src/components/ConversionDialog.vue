<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import Modal from './Modal.vue'
import ThoughtPicker from './ThoughtPicker.vue'
import { message } from '../thoughts'
const props=defineProps<{workspace:string;source:string;document?:string;busy:boolean;failure:string}>()
const emit=defineEmits<{close:[];convert:[args:Record<string,unknown>]}>()
const plan=ref<{title:string;documents:[string,string,number][];metadata:boolean;stamp:string}>()
const error=ref('')
const title=ref('')
const titleField=ref<HTMLInputElement>()
const destination=ref<{id:string;title:string}>()
const choosing=ref(false)
const selectedFile=computed(()=>plan.value?.documents.find(d=>d[0]===props.document))
async function load(){
  error.value=''
  try {
    plan.value=await invoke('prepare_conversion',{workspace:props.workspace,source:props.source,document:props.document ?? null})
    title.value=selectedFile.value?.[1].replace(/\.md$/i,'') ?? ''
    await nextTick();titleField.value?.focus();titleField.value?.select()
  } catch(e){error.value=message(e)}
}
async function choose(id:string){
  if(id===props.source){error.value='Choose a different thought.';return}
  try {
    const other=await invoke<{title:string}>('prepare_conversion',{workspace:props.workspace,source:id,document:null})
    destination.value={id,title:other.title};choosing.value=false;error.value=''
  }catch(e){error.value=message(e)}
}
function run(){
  if(!plan.value || props.busy || (props.document ? !title.value.trim() : !destination.value))return
  emit('convert',{source:props.source,document:props.document ?? null,target:destination.value?.id ?? null,title:title.value,stamp:plan.value.stamp})
}
onMounted(load)
</script>
<template>
  <Modal :title="document ? 'Document to new thought' : 'Move thought into another'" :busy="busy" @dismiss="emit('close')">
    <p v-if="error" role="alert" class="problem">{{error}} <button v-if="!plan" @click="load">Retry</button></p>
    <p v-if="!plan && !error">Checking saved documents…</p>
    <template v-if="plan">
      <form v-if="document" @submit.prevent="run">
        <p>Move <strong>{{selectedFile?.[1]}}</strong> from <strong>{{plan.title}}</strong> into a new thought. Its Markdown is preserved. Other documents and the original thought stay in place. If it is the last file, a blank Notes.md replaces it.</p>
        <label for="new-thought-title">New thought title</label><input ref="titleField" id="new-thought-title" v-model="title" autofocus required maxlength="500" :disabled="busy"/>
        <p v-if="failure" role="alert" class="problem">{{failure}}</p>
        <div class="form-buttons"><button type="button" class="secondary" :disabled="busy" @click="emit('close')">Cancel</button><button class="primary" :disabled="busy || !title.trim()">Create thought</button></div>
      </form>
      <template v-else>
        <template v-if="choosing">
          <ThoughtPicker :workspace="workspace" :show-completed="true" :exclude="source" :allow-create="false" :busy="busy" @open="choose"/>
          <button class="secondary" @click="choosing=false">Back to review</button>
        </template>
        <template v-else>
          <p>Move all <strong>{{plan.documents.length}}</strong> files from <strong>{{plan.title}}</strong> into another thought in this workspace, then remove the original thought. Markdown is preserved. There is no one-step Undo.</p>
          <ul><li v-for="file in plan.documents" :key="file[0]">{{file[1]}}</li></ul>
          <p v-if="plan.metadata">Its status, flags, reminder and relationships will stop being active. Their details are preserved in an additional Markdown file in the destination.</p>
          <button class="secondary" :disabled="busy" @click="choosing=true">{{destination ? 'Destination: '+destination.title : 'Choose destination…'}}</button>
          <p v-if="failure" role="alert" class="problem">{{failure}}</p>
          <div class="form-buttons"><button class="secondary" :disabled="busy" @click="emit('close')">Cancel</button><button class="primary" :disabled="busy || !destination" @click="run">Move files and convert</button></div>
        </template>
      </template>
    </template>
  </Modal>
</template>
<style scoped>
p,li {font-size:13px;line-height:1.6;color:#b8c5e5;overflow-wrap:anywhere} ul {max-height:150px;overflow:auto;padding-left:22px} strong{color:#edf0ff}.problem{color:#ffb4b4} label{display:block;font-size:13px;margin-bottom:8px}
</style>
