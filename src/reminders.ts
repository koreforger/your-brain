const minute = 60_000
export const day = 24 * 60 * minute
export const shortcuts = [
  { id: 'soon', label: 'In 10 min' },
  { id: 'hour', label: 'In 1 hour' },
  { id: 'tomorrow', label: 'Tomorrow' },
  { id: 'week', label: 'Next week' },
] as const
export type Preset = typeof shortcuts[number]['id']

// Calendar shortcuts follow local dates even across a daylight-saving change.
export function presetTime(preset: Preset, now: number) {
  if (preset === 'soon' || preset === 'hour') return now + (preset === 'soon' ? 10 : 60) * minute
  const date = new Date(now)
  date.setDate(date.getDate() + (preset === 'tomorrow' ? 1 : 7))
  return date.setHours(9, 0, 0, 0)
}

const pad = (n: number) => String(n).padStart(2, '0')
export function localFields(ms: number) {
  const d = new Date(ms)
  return {
    date: [String(d.getFullYear()).padStart(4,'0'), pad(d.getMonth()+1), pad(d.getDate())].join('-'),
    time: pad(d.getHours()) + ':' + pad(d.getMinutes()),
  }
}
export function parseLocal(date: string, time: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || !/^\d{2}:\d{2}$/.test(time)) return NaN
  const ms = new Date(date + 'T' + time).getTime()
  if (!Number.isFinite(ms)) return NaN
  const check = localFields(ms)
  return check.date === date && check.time === time ? ms : NaN
}

export function remaining(at: number, now: number) {
  return Math.min(1, Math.max(0, (at - now) / day))
}
export function shortTime(at: number, now: number) {
  if (at <= now) return 'Reminder now'
  const d = new Date(at)
  const today = new Date(now)
  const time = localFields(at).time
  if (d.toDateString() === today.toDateString()) return 'Today ' + time
  const sameYear = today.getFullYear() === d.getFullYear()
  today.setDate(today.getDate()+1)
  if (d.toDateString() === today.toDateString()) return 'Tomorrow ' + time
  return d.toLocaleDateString(undefined, {day:'numeric',month:'short',year:sameYear ? undefined : 'numeric'}) + ' · ' + time
}
export function fullTime(at: number) {
  const date = new Date(at)
  return date.toLocaleDateString(undefined, {weekday:'short',day:'numeric',month:'short',year:'numeric'}) + ' · ' + localFields(at).time
}
