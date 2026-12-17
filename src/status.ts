export const statuses = {
  IDEA: { label: 'Idea', colour: '#c4a8ff' },
  IN_PROGRESS: { label: 'In progress', colour: '#86beff' },
  ON_HOLD: { label: 'On hold', colour: '#f1bd79' },
  DONE: { label: 'Done', colour: '#73d9bb' },
} as const

export type Status = keyof typeof statuses
export const filters = { OPEN: 'Open', ALL: 'All statuses', ...Object.fromEntries(
  Object.entries(statuses).map(([key, value]) => [key, value.label])
)} as Record<'OPEN' | 'ALL' | Status, string>
export type StatusFilter = keyof typeof filters
export function initialFilter(stored: string | null, showCompleted: boolean): StatusFilter {
  return stored && Object.hasOwn(filters, stored) ? stored as StatusFilter : showCompleted ? 'ALL' : 'OPEN'
}
export function matchesStatus(status:Status, filter:StatusFilter) {
  return filter === 'ALL' || (filter === 'OPEN' ? status !== 'DONE' : status === filter)
}
