import { fullTime } from './reminders'
import { computed, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export const palettes = [
  { label: 'Aurora', shift: 0, accent: '#a9b7ff' },
  { label: 'Lagoon', shift: -57, accent: '#71e2df' },
  { label: 'Orchid', shift: 53, accent: '#d1aeff' },
  { label: 'Sunset', shift: 133, accent: '#ffb39e' },
  { label: 'Crimson', shift: 151, accent: '#ff747f' },
  { label: 'Forest', shift: -100, accent: '#79e3a2' },
]
export type Target = { id: string; title: string }
export type Preference = Target & {
  workspace: string; colour: string | null; pin: number | null; remindAt: number | null; reminder: string
}
export type Edit = { kind: 'pin'; pinned: boolean } | { kind: 'move'; target: string; after: boolean }
  | { kind: 'colour'; colour: string | null } | { kind: 'reminder'; at: number | null; note: string; expectedAt: number | null; expectedNote: string }

export const settings = shallowRef<Record<string, Preference>>({})
export const clock = ref(Date.now())
export const due = computed(() => Object.values(settings.value)
  .filter(item => item.remindAt && item.remindAt <= clock.value).sort((a,b) => a.remindAt! - b.remindAt!))
export const base = ref(localStorage.getItem('palette') ?? 'Aurora')
export function theme(id?: string) {
  const name = id && settings.value[id]?.colour || base.value
  return palettes.find(p => p.label === name) ?? palettes[0]!
}
export function colours(id?: string) {
  const selected = theme(id)
  return { '--shift': selected.shift + 'deg', '--accent': selected.accent }
}
export const pinned = (id: string) => settings.value[id]?.pin != null
export function reminderTime(id: string) {
  const time = settings.value[id]?.remindAt
  return time ? fullTime(time) : ''
}
let revision = 0
async function sync(cmd: string, args?: Record<string, unknown>) {
  const seq = ++revision
  const rows = await invoke<Preference[]>(cmd, args).catch(async error => {
    if (error?.code === 'reminder_changed') await refreshSettings()
    throw error
  })
  if (seq !== revision) return
  settings.value = Object.fromEntries(rows.map(row => [row.id, row]))
  clock.value = Date.now()
}
export const refreshSettings = () => sync('read_preferences')
export const setPreference = (workspace: string, id: string, edit: Edit) =>
  sync('edit_preference', { workspace, id, edit })
