<script setup lang="ts">
import {computed,ref} from 'vue'
import {defaultModels,modelLabel,type ModelConfig,type AiModelInfo} from '../ai'
const props=defineProps<{modelValue:ModelConfig[];catalog:AiModelInfo[];disabled?:boolean;loading?:boolean;problem?:string}>()
const emit=defineEmits<{'update:modelValue':[models:ModelConfig[]];refresh:[]}>()
const query=ref('')
const showPaid=ref(false)
const approvePaid=ref(false)
const selected=ref('')
const existing=computed(()=>new Set(props.modelValue.map(m=>m.id)))
const matches=computed(()=>props.catalog.filter(m=>!existing.value.has(m.id) && (showPaid.value || m.free) && (m.id+' '+m.name).toLowerCase().includes(query.value.trim().toLowerCase())).slice(0,20))
const candidate=computed(()=>props.catalog.find(m=>m.id===selected.value))
function change(index:number,patch:Partial<ModelConfig>){emit('update:modelValue',props.modelValue.map((m,i)=>i===index?{...m,...patch}:m))}
function move(index:number,by:number){const next=props.modelValue.map(m=>({...m}));const [m]=next.splice(index,1);if(m)next.splice(index+by,0,m);emit('update:modelValue',next)}
function add(){
  const item=candidate.value
  if(!item || existing.value.has(item.id) || props.modelValue.length>=20 || (!item.free && !approvePaid.value))return
  emit('update:modelValue',[...props.modelValue,{id:item.id,enabled:true,allowPaid:!item.free&&approvePaid.value}]);selected.value='';query.value='';approvePaid.value=false
}
const info=(id:string)=>props.catalog.find(m=>m.id===id)
const price=(value:string)=>(Number(value)*1_000_000).toLocaleString(undefined,{maximumFractionDigits:4})
</script>
<template>
  <section class="model-order" aria-label="Model fallback order">
    <p>Enabled models are tried once each, from top to bottom. The first complete rewrite stops the sequence.</p>
    <p v-if="modelValue.some(m=>m.enabled && m.allowPaid)">Each attempted paid model may incur charges, even if you do not accept its rewrite.</p>
    <ol>
      <li v-for="(model,index) in modelValue" :key="model.id">
        <label class="enabled"><input type="checkbox" :checked="model.enabled" :disabled="disabled" :aria-label="'Enable '+modelLabel(model.id)" @change="change(index,{enabled:($event.target as HTMLInputElement).checked})"/><span>{{info(model.id)?.name ?? modelLabel(model.id)}}<small>{{model.id}}</small></span></label>
        <div class="row-actions"><button type="button" :disabled="disabled || index===0" :aria-label="'Move '+modelLabel(model.id)+' up'" @click="move(index,-1)">↑</button><button type="button" :disabled="disabled || index===modelValue.length-1" :aria-label="'Move '+modelLabel(model.id)+' down'" @click="move(index,1)">↓</button><button type="button" :disabled="disabled" :aria-label="'Remove '+modelLabel(model.id)" @click="emit('update:modelValue',modelValue.filter((_,i)=>i!==index))">×</button></div>
        <label v-if="model.allowPaid || info(model.id)?.free===false" class="paid"><input type="checkbox" :checked="model.allowPaid" :disabled="disabled" @change="change(index,{allowPaid:($event.target as HTMLInputElement).checked})"/>Allow charges for this model</label>
      </li>
    </ol>
    <button type="button" class="text-button" :disabled="disabled" @click="emit('update:modelValue',defaultModels())">Restore five default models</button>
    <details class="add-model">
      <summary>Add an OpenRouter model</summary>
      <p>Search the live text-model catalog by name or paste its exact model ID.</p>
      <input v-model="query" aria-label="Find an OpenRouter model" placeholder="provider/model:free" :disabled="disabled" @input="selected='';approvePaid=false"/>
      <label class="paid"><input v-model="showPaid" type="checkbox" :disabled="disabled" @change="selected='';approvePaid=false"/>Include paid models in search</label>
      <button type="button" class="text-button" :disabled="disabled || loading" @click="emit('refresh')">{{loading?'Loading catalog…':'Refresh model catalog'}}</button>
      <p v-if="problem" role="alert" class="problem">{{problem}}</p>
      <div class="catalog" aria-label="Available models"><button v-for="item in matches" :key="item.id" type="button" :class="{chosen:selected===item.id}" :disabled="disabled" @click="selected=item.id;approvePaid=false"><strong>{{item.name}}</strong><small>{{item.id}} · {{item.free?'Free':'Paid'}}</small></button></div>
      <p v-if="!loading && !matches.length">No matching models. Refresh the catalog, change the search, or check whether the model is already in your list.</p>
      <template v-if="candidate">
        <p v-if="!candidate.free">Catalog price per million tokens: ${{price(candidate.promptPrice)}} input / ${{price(candidate.completionPrice)}} output.<span v-if="Number(candidate.requestPrice)>0"> Plus ${{candidate.requestPrice}} per request.</span> Prices can change.</p>
        <label v-if="!candidate.free" class="paid"><input v-model="approvePaid" type="checkbox" :disabled="disabled"/>I allow OpenRouter charges for this model</label>
        <button type="button" class="secondary" :disabled="disabled || modelValue.length>=20 || (!candidate.free && !approvePaid)" @click="add">Add {{candidate.free?'free':'paid'}} model</button>
      </template>
      <p v-if="modelValue.length>=20">The list supports up to twenty models.</p>
    </details>
    <p v-if="!modelValue.some(m=>m.enabled)" class="problem">Enable at least one model before saving.</p>
  </section>
</template>
<style scoped>
p,small,.paid{font-size:12px;line-height:1.5;color:#aebbd5}p{margin:8px 0}ol{list-style:none;padding:0;margin:8px 0}li{display:flex;flex-wrap:wrap;align-items:center;gap:8px;border:1px solid #ffffff20;border-radius:8px;padding:9px;margin:5px 0}.enabled{display:flex;align-items:center;gap:8px;flex:1;min-width:0;font-size:12px;margin:0}.enabled span{min-width:0;overflow-wrap:anywhere}small{display:block;color:#8796b7;font-size:10px}.row-actions{display:flex;gap:4px}.row-actions button{padding:5px 8px;font-size:15px;color:var(--accent)}input[type=checkbox]{width:15px;height:15px;flex:none;margin:0;accent-color:var(--accent)}.paid{display:flex;align-items:center;gap:7px;flex-basis:100%;margin:8px 0}.text-button,summary{color:var(--accent);font-size:12px;cursor:pointer}.text-button{padding:5px 0}.add-model{border-top:1px solid #ffffff20;margin-top:10px;padding-top:10px}.catalog{max-height:180px;overflow:auto;scrollbar-width:thin}.catalog button{display:block;text-align:left;width:100%;padding:8px;border-radius:6px}.catalog button.chosen{background:#a6b7ff20}.catalog strong{font-size:12px;font-weight:500}.problem{color:#ffb3b7}
</style>
