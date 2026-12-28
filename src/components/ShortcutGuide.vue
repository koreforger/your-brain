<script setup lang="ts">
import { computed,ref } from 'vue'
const groups = {
  Thoughts: [
    ['New thought','CTRL+N'],['Switch thought','CTRL+K'],['Search','CTRL+F'],['Select thought','↑ / ↓'],['Open selected thought','Enter'],
    ['Pin or unpin','CTRL+T+P'],['Move a pinned thought','CTRL+↑ / ↓'],['Change status','CTRL+T+S'],['Set or edit reminder','CTRL+T+M'],
    ['Focus a due reminder','CTRL+SHIFT+M'],['Edit details','F2'],['Delete thought','CTRL+SHIFT+Del'],['Export thought','CTRL+SHIFT+E'],['Move thought into another','CTRL+T+↓']
  ],
  Editor: [
    ['Return to workspace','CTRL+Backspace'],['Save all open documents','CTRL+S'],['Find and replace','CTRL+F'],['Next / previous match','F3 / SHIFT+F3'],
    ['Insert date','CTRL+D+D'],['Insert timestamp','CTRL+D+T'],['Edit / preview','CTRL+SHIFT+P'],['New document','CTRL+N / CTRL+SHIFT+D'],
    ['Switch document','CTRL+O'],['Open beside','CTRL+SHIFT+B'],['Close panel','CTRL+W'],['Focus panel','CTRL+ALT+1–4'],['Next panel','CTRL+Tab'],
    ['Previous panel','CTRL+SHIFT+Tab'],['Maximise / restore','F11'],['Rename document','F2'],['Delete document','CTRL+SHIFT+Del'],['Relevant thoughts','CTRL+SHIFT+L'],['Document to new thought','CTRL+T+↑'],['Close focused document, then thought','ALT+F4']
  ],
  App: [
    ['Daily checklist','CTRL+ALT+P'],['Switch workspace by number','CTRL+1–9'],['Workspaces','CTRL+SHIFT+K'],['New workspace','CTRL+SHIFT+N'],['Rename in Workspaces','F2'],['Delete in Workspaces','Delete'],
    ['Settings','CTRL+,'],['Appearance','CTRL+SHIFT+A'],['Sync current workspace','CTRL+SHIFT+Y'],['Bring app forward','CTRL+ALT+Z'],
    ['Actions menu','SHIFT+F10'],['Keyboard shortcuts','F1'],['Close dialog','Esc']
  ]
} as const
const props=defineProps<{editor:boolean}>()
const section=ref<keyof typeof groups>(props.editor?'Editor':'Thoughts')
const query=ref('')
const entries=computed(()=>Object.entries(groups).flatMap(([group,bindings])=>
  bindings.filter(([label,key])=>query.value.trim()?(label+' '+key).toLowerCase().includes(query.value.toLowerCase().trim()):section.value===group)
    .map(([label,key])=>({group,label,key}))))
</script>
<template>
  <input autofocus type="search" v-model="query" placeholder="Find an action or key" aria-label="Find a shortcut" />
  <nav>
    <button v-for="(_,group) in groups" :key="group" :aria-pressed="!query && section===group" @click="query='';section=group">{{group}}</button>
  </nav>
  <section tabindex="0">
    <div v-for="entry in entries" :key="entry.group+entry.label" class="shortcut"><span>{{ entry.label }}</span><kbd>{{ entry.key }}</kbd></div>
    <p v-if="!entries.length">No matching shortcuts</p>
  </section>
  <p>For CTRL+T+P, hold Ctrl and press T, then P.</p>
</template>
<style scoped>
nav {display:flex;gap:5px;margin:14px 0 6px}
nav button {flex:1;padding:9px 0;font-size:13px;color:#a6b0cf}
button[aria-pressed=true] {background:#a9b7ff1a;color:var(--accent)}
section {overflow:auto;max-height:42vh}
.shortcut {font-size:13px;gap:6px;border-bottom:1px solid #ffffff0d;padding:9px 3px}
kbd {white-space:nowrap;font-size:11px}
p {font-size:12px;color:#aeb8d3;margin:16px 0 0}
</style>
