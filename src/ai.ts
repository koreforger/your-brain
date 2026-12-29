export const aiModels = [
  { id: 'nvidia/nemotron-3.5-lightning:free', label: 'NVIDIA Nemotron 3.5 Lightning · free' },
  { id: 'openrouter/free', label: 'OpenRouter Free Router' },
  { id: 'z-ai/glm-5.3:free', label: 'Z.ai GLM 5.3 · free' },
  { id: 'google/gemma-4-31b-it:free', label: 'Gemma 4 31B · free' },
  { id: 'google/gemma-4-26b-a4b-it:free', label: 'Gemma 4 26B A4B · free' },
] as const
export interface ModelConfig { id: string; enabled: boolean; allowPaid: boolean }
export interface AiModelInfo { id:string; name:string; free:boolean; promptPrice:string; completionPrice:string; requestPrice?:string; reasoningRequired:boolean; supportsReasoning:boolean; supportsTemperature:boolean; maxOutput:number }
export const defaultModels = ():ModelConfig[] => aiModels.map(m=>({id:m.id,enabled:true,allowPaid:false}))
export const modelLabel = (id:string) => aiModels.find(m=>m.id===id)?.label ?? id

export interface AiSettings {
  models: ModelConfig[]
  prompt: string
  defaultPrompt: string
  hasKey: boolean
  sharedKey?: boolean
}
export interface PreparedRewrite {
  token: string
  title: string
  owner: string
  original: string
  contextTitles: string[]
  settings: AiSettings
}
export interface RewriteDraft { markdown: string; model: string; requestedModel?:string }
export interface ModelAttempt { model:string; status:'trying'|'failed'|'answered'; message:string }
export async function tryModelsInOrder(options:{
  models:ModelConfig[]; original:string; request:(id:string)=>Promise<RewriteDraft>;
  cancelled:()=>boolean; update:(attempt:ModelAttempt)=>void;
}):Promise<RewriteDraft|null>{
  const seen=new Set<string>()
  for(const model of options.models){
    if(!model.enabled || seen.has(model.id))continue
    seen.add(model.id)
    if(options.cancelled())return null
    options.update({model:model.id,status:'trying',message:''})
    try{
      const draft=await options.request(model.id)
      if(options.cancelled())return null
      if(!draft.markdown?.trim())throw new Error('The model returned an empty answer.')
      if(draft.markdown.replace(/\r\n?/g,'\n')===options.original.replace(/\r\n?/g,'\n'))throw new Error('The model returned the original document unchanged.')
      options.update({model:model.id,status:'answered',message:draft.model===model.id?'Complete rewrite received.':'Answered by '+draft.model})
      return draft
    }catch(e){
      if(options.cancelled())return null
      const message=e && typeof e==='object' && 'message' in e ? String(e.message) : String(e)
      options.update({model:model.id,status:'failed',message})
    }
  }
  return null
}

// A retry after a failed save may already have the proposed text in the editor.
export function canApplyRewrite(current: string, original: string, proposed: string) {
  const lines = (value: string) => value.replace(/\r\n?/g, '\n')
  return lines(current) === lines(original) || lines(current) === lines(proposed)
}
