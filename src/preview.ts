import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'

const markdown = new MarkdownIt({ html: false, linkify: false, typographer: false })
// Untrusted notes must not trigger network requests or navigate the webview.
markdown.renderer.rules.image = (tokens, index) =>
  markdown.utils.escapeHtml(tokens[index]?.content || 'Image')
markdown.renderer.rules.link_open = (tokens, index) => {
  const destination = tokens[index]?.attrGet('href') ?? ''
  return '<a title="' + markdown.utils.escapeHtml(String(destination)) + '">'
}

export function previewMarkdown(source: string) {
  return DOMPurify.sanitize(markdown.render(source), {
    ALLOWED_TAGS: ['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'em', 'strong', 's', 'blockquote',
      'a', 'code', 'pre', 'br', 'hr', 'ol', 'ul', 'li', 'table', 'thead', 'tbody', 'tr', 'th', 'td'],
    ALLOWED_ATTR: ['start', 'title'],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
  })
}
