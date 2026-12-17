import { test } from 'node:test'
import assert from 'node:assert/strict'
import { initialFilter, matchesStatus, statuses } from '../src/status.ts'

test('open includes ideas, in-progress and paused work, and all includes done', () => {
  const all = Object.keys(statuses)
  assert.deepEqual(all.filter(s => matchesStatus(s,'OPEN')),['IDEA','IN_PROGRESS','ON_HOLD'])
  assert.deepEqual(all.filter(s => matchesStatus(s,'ALL')),all)
  for (const filter of all) assert.deepEqual(all.filter(s => matchesStatus(s,filter)),[filter])
})
test('status selection persists and inherits the former show completed setting', () => {
  assert.equal(initialFilter(null,true),'ALL')
  assert.equal(initialFilter(null,false),'OPEN')
  assert.equal(initialFilter('ON_HOLD',true),'ON_HOLD')
  assert.equal(initialFilter('bad',false),'OPEN')
})
