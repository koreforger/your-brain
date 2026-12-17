import { test } from 'node:test'
import assert from 'node:assert/strict'
import { cycleTargets, neighborhood } from '../src/dependencies.ts'

function fixture(edges, completed = []) {
  const thoughts = [...new Set(edges.flat())].map(id => ({ id, title: id, done: completed.includes(id) }))
  return { thoughts, dependencies: edges.map(([source, target]) => ({ source, target })), relevants: [] }
}
const ids = result => result.nodes.map(n => n.id).sort()

test('completed bridges stay visible in both directions, completed leaves are optional', () => {
  const data = fixture([['a','b'],['b','c'],['c','d'],['b','e']], ['b','c','e'])
  for (const focus of ['a','d']) {
    assert.deepEqual(ids(neighborhood(data, focus, false)), ['a','b','c','d'])
  }
  assert.deepEqual(ids(neighborhood(data, 'a', true)), ['a','b','c','d','e'])
  assert.deepEqual([...cycleTargets(data.dependencies, 'd')].sort(), ['a','b','c','d'])
})

test('background links and unrelated branches cannot leak into the graph', () => {
  const data = fixture([['a','b'],['b','c'],['x','c'],['q','r'],['c','d']])
  data.relevants.push({ source:'a', target:'q' }, { source:'q', target:'a' })
  const graph = neighborhood(data, 'a', true)
  assert.deepEqual(ids(graph), ['a','b','c'])
  assert.equal(graph.edges.length, 2)
  assert.equal(graph.more, true)
  assert.deepEqual(ids(neighborhood(data, 'b', true)), ['a','b','c','d'])
})

test('fan-out is bounded while cycle detection still covers the entire workspace', () => {
  const data = fixture(Array.from({length: 1000}, (_,i) => ['root', String(i)]))
  const graph = neighborhood(data, 'root', false)
  assert.equal(graph.nodes.length, 13)
  assert.equal(graph.edges.length, 12)
  assert.equal(graph.more, true)
  assert.ok(cycleTargets(data.dependencies, '999').has('root'))
})
