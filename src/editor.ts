import { EditorView, keymap, placeholder } from '@codemirror/view'
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands'
import { markdown } from '@codemirror/lang-markdown'
import { HighlightStyle, syntaxHighlighting } from '@codemirror/language'
import { tags } from '@lezer/highlight'
import { closeSearchPanel, getSearchQuery, openSearchPanel, search, searchKeymap } from '@codemirror/search'
import { createApp } from 'vue'
import FindPanel from './components/FindPanel.vue'

const highlights = HighlightStyle.define([
  { tag: tags.heading, color: 'var(--accent)', fontWeight: '650' },
  { tag: tags.strong, color: '#fafbff', fontWeight: '700' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: tags.strikethrough, textDecoration: 'line-through' },
  { tag: [tags.link, tags.url], color: '#85d7ec', textDecoration: 'underline' },
  { tag: tags.monospace, color: '#84dfcc' },
  { tag: tags.quote, color: '#a4aec7', fontStyle: 'italic' },
  { tag: tags.processingInstruction, color: 'var(--accent)' },
])

export const writingExtensions = [
  history(),
  markdown(),
  syntaxHighlighting(highlights),
  search({
    top: true,
    literal: true,
    createPanel(view) {
      const dom = document.createElement('div')
      const app = createApp(FindPanel, { view })
      let panel: InstanceType<typeof FindPanel> | undefined
      return {
        dom, top: true,
        mount() { panel = app.mount(dom) as InstanceType<typeof FindPanel> },
        update(update) {
          if (update.docChanged || getSearchQuery(update.startState) !== getSearchQuery(update.state)) panel?.refresh()
        },
        destroy() { app.unmount() },
      }
    },
  }),
  keymap.of([{ key: 'Mod-f', run: openSearchPanel }, { key: 'Escape', run: closeSearchPanel },
    ...searchKeymap.filter(k => k.key?.includes('F3')), ...defaultKeymap, ...historyKeymap]),
  EditorView.lineWrapping,
  EditorView.contentAttributes.of({ 'aria-label': 'Markdown editor', spellcheck: 'false' }),
  placeholder('Start writing…'),
  EditorView.theme({
    '&': { height: '100%', color: '#dce1ef', fontSize: 'var(--writing-size, 16px)' },
    '&.cm-focused': { outline: 'none' },
    '.cm-panels': { flexShrink: '0', background: '#151b2b', borderColor: '#ffffff10', maxHeight: '75%', overflow: 'auto', scrollbarWidth: 'thin' },
    '.cm-searchMatch': { backgroundColor: '#fbd37f42', borderRadius: '2px' },
    '.cm-searchMatch.cm-searchMatch-selected': { backgroundColor: '#fac26e70', outline: '1px solid #ffe1a2' },
    '.cm-scroller': {
      lineHeight: '1.8', fontFamily: '"Cascadia Mono", Consolas, monospace',
      overflow: 'auto', scrollbarColor: '#33394b transparent', scrollbarWidth: 'thin',
    },
    '.cm-content': {
      margin: '0 auto', width: 'var(--page)', maxWidth: 'var(--page)', flexGrow: '0',
      padding: 'var(--writing-pad, 23px) 0 12vh', caretColor: 'var(--tone, var(--accent))',
    },
    '.cm-line': { padding: '0' },
    '.cm-placeholder': { color: '#78839e' },
    '.cm-content ::selection, .cm-content::selection': {
      backgroundColor: 'color-mix(in srgb, var(--accent) 30%, transparent)',
    },
  }, { dark: true }),
]
