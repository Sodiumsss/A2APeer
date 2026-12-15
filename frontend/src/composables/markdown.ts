import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'

const md = new MarkdownIt({ linkify: true, breaks: true })

// `![video: name](url)` (what the backend generates for video uploads) renders as a player.
const defaultImage = md.renderer.rules.image!
md.renderer.rules.image = (tokens, idx, options, env, self) => {
  const token = tokens[idx]
  const alt = token.content
  if (alt.toLowerCase().startsWith('video:')) {
    const src = md.utils.escapeHtml(String(token.attrGet('src') ?? ''))
    const title = md.utils.escapeHtml(alt.slice(6).trim())
    return `<video controls preload="metadata" src="${src}" title="${title}"></video>`
  }
  return defaultImage(tokens, idx, options, env, self)
}

// Open links in a new tab.
md.renderer.rules.link_open = (tokens, idx, options, _env, self) => {
  tokens[idx].attrSet('target', '_blank')
  tokens[idx].attrSet('rel', 'noopener noreferrer')
  return self.renderToken(tokens, idx, options)
}

export function renderMarkdown(source: string): string {
  return DOMPurify.sanitize(md.render(source ?? ''), {
    ADD_TAGS: ['video'],
    ADD_ATTR: ['controls', 'preload', 'target'],
  })
}
