import { test } from 'node:test'
import assert from 'node:assert/strict'
import { canApplyRewrite, aiModels } from '../src/ai.ts'

test('a reviewed rewrite cannot overwrite newer local edits', () => {
  const original = '# Plan\nBudget: €42\n'
  const proposed = '# Project Plan\n\nThe budget is €42.\n'
  assert.equal(canApplyRewrite(original, original, proposed), true)
  assert.equal(canApplyRewrite('# Plan\nBudget: €43\n', original, proposed), false)
  assert.equal(canApplyRewrite(proposed, original, proposed), true)
})

test('model selection contains only the two requested free Gemma variants', () => {
  assert.deepEqual(aiModels.map(m => m.id), ['google/gemma-4-31b-it:free', 'google/gemma-4-26b-a4b-it:free'])
})

test('Windows line endings do not falsely mark the editor as changed', () => {
  assert.equal(canApplyRewrite('# Plan\n\nBudget: €42\n', '# Plan\r\n\r\nBudget: €42\r\n', '# Proposal\n'), true)
  assert.equal(canApplyRewrite('# Plan\n\nBudget: €43\n', '# Plan\r\n\r\nBudget: €42\r\n', '# Proposal\n'), false)
})
