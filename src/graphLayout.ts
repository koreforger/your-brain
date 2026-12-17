import { Graph, layout, type Point } from '@dagrejs/dagre'
import { MarkerType, type Node, type Edge } from '@xyflow/vue'
import { duplicateTitles, neighborhood } from './dependencies'
import type { Relationships, Topic } from './relationships'

const width = 204
const height = 86
export type ThoughtNode = Node<{ item: Topic; focus: boolean; duplicate: boolean }, 'thought'>
export type DependencyEdge = Edge<{ path: string }, 'requires'>

// Follow Dagre's intermediate ranks for long edges instead of drawing across a node.
function route(from: Point, to: Point, bends: Point[]) {
  const a = { x: from.x, y: from.y + height / 2 }
  const b = { x: to.x, y: to.y - height / 2 - 4 }
  const mid = (a.y + b.y) / 2
  if (bends.length <= 1) return `M${a.x},${a.y} C${a.x},${mid} ${b.x},${mid} ${b.x},${b.y}`
  const points = [{ x: a.x, y: a.y + 22 }, ...bends, { x: b.x, y: b.y - 22 }, b]
  let path = `M${a.x},${a.y}`
  for (let i = 1; i < points.length; i++) {
    const p = points[i - 1]!, q = points[i]!
    path += ` Q${p.x},${p.y} ${(p.x+q.x)/2},${(p.y+q.y)/2}`
  }
  return path + ` L${b.x},${b.y}`
}

export function arrange(data: Relationships, focus: string, showCompleted: boolean) {
  const { nodes: topics, edges: links, more } = neighborhood(data, focus, showCompleted)
  const repeated = duplicateTitles(data.thoughts)
  const graph = new Graph().setGraph({ rankdir: 'TB', nodesep: 28, ranksep: 72 })
  for (const t of topics) graph.setNode(t.id, { width, height })
  for (const e of links) graph.setEdge(e.source, e.target, {})
  layout(graph)
  const nodes: ThoughtNode[] = topics.map(item => {
    const { x, y } = graph.node(item.id)
    return {
      id: item.id, type: 'thought', width, height,
      position: { x: x - width / 2, y: y - height / 2 },
      data: { item, focus: item.id === focus, duplicate: repeated.has(item.title) },
    }
  })
  const edges: DependencyEdge[] = links.map(({ source, target }) => {
    const primary = source === focus || target === focus
    const color = primary ? 'var(--accent)' : '#7180a6'
    const path = route(graph.node(source), graph.node(target), graph.edge(source, target).points.slice(1, -1))
    return {
      id: source + ':' + target, type: 'requires', source, target,
      data: { path }, style: { stroke: color, strokeWidth: primary ? 2 : 1.6 },
      markerEnd: { type: MarkerType.ArrowClosed, color, width: 12, height: 12 },
    }
  })
  return { nodes, edges, more }
}
