<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { Layers, Check, Pencil, Trash2, Plus, RotateCcw, Cloud } from '@lucide/vue'
import Modal from './Modal.vue'
import type { CloudState } from '../cloud'

type Item = {id:string; name:string}
type Change = 'rename'|'delete'|'restore'
const props = defineProps<{ active:string; items:Item[]; cloud?:CloudState; busy:boolean; problem:string;
  save:(change:Change,id:string,value:string)=>Promise<boolean> }>()
const emit=defineEmits<{ open:[id:string]; create:[]; close:[] }>()
const action=ref<Change>()
const item=ref<Item>()
const title=ref('')
const field=ref<HTMLInputElement>()
const cancel=ref<HTMLButtonElement>()
const rows=ref<HTMLElement>()
const failed=ref(false)
const info=(id:string)=>props.cloud?.workspaces.find(w=>w.id===id)
const selected=computed(()=>info(item.value?.id || ''))
const deleted=computed(()=>props.cloud?.workspaces.filter(w=>w.deletedAt) ?? [])
const days=(at:number)=>Math.max(0,Math.ceil((at+30*86400000-Date.now())/86400000))
function focus(index:number){
  const list=rows.value?.querySelectorAll<HTMLButtonElement>('.choice')
  if(list?.length)list[(index+list.length)%list.length]?.focus()
}
async function edit(type:Change,value:Item){
  action.value=type;item.value=value;title.value=value.name;failed.value=false
  await nextTick()
  if(type==='rename'){field.value?.focus();field.value?.select()}else cancel.value?.focus()
}
async function back(){
  action.value=undefined;failed.value=false;await nextTick()
  focus(Math.max(0,props.items.findIndex(w=>w.id===item.value?.id)))
}
async function submit(){
  if(props.busy||!action.value||!item.value)return
  if(await props.save(action.value,item.value.id,title.value.trim()))await back()
  else failed.value=true
}
function keys(e:KeyboardEvent,w:Item,index:number){
  if(e.key==='ArrowUp'||e.key==='ArrowDown'){e.preventDefault();focus(index+(e.key==='ArrowDown'?1:-1))}
  if(e.key==='F2'){e.preventDefault();void edit('rename',w)}
  if(e.key==='Delete'){e.preventDefault();void edit('delete',w)}
}
</script>
<template>
  <Modal :title="action==='rename'?'Rename workspace':action==='delete'?'Delete workspace?':action==='restore'?'Restore workspace?':'Workspaces'" :busy="busy" @dismiss="emit('close')">
    <form v-if="action && item" @submit.prevent="submit">
      <template v-if="action==='rename'">
        <label for="workspace-name">Workspace name</label>
        <input ref="field" id="workspace-name" v-model="title" maxlength="80" :readonly="busy" autocomplete="off" />
        <p v-if="selected?.linked">The new name will appear on all linked devices when they sync.</p>
      </template>
      <template v-else>
        <strong>{{ item.name }}</strong>
        <p v-if="action==='delete'">Move this workspace and all its notes to Recently deleted{{ selected?.linked?' on every linked device':'' }}? You can restore it for 30 days.</p>
        <p v-else>Return this workspace and its notes to the list{{ selected?.linked?' on every linked device':'' }}.</p>
        <p v-if="selected">{{ selected.thoughts }} thoughts · {{ selected.documents }} documents</p>
      </template>
      <p v-if="failed" class="problem" role="alert">{{ problem }}</p>
      <div class="form-buttons">
        <button type="button" class="secondary" ref="cancel" :disabled="busy" @click="back">Cancel</button>
        <button class="primary" :class="{danger:action==='delete'}" :disabled="busy||!title.trim()">{{ action==='rename'?'Rename':action==='delete'?'Delete workspace':'Restore' }}</button>
      </div>
    </form>
    <template v-else>
      <div ref="rows" class="choices">
        <div class="row" v-for="(w,index) in items" :key="w.id" @keydown="keys($event,w,index)">
          <button class="choice" :aria-current="w.id===active" :disabled="busy" @click="emit('open',w.id)">
            <Check v-if="w.id===active" :size="16"/><Layers v-else :size="16"/><span>{{w.name}}</span>
            <Cloud v-if="info(w.id)?.linked" :size="14"/>
          </button>
          <button class="icon-button" :disabled="busy" title="Rename (F2)" :aria-label="'Rename '+w.name" @click="edit('rename',w)"><Pencil :size="15"/></button>
          <button class="icon-button remove" :disabled="busy" title="Delete (Delete)" :aria-label="'Delete '+w.name" @click="edit('delete',w)"><Trash2 :size="15"/></button>
        </div>
      </div>
      <button class="choice add" :disabled="busy" @click="emit('create')"><Plus :size="17"/> New workspace</button>
      <details v-if="deleted.length">
        <summary>Recently deleted · {{deleted.length}}</summary>
        <div class="row archived" v-for="w in deleted" :key="w.id">
          <div>{{w.name}}<small>{{w.pending==='delete'?'Waiting to sync':days(w.deletedAt!)+' days left'}}</small><small v-if="w.issue">{{w.issue}}</small></div>
          <button class="secondary" :disabled="busy || (!days(w.deletedAt!) && w.pending!=='delete')" @click="edit('restore',w)"><RotateCcw :size="14"/> Restore</button>
        </div>
      </details>
    </template>
  </Modal>
</template>
<style scoped>
.row {display:flex;align-items:center;gap:4px}
.row .choice {flex:1;min-width:0}
.row .choice span {overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.remove:hover {color:#ffa5ae}
.danger {background:#ff9ba7;color:#31151c}
details {border-top:1px solid #ffffff18;margin-top:12px;padding-top:14px;font-size:14px}
summary {color:#b7bdd4;cursor:pointer}
.archived {justify-content:space-between;margin-top:12px;overflow-wrap:anywhere}
.archived button {flex-shrink:0}
small {display:block;color:#a5aecb;margin-top:4px}
p {color:#bbc1d5;font-size:14px;line-height:1.55}
strong {overflow-wrap:anywhere}
</style>
