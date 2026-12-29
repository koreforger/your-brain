<script setup lang="ts">
import { computed, ref, nextTick, watch } from 'vue'
import { Cloud, Laptop, RefreshCw, ShieldCheck, ArrowRight, Pause, Play, Copy, Check, Unlink, LoaderCircle } from '@lucide/vue'
import Modal from './Modal.vue'
import ProxySettings from './ProxySettings.vue'
import GroupSecurity from './GroupSecurity.vue'
import type { Action, CloudSpace, CloudState, Connection, Remote } from '../cloud'

const props = defineProps<{ state?: CloudState; active: string; operation?: Action; available?: Remote[]; problem: string; connection: Connection; connectionError: string }>()
const emit = defineEmits<{ run: [action: Action, id?: string, token?: string]; dismiss: []; open: [id: string]; retry: [] }>()
const offline = computed(() => props.connection !== 'online')
const input = ref<HTMLInputElement>()
const network = ref(false)
const proxyButton = ref<HTMLButtonElement>()
async function backToSync() {
  network.value = false
  await nextTick()
  proxyButton.value?.focus()
}
const token = ref('')
const groupName=ref('My group')
const copied = ref('')
const copyingError = ref('')
const confirm = ref<{ action: 'detachForeign' | 'publish' | 'disconnect' | 'unlink'; space?: CloudSpace }>()
const device = computed(() => props.state?.device)
const locked = computed(() => !!props.operation && props.operation !== 'status')
const unseen = computed(() => props.available?.filter(r => !props.state?.workspaces.some(w => w.id === r.id)))
const tab=ref<'sync'|'cloud'|'device'>('sync')
const spaces = computed(() => [...(props.state?.workspaces || [])].filter(w=>!w.deletedAt).sort((a,b) => Number(b.id===props.active)-Number(a.id===props.active)))
const cancel = ref<HTMLButtonElement>()
watch(confirm,async value => { if(value){await nextTick();cancel.value?.focus()} })
watch(device,async (value,previous) => { if(!value){await nextTick();input.value?.focus()} else if(!previous){tab.value='device'} },{ immediate:true })
function connect(){
  if(!token.value.trim() || props.operation || offline.value) return
  emit('run','connect',undefined,token.value.trim())
  token.value=''
}
function proceed(){
  if(!confirm.value) return
  emit('run',confirm.value.action,confirm.value.space?.id)
  confirm.value=undefined
}
async function copy(id:string){
  copyingError.value=''
  try { await navigator.clipboard.writeText(id);copied.value=id }
  catch { copyingError.value='Copy this ID manually · '+id }
}
const selected = computed(() => spaces.value.find(w=>w.id===props.active))
const reviewing = ref('')
function resolve(action:'original'|'copy'|'both') {
  const d=props.state?.detail
  if(d) emit('run',action,reviewing.value,JSON.stringify({id:d.id,revision:d.revision,originalRevision:d.originalRevision}))
}
function describe(item:CloudSpace){
  if(item.foreign) return 'Saved link to another device group'
  if(!item.linked || item.detached) return 'Local only'
  if(item.paused) return 'Paused · '+item.changes+' pending'
  if(item.running) return 'Syncing…'
  if(item.blocked) return 'Sync needs attention'
  if(item.manual) return props.state?.online ? 'Queued' : 'Waiting for connection'
  if(item.incoming) return 'Update waiting'
  if(!item.rev) return 'Waiting to publish'
  if(item.changes) {
    const due = item.due && new Date(item.due)
    const when = due && item.due! > Date.now() ? 'Sync after '+due.toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'}) : props.state?.online ? 'Sync pending' : 'Waiting for connection'
    return item.changes+' saved here · '+when
  }
  if(!item.checked) return 'Ready to sync'
  return 'Checked '+new Date(item.checked).toLocaleString(undefined,{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit'})
}
</script>

<template>
  <Modal :title="network ? 'Proxy settings' : 'Workspace sync'" :busy="locked" @dismiss="emit('dismiss')">
    <ProxySettings v-if="network" @back="backToSync" @saved="emit('retry');backToSync()" @verified="offline && emit('retry')"/>
    <div v-else class="sync">
      <div v-if="offline" class="connection" role="status">
        <template v-if="connection==='offline'">
          <div class="grow"><strong>Working offline</strong><small>Local changes stay on this PC until sync resumes.</small></div>
          <button class="link" @click="emit('retry')"><RefreshCw :size="13"/> Retry</button>
        </template>
        <template v-else><LoaderCircle class="spin" :size="15"/>Checking connection…</template>
      </div>
      <template v-if="state?.detail && reviewing">
        <div class="cap">Compare saved versions</div>
        <div class="versions">
          <div v-if="state.detail.original !== null"><strong>{{ state.detail.originalTitle }}</strong><pre tabindex="0">{{state.detail.original}}</pre></div>
          <div><strong>{{state.detail.title}}</strong><pre tabindex="0">{{state.detail.text}}</pre></div>
        </div>
        <p v-if="state.detail.original !== null">Choosing one version removes the conflict copy. The original keeps its name.</p>
        <div class="tools" v-if="state.detail.original !== null">
          <button class="secondary" :disabled="locked" @click="resolve('original')">Use original</button>
          <button class="secondary" :disabled="locked" @click="resolve('copy')">Use copy text</button>
        </div>
        <div class="tools">
          <button class="secondary" :disabled="locked" @click="emit('run','status')">Back</button>
          <button class="primary" :disabled="locked" @click="resolve('both')">{{state.detail.original === null?'Keep recovery':'Keep both'}}</button>
        </div>
      </template>
      <template v-else-if="confirm">
        <h3>{{ confirm.action === 'detachForeign' ? 'Release the previous group link?' : confirm.action === 'disconnect' ? 'Disconnect this PC?' : confirm.action === 'unlink' ? 'Remove the local link?' : 'Publish this workspace?' }}</h3>
        <p v-if="confirm.action==='detachForeign'">Keep the current local copy of <strong>{{confirm.space?.name}}</strong> and remove its link to the previous group. Cloud copies stay in the old group. Any unapplied remote changes stay there. You can then publish this local copy to the new group using fresh encryption keys.</p>
        <p v-if="confirm.action==='publish'">Upload all thoughts, documents, links and reminders from <strong>{{ confirm.space?.name }}</strong> to your <strong>{{ device?.group }}</strong> group. Devices with access can read, edit and delete these notes. Changes sync both ways.</p>
        <p v-else-if="confirm.action==='disconnect'">Remove this installation's saved credentials and encryption key, and pause its links. Local and cloud notes stay intact. Save a recovery kit first if this is your last trusted installation. Reconnecting requires another trusted device's invitation or your recovery kit.</p>
        <p v-else-if="confirm.action==='unlink'">Keep both copies of <strong>{{ confirm.space?.name }}</strong> and stop syncing. Your Brain retains the last shared version locally so you can reconnect safely.</p>
        <div class="form-buttons">
          <button class="secondary" ref="cancel" @click="confirm=undefined">Cancel</button>
          <button class="primary" :disabled="offline && confirm.action==='publish'" @click="proceed">{{ confirm.action==='publish'?'Publish now':confirm.action==='disconnect'?'Disconnect':'Remove link' }}</button>
        </div>
      </template>
      <form v-else-if="!device" @submit.prevent="connect">
        <div class="welcome">
          <div class="symbol"><Cloud :size="23" /></div>
          <div><h3>Connect this computer</h3><span>Keep a copy on each device</span></div>
        </div>
        <p>Create a group once, or join using an invitation from any trusted device. Your notes stay local until you publish a workspace.</p>
        <label for="group-name">New group name</label>
        <input id="group-name" v-model="groupName" maxlength="120" :disabled="locked"/>
        <button type="button" class="secondary" :disabled="offline || locked || !groupName.trim()" @click="emit('run','createGroup',undefined,JSON.stringify({name:groupName.trim()}))">Create encrypted group</button>
        <label for="pairing">Device token</label>
        <input id="pairing" ref="input" v-model="token" type="password" autocomplete="off" placeholder="Paste token or invitation" :readonly="locked" autofocus />
        <p class="hint"><ShieldCheck :size="16" />Pairing alone uploads no notes.</p>
        <div class="form-buttons">
          <button type="button" class="secondary" :disabled="locked" @click="emit('dismiss')">Stay local</button>
          <button class="primary" :disabled="offline || !!operation || !token.trim()">Connect <ArrowRight :size="15" /></button>
        </div>
      </form>
      <template v-else>
        <nav aria-label="Sync views">
          <button :aria-pressed="tab==='sync'" @click="tab='sync'">Workspaces</button>
          <button :aria-pressed="tab==='cloud'" :disabled="offline || locked" @click="tab='cloud';emit('run','list')">Cloud</button>
          <button :aria-pressed="tab==='device'" @click="tab='device'">Devices</button>
        </nav>
        <template v-if="tab==='device'">
        <div class="welcome">
          <div class="symbol"><Laptop :size="22" /></div>
          <div class="grow"><h3>{{ device.label }}</h3><span>Connected · {{state?.groupName || device.group}}</span></div>
        </div>
        <GroupSecurity v-if="state && !device.spaces" :state="state" :disabled="offline || locked" @run="(action,id,input)=>emit('run',action,id,input)"/>
        <details>
          <summary>Manage connection</summary>
          <button class="link" @click="copy(device.uid)">{{copied===device.uid?'Copied':'Copy device ID'}}</button>
          <button class="disconnect" :disabled="!!operation" @click="confirm={action:'disconnect'}">Disconnect this PC</button>
        </details>
        </template>
        <template v-else-if="tab==='cloud'">
          <div class="cap">Open from cloud</div>
          <p v-if="!locked && unseen && !unseen.length">All available workspaces are already on this PC.</p>
          <div class="row" v-for="r in unseen" :key="r.id">
            <div class="grow"><strong>{{r.name}}</strong><small v-if="r.deletedAt">Deleted {{new Date(r.deletedAt).toLocaleDateString()}}</small></div>
            <button v-if="r.deletedAt" class="link" :disabled="offline || locked" @click="emit('run','recover',r.id,String(r.rev))">Restore</button>
            <button v-else class="link" :disabled="offline || locked" @click="emit('run','join',r.id)">Download</button>
          </div>
          <button class="link all" :disabled="offline || locked" @click="emit('run','list')"><RefreshCw :size="14"/> Refresh</button>
        </template>
        <template v-else>
        <div class="welcome" v-if="selected">
          <div class="symbol"><Cloud :size="22"/></div>
          <div class="grow"><h3>{{selected.name}}</h3><span>{{describe(selected)}}</span></div>
          <button v-if="selected.linked && !selected.paused" class="primary" :disabled="offline || locked" @click="emit('run','run')">Sync now</button>
          <button v-else-if="!selected.linked && !selected.foreign && !device.spaces" class="primary" :disabled="offline || locked" @click="confirm={action:'publish',space:selected}">Publish</button>
        </div>
        <section v-for="item in spaces" :key="item.id">
          <div class="row" v-if="item.id!==active || item.linked">
            <div class="grow">
              <strong v-if="item.id===active">Sync options</strong>
              <button v-else class="open" :disabled="locked" title="Open workspace" @click="emit('open',item.id)">{{ item.name }} <ArrowRight :size="12" /></button>
              <small v-if="item.id!==active" :class="{live:item.linked&&!item.paused&&!item.issue}">{{ describe(item) }}</small>
            </div>
            <button v-if="item.linked && item.detached" class="link" :disabled="offline || !!operation" @click="emit('run','resume',item.id)">Reconnect</button>
            <template v-else-if="item.linked">
              <button class="icon-button" :title="'Copy workspace ID · '+item.id" aria-label="Copy workspace ID" @click="copy(item.id)"><Check v-if="copied===item.id" :size="14" /><Copy v-else :size="14" /></button>
              <button class="link" :disabled="!!operation || (offline && item.paused)" @click="emit('run',item.paused?'resume':'pause',item.id)"><Play v-if="item.paused" :size="13"/><Pause v-else :size="13"/>{{item.paused?'Resume':'Pause'}}</button>
              <button v-if="item.paused" class="icon-button" :disabled="!!operation" title="Remove link" aria-label="Remove link" @click="confirm={action:'unlink',space:item}"><Unlink :size="14"/></button>
            </template>
            <button v-else-if="item.foreign && !device.spaces" class="link" :disabled="locked" @click="confirm={action:'detachForeign',space:item}">Release old group link</button>
            <button v-else-if="!item.foreign && !device.spaces" class="link" :disabled="offline || !!operation" @click="confirm={action:'publish',space:item}">Publish</button>
          </div>
          <button v-if="item.linked && item.manual" class="link" :disabled="locked" @click="emit('run','cancel',item.id)">Cancel queued sync</button>
          <p v-if="item.linked && item.issue" class="problem">{{ item.issue }}</p>
          <div v-if="item.linked && item.reviews?.length" class="warning">Both versions saved
            <button v-for="r in item.reviews" :key="r.id" class="link" :disabled="locked" @click="reviewing=item.id;emit('run','compare',item.id,JSON.stringify({id:r.id}))">Compare · {{ r.name }}</button>
          </div>
          <p v-else-if="item.linked && item.conflicts" class="warning">{{ item.conflicts }} conflict copies saved. Search for “conflict” in this workspace. <button class="link" @click="emit('run','acknowledge',item.id)">Got it</button></p>
        </section>
        <button v-if="spaces.filter(w=>w.linked&&!w.paused).length>1" class="link all" :disabled="offline || locked" @click="emit('run','all')">Sync all linked workspaces</button>
        </template>
      </template>
      <p v-if="locked" role="status" class="hint"><LoaderCircle :size="15" class="spin"/> {{ operation==='connect'?'Connecting…':'Checking for updates…' }}</p>
      <p v-if="connectionError" class="problem" role="alert">{{ connectionError }}</p>
      <p v-else-if="problem||copyingError" class="problem" role="alert">{{ problem || copyingError }}</p>
      <button v-if="!confirm && !state?.detail" class="link proxy" ref="proxyButton" :disabled="locked" @click="network=true">Proxy settings</button>
    </div>
  </Modal>
</template>

<style scoped>
summary { cursor:pointer; color:var(--accent); font-size:14px; padding:10px 0; }
details input { min-width:0; flex:1; }
.sync { overflow-wrap:anywhere; }
.connection { display:flex;align-items:center;gap:12px;border:1px solid #e9b66436;border-radius:12px;padding:12px;margin-bottom:14px;font-size:13px;color:#f2cc93;background:#ebb25709 }
.connection strong { color:inherit }
.sync button:disabled { opacity:.45;cursor:not-allowed }
.sync .proxy { margin:14px auto 0;display:block;font-size:12px;color:#b2beda }
nav { display:flex; background:#06081280; border-radius:11px; padding:4px; margin-bottom:18px; }
nav button {flex:1;padding:9px 6px;font-size:13px;color:#a9b4d0}
nav button[aria-pressed=true] { background:#a9b7ff20;color:var(--accent) }
details {border-top:1px solid #ffffff12;padding:7px 0}
details .disconnect {display:flex;margin:6px 0;color:#ffaeaf}
.welcome {margin-bottom:15px}
.welcome .primary {padding:0 12px;font-size:13px}
h3 {overflow-wrap:anywhere}
.welcome,.tools,.row,.hint { display:flex; align-items:center; gap:11px; }
.welcome { padding:14px; border-radius:13px; background:linear-gradient(110deg,#8297ff1c,#58f5d409); border:1px solid #c9d6ff17; }
.symbol { width:42px; height:42px; display:grid; place-items:center; background:#889aff20; border-radius:12px;color:var(--accent);flex-shrink:0; }
.grow { min-width:0; flex:1; }
h3 { font-size:16px; line-height:1.35; font-weight:570; margin:0; }
span,small { display:block; color:#a9b6d2; font-size:12px; margin-top:3px; }
p { font-size:13px; line-height:1.55; margin:16px 0; color:#b6bfd6; }
strong,.open { color:#eef2ff; font-size:14px; font-weight:520; text-align:left; }
.hint { font-size:12px; align-items:flex-start; margin:13px 0 0; }
.hint svg { flex:none; color:#77dccc; margin-top:2px; }
.tools { margin-top:17px; }
.all { margin-top:9px; }
.versions { display:grid; gap:14px; margin-top:15px; }
.versions pre { padding:12px; white-space:pre-wrap; overflow:auto; max-height:20vh; user-select:text; background:#0003; border-radius:9px; font-size:12px; line-height:1.5; }
.warning button { display:block; text-align:left; }
.tools button { flex:1; font-size:13px; padding:0 8px; height:36px; }
.cap { font-size:11px; text-transform:uppercase; letter-spacing:1.4px; color:#99a6c6; margin:23px 0 6px; }
.row { padding:12px 0; border-top:1px solid #bbcaff17; gap:6px; }
.live { color:#78d6bf; }
.link,.disconnect,.open { gap:5px; padding:3px; }
.link,.disconnect { color:var(--accent); font-size:13px; }
.disconnect {margin-top:16px;color:#b3bfd5;}
.link:hover,.disconnect:hover,.open:hover {color:white;}
.warning,.problem { margin:8px 0; color:#ffc397; font-size:12px; }
.problem { color:#ffadb8; }
.spin { animation: spin 1.2s linear infinite; }
@keyframes spin {to {transform:rotate(360deg)}}
</style>
