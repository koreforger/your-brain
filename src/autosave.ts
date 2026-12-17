import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import type { EditorView } from '@codemirror/view'
import type { EditorNote } from './workspaces'

export function useAutosave(note: EditorNote, view: () => EditorView,
  readPreview: () => Pick<EditorNote, 'mode' | 'previewTop' | 'previewLeft'>) {
  const problem = ref('')
  const dirty = ref(false)
  let revision = note.revision
  let textChanged = false
  let idle: number | undefined
  let deadline: number | undefined
  let saving: Promise<boolean> | undefined
  let generation = 0
  let acknowledged = 0

  function cancelTimers() {
    clearTimeout(idle)
    clearTimeout(deadline)
    deadline = undefined
  }

  function changed(text: boolean) {
    generation++
    textChanged ||= text
    dirty.value ||= text
    if (problem.value) return
    clearTimeout(idle)
    idle = window.setTimeout(flush, 400)
    deadline ??= window.setTimeout(flush, 3000)
  }

  async function drain() {
    while (generation !== acknowledged) {
      cancelTimers()
      const sequence = generation
      const { state, scrollDOM } = view()
      const { head, anchor } = state.selection.main
      const line = view().lineBlockAtHeight(scrollDOM.scrollTop)
      const includesText = textChanged
      textChanged = false
      try {
        revision = await invoke<number>('save_document', { edit: {
          thoughtId: note.thoughtId, documentId: note.documentId, revision,
          ...readPreview(),
          markdown: includesText ? state.doc.toString() : null,
          cursor: head, anchor, scrollTop: scrollDOM.scrollTop, scrollLeft: scrollDOM.scrollLeft,
          scrollFrom: line.from, scrollOffset: scrollDOM.scrollTop - line.top,
        } })
        acknowledged = sequence
        dirty.value = textChanged
        problem.value = ''
      } catch (error) {
        textChanged ||= includesText
        cancelTimers()
        problem.value = typeof error === 'object' && error && 'message' in error
          ? String(error.message) : String(error)
        return false
      }
    }
    return true
  }

  // All callers wait for the same writer, including edits made during an IPC round trip.
  async function flush(): Promise<boolean> {
    cancelTimers()
    if (!saving && generation === acknowledged) return true
    saving ??= drain().finally(() => { saving = undefined })
    const ok = await saving
    return ok && (generation === acknowledged || flush())
  }

  return { changed, flush, cancelTimers, dirty, problem }
}
