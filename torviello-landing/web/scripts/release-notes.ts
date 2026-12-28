/* Copyright (c) 2026 Torviello. */
/**
 * Render the notes of one GitHub release to HTML for the releases page (TD-08).
 * Pull request titles come from outside, so raw HTML is shown as text, images
 * are dropped and only https links stay links.
 */
import { Marked } from "marked";

const escape = (text: string): string => text.replace(/[&<>"]/g, (char) => `&#${char.charCodeAt(0)};`);

const marked = new Marked({
  gfm: true,
  renderer: {
    html: ({ text }) => escape(text),
    image: ({ text }) => escape(text),
    // The page has its own h1 and one h2 per release.
    heading({ tokens, depth }) {
      const level = Math.min(6, depth + 1);
      return `<h${level}>${this.parser.parseInline(tokens)}</h${level}>\n`;
    },
    link({ href, tokens }) {
      const inner = this.parser.parseInline(tokens);
      return /^https:\/\//.test(href) ? `<a href="${escape(href)}" target="_blank" rel="noopener noreferrer">${inner}</a>` : inner;
    },
  },
});

export function renderNotes(body: string): string {
  const text = body
    .replace(/\r\n/g, "\n")
    // GitHub's generated lines: "title by @author in <pull request>".
    .replace(/^(\* .+) by @\S+ in (https:\/\/github\.com\/\S+\/pull\/(\d+))$/gm, "$1 [#$3]($2)")
    .replace(/^\*\*Full Changelog\*\*: (https:\/\/\S+)$/gm, "[All code changes on GitHub]($1)");
  return marked
    .parse(text, { async: false })
    .replace(/<table>/g, '<div class="tv-prose__table"><table>')
    .replace(/<\/table>/g, "</table></div>");
}
