import { computed, ref, shallowRef } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface EditorNote {
  thoughtId: string
  ownerId: string
  mode: 'raw' | 'preview'
  previewTop: number
  previewLeft: number
  title: string
  documentId: string
  documentTitle: string
  markdown: string
  revision: number
  cursor: number
  anchor: number
  scrollTop: number
  scrollLeft: number
  scrollFrom: number
  scrollOffset: number
}


export interface EditorSession {
  thoughtId: string
  title: string
  panels: EditorNote[]
  splitX: number
  splitY: number
}

export type PanelChange =
  | { action: 'create' | 'rename'; title: string }
  | { action: 'show' | 'delete'; id: string }
  | { action: 'close' | 'dismiss' }

interface WorkspaceState {
  editor: EditorSession | null
  workspaces: { id: string; name: string }[]
  activeId: string
  thoughts: number
  documents: number
  dependencies: number
}

export function useWorkspaces() {
  const state = shallowRef<WorkspaceState>()
  const active = computed(() => state.value?.workspaces.find(w => w.id === state.value?.activeId))
  const pending = ref(false)
  const error = ref('')

  async function request(command: string, args?: Record<string, unknown>) {
    if (pending.value) return false
    pending.value = true
    error.value = ''
    try {
      state.value = await invoke<WorkspaceState>(command, args)
      return true
    } catch (e) {
      error.value = typeof e === 'object' && e && 'message' in e ? String(e.message) : String(e)
      return false
    } finally {
      pending.value = false
    }
  }

  return {
    state, active, pending, error,
    convert: (args: Record<string, unknown>) => request('convert_thought_document', { workspace: state.value!.activeId, ...args }),
    changePanel: async (slot: number, change: PanelChange) => {
      const session = state.value!.editor!
      if (!await request('change_panel', {
        thought: session.thoughtId, expected: session.panels.map(p => p.documentId), slot, change,
      })) {
        const message = error.value || 'Could not update the panels.'
        error.value = ''
        throw new Error(message)
      }
    },
    newThought: (title: string) => request('create_thought', { workspace: state.value!.activeId, title }),
    openThought: (id: string, workspace = state.value!.activeId) => request('open_thought', { workspace, id }),
    deleteThought: (id: string) => request('delete_thought', { workspace: state.value!.activeId, id }),
    leaveThought: () => request('leave_thought', { workspace: state.value!.activeId }),
    load: () => request('load_workspace'),
    switchTo: (id: string) => request('switch_workspace', { id }),
    create: (name: string) => request('create_workspace', { name }),
  }
}
