import { computed, ref, shallowRef, watch } from 'vue'
import type { Status } from './status'
import { invoke } from '@tauri-apps/api/core'

export interface Thought {
  id: string
  title: string
  description: string
  flags: string[]
  status: Status
  opened: number
  excerpt: string
  document: string
}
interface Results { items: Thought[]; flags: string[] }

export function message(error: unknown) {
  return error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error)
}

export function useThoughts(workspace: string, includeDone: boolean) {
  const query = ref('')
  const completed = ref(includeDone)
  const results = shallowRef<Results>({ items: [], flags: [] })
  const loading = ref(true)
  const problem = ref('')
  const refresh = ref(0)
  const duplicates = computed(() => {
    const seen = new Set<string>()
    const repeated = new Set<string>()
    for (const item of results.value.items) {
      if (seen.has(item.title)) repeated.add(item.title)
      seen.add(item.title)
    }
    return repeated
  })

  // Discard late replies when the user types again or leaves the screen.
  watch([query, completed, refresh], ([text, showCompleted], _, invalidate) => {
    loading.value = true
    problem.value = ''
    let stale = false
    const timer = window.setTimeout(async () => {
      try {
        const data = await invoke<Results>('list_thoughts', { workspace, query: text, showCompleted })
        if (!stale) results.value = data
      } catch (e) {
        if (!stale) problem.value = message(e)
      } finally {
        if (!stale) loading.value = false
      }
    }, text ? 45 : 0)
    invalidate(() => { stale = true; clearTimeout(timer) })
  }, { immediate: true })
  return { query, completed, results, loading, problem, duplicates, reload: () => refresh.value++ }
}

export async function updateThought(workspace: string, { id, title, description, status, flags }: Thought) {
  await invoke('update_thought', { workspace, edit: { id, title, description, status, flags } })
}

export function flagHue(name: string) {
  let n = 0
  for (const c of name) n = (31 * n + c.charCodeAt(0)) % 360
  return n
}

// Render the first screen immediately, then extend the list as it is explored.
export function useRows<T>(items: Readonly<{ value: T[] }>) {
  const limit = ref(50)
  const rows = computed(() => items.value.slice(0, limit.value))
  function reveal(index: number) {
    if (index >= limit.value) limit.value = index + 50
  }
  function more(event: Event) {
    const el = event.currentTarget as HTMLElement
    if (el.scrollHeight - el.scrollTop - el.clientHeight < 360 && limit.value < items.value.length) {
      limit.value += 50
    }
  }
  return { rows, more, reveal, reset: () => { limit.value = 50 } }
}
