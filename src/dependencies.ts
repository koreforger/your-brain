import type { Link, Relationships, Topic } from './relationships'

type Neighbors = Map<string, string[]>

function adjacency(edges: Link[], reverse: boolean) {
  const map: Neighbors = new Map()
  for (const { source, target } of edges) {
    const [a, b] = reverse ? [target, source] as const : [source, target] as const
    const next = map.get(a)
    if (next) next.push(b)
    else map.set(a, [b])
  }
  return map
}

function reachable(roots: string[], next: Neighbors, allowed?: Set<string>) {
  const seen = new Set(roots)
  for (const id of seen) {
    for (const other of next.get(id) ?? []) {
      if (!allowed || allowed.has(other)) seen.add(other)
    }
  }
  return seen
}

// Adding X -> Y is invalid precisely when Y already reaches X, or X === Y.
export function cycleTargets(edges: Link[], source: string) {
  return reachable([source], adjacency(edges, true))
}

export function duplicateTitles(nodes: Topic[]) {
  const seen = new Set<string>()
  const repeated = new Set<string>()
  for (const { title } of nodes) {
    if (seen.has(title)) repeated.add(title)
    seen.add(title)
  }
  return repeated
}

// Start at the focus and walk towards both prerequisites and dependents.
// Backtrack from visible endpoints to keep every completed bridge on those paths.
export function neighborhood(data: Relationships, focus: string, completed: boolean) {
  const byId = new Map(data.thoughts.map(item => [item.id, item]))
  const outgoing = adjacency(data.dependencies, false)
  const incoming = adjacency(data.dependencies, true)
  const included = new Set([focus])
  let more = false

  function walk(next: Neighbors, previous: Neighbors) {
    const all = reachable([focus], next)
    const active = [...all].filter(id => !byId.get(id)?.done)
    const keep = completed ? all : reachable(active, previous, all)
    const visited = new Set([focus])
    const queue = [{ id: focus, depth: 0 }]
    for (const { id, depth } of queue) {
      for (const other of next.get(id) ?? []) {
        if (!keep.has(other) || visited.has(other)) continue
        visited.add(other)
        // Completed bridges don't consume either of the two visible hops.
        if (depth >= 2 || visited.size > 13) {
          more = true
          continue
        }
        included.add(other)
        queue.push({ id: other, depth: depth + (byId.get(other)?.done ? 0 : 1) })
      }
    }
  }
  walk(outgoing, incoming)
  walk(incoming, outgoing)
  const nodes = data.thoughts.filter(t => included.has(t.id))
  const edges = data.dependencies.filter(e => included.has(e.source) && included.has(e.target))
  return { nodes, edges, more }
}
