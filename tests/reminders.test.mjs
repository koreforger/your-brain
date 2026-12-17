import { test } from 'node:test'
import assert from 'node:assert/strict'
import { day, localFields, parseLocal, presetTime, remaining, shortTime } from '../src/reminders.ts'

test('ten minutes and an hour preserve the full interval across midnight', () => {
  const now = new Date(2026,11,31,23,55,49,345).getTime()
  assert.equal(presetTime('soon', now) - now, 600000)
  assert.equal(presetTime('hour', now) - now, 3600000)
  assert.equal(shortTime(presetTime('soon', now), now), 'Tomorrow 00:05')
})

test('calendar shortcuts select 09:00 local time across year and month boundaries', () => {
  const now = new Date(2026,11,31,21,11).getTime()
  assert.deepEqual(localFields(presetTime('tomorrow',now)), { date:'2027-01-01', time:'09:00' })
  assert.deepEqual(localFields(presetTime('week',now)), { date:'2027-01-07', time:'09:00' })
})

test('calendar parsing rejects invalid dates and times without rolling them forward', () => {
  const fields = { date:'2028-02-29', time:'23:58' }
  assert.deepEqual(localFields(parseLocal(fields.date, fields.time)), fields)
  for (const [date,time] of [['', '09:00'], ['2027-02-29','08:01'], ['2027-06-04','24:00'], ['2027-06-04','']]) {
    assert.ok(Number.isNaN(parseLocal(date,time)))
  }
})

test('the ring counts down the last day and stops at zero', () => {
  const at = 2 * day
  assert.equal(remaining(at,0),1)
  assert.equal(remaining(at,day * 1.5),0.5)
  assert.equal(remaining(at,day * 3),0)
  assert.equal(shortTime(at,at),'Reminder now')
})
