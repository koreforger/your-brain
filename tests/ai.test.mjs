import { test } from 'node:test'
import assert from 'node:assert/strict'
import { canApplyRewrite, aiModels, defaultModels, tryModelsInOrder } from '../src/ai.ts'

test('a reviewed rewrite cannot overwrite newer local edits', () => {
  const original = '# Plan\nBudget: €42\n'
  const proposed = '# Project Plan\n\nThe budget is €42.\n'
  assert.equal(canApplyRewrite(original, original, proposed), true)
  assert.equal(canApplyRewrite('# Plan\nBudget: €43\n', original, proposed), false)
  assert.equal(canApplyRewrite(proposed, original, proposed), true)
})

test('five default models include the two Gemmas, NVIDIA, GLM and the free router', () => {
  assert.deepEqual(aiModels.map(m => m.id), ['nvidia/nemotron-3.5-lightning:free','openrouter/free','z-ai/glm-5.3:free','google/gemma-4-31b-it:free','google/gemma-4-26b-a4b-it:free'])
  assert.ok(defaultModels().every(m=>m.enabled && !m.allowPaid))
})

test('fallback is sequential, skips disabled models and stops at the first complete answer', async()=>{
  const models=defaultModels(),calls=[],attempts=[];models[1].enabled=false
  let inFlight=0
  const draft=await tryModelsInOrder({models,original:'Original',cancelled:()=>false,update:a=>attempts.push(a),request:async id=>{
    assert.equal(inFlight++,0);calls.push(id);await new Promise(r=>setTimeout(r,2));inFlight--
    if(calls.length===1)throw new Error('Shared provider 429')
    return {markdown:'Complete proposal',model:id}
  }})
  assert.deepEqual(calls,[models[0].id,models[2].id]);assert.equal(draft.markdown,'Complete proposal')
  assert.deepEqual(attempts.map(a=>a.status),['trying','failed','trying','answered'])
})
test('empty and unchanged answers fall through and exhaustion records every failure',async()=>{
  const models=defaultModels().slice(0,3),calls=[],attempts=[]
  const draft=await tryModelsInOrder({models,original:'Original\r\n',cancelled:()=>false,update:a=>attempts.push(a),request:async id=>{
    calls.push(id);if(calls.length===3)throw new Error('Provider unavailable')
    return {markdown:calls.length===1?' ':'Original\n',model:id}
  }})
  assert.equal(draft,null);assert.equal(calls.length,3);assert.equal(attempts.filter(a=>a.status==='failed').length,3)
})
test('closing during an in-flight model prevents every subsequent attempt',async()=>{
  let cancelled=false;const calls=[]
  const result=await tryModelsInOrder({models:defaultModels(),original:'Original',cancelled:()=>cancelled,update:()=>{},request:async id=>{calls.push(id);cancelled=true;throw new Error('Late response')}})
  assert.equal(result,null);assert.equal(calls.length,1)
})

test('Windows line endings do not falsely mark the editor as changed', () => {
  assert.equal(canApplyRewrite('# Plan\n\nBudget: €42\n', '# Plan\r\n\r\nBudget: €42\r\n', '# Proposal\n'), true)
  assert.equal(canApplyRewrite('# Plan\n\nBudget: €43\n', '# Plan\r\n\r\nBudget: €42\r\n', '# Proposal\n'), false)
})
