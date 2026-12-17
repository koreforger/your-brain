import type { Status } from './status'
import { invoke } from '@tauri-apps/api/core'

export interface Topic { id: string; title: string; done: boolean; status: Status }
export interface Link { source: string; target: string }
export interface Relevant extends Link { reason: string | null }
export interface Relationships {
  thoughts: Topic[]
  dependencies: Link[]
  relevants: Relevant[]
}
export type Change =
  | { action: 'addDependency' | 'removeDependency' | 'removeRelevant' }
  | { action: 'setRelevant'; reason: string }

export function loadRelationships(workspace: string) {
  return invoke<Relationships>('load_relationships', { workspace })
}
export function changeRelationship(workspace: string, link: Link, change: Change) {
  return invoke<Relationships>('change_relationship', { workspace, ...link, change })
}
