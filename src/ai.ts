export const aiModels = [
  { id: 'google/gemma-4-31b-it:free', label: 'Gemma 4 31B · free' },
  { id: 'google/gemma-4-26b-a4b-it:free', label: 'Gemma 4 26B A4B · free' },
] as const

export interface AiSettings {
  model: string
  prompt: string
  defaultPrompt: string
  hasKey: boolean
}
export interface PreparedRewrite {
  token: string
  title: string
  owner: string
  original: string
  contextTitles: string[]
  settings: AiSettings
}
export interface RewriteDraft { markdown: string; model: string }

// A retry after a failed save may already have the proposed text in the editor.
export function canApplyRewrite(current: string, original: string, proposed: string) {
  const lines = (value: string) => value.replace(/\r\n?/g, '\n')
  return lines(current) === lines(original) || lines(current) === lines(proposed)
}
