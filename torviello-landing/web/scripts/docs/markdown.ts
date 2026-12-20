/* Copyright (c) 2026 Torviello. */
/**
 * Render one docs Markdown file to the HTML the docs pages embed.
 *
 * Links are resolved by the caller (`resolveHref`), which decides whether a
 * relative link is another docs page, a repository file, or dead; this module
 * only walks the tokens. A mermaid fence becomes a figure the browser draws.
 * Headings get stable ids and an anchor, tables get a
 * scroll wrapper, and code blocks are escaped, never executed.
 */
import { Marked } from "marked";

import { diagramLabel } from "../../src/lib/diagram-label";

export interface Heading {
  depth: number;
  id: string;
  text: string;
}

export interface Rendered {
  html: string;
  title: string;
  description: string;
  /** h2 and h3 only: the page's table of contents. */
  headings: Heading[];
  /** Plain text for the search index. */
  text: string;
}

const ESCAPES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const escapeHtml = (text: string): string => text.replace(/[&<>"]/g, (char) => ESCAPES[char]!);

const stripTags = (html: string): string =>
  html
    .replace(/<[^>]*>/g, "")
    .replace(/&(amp|lt|gt|quot|#39);/g, (_, name: string) => ({ amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'" })[name]!)
    .replace(/\s+/g, " ")
    .trim();

export const slugify = (text: string): string =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9\s-]/g, "")
    .trim()
    .replace(/\s+/g, "-") || "section";

const isExternal = (href: string): boolean => /^[a-z][a-z0-9+.-]*:/i.test(href);

export function renderMarkdown(source: string, resolveHref: (href: string) => string): Rendered {
  const all: Heading[] = [];
  const used = new Set<string>();
  const marked = new Marked({
    gfm: true,
    walkTokens(token) {
      if (token.type === "link" || token.type === "image") token.href = resolveHref(token.href);
    },
    renderer: {
      heading({ tokens, depth }) {
        const inner = this.parser.parseInline(tokens);
        const text = stripTags(inner);
        let id = slugify(text);
        for (let n = 2; used.has(id); n += 1) id = `${slugify(text)}-${n}`;
        used.add(id);
        all.push({ depth, id, text });
        return `<h${depth} id="${id}"><a class="tv-prose__anchor" href="#${id}" aria-label="Link to this section">#</a>${inner}</h${depth}>\n`;
      },
      code({ text, lang }) {
        const language = (lang ?? "").split(/\s+/)[0] ?? "";
        if (language === "mermaid") {
          // The caption is the heading the diagram sits under.
          const caption = all[all.length - 1]?.text ?? "";
          const figcaption = caption ? `<figcaption>${escapeHtml(caption)}</figcaption>` : "";
          return (
            `<figure class="tv-diagram"><pre class="mermaid" data-label="${escapeHtml(diagramLabel(text, caption))}">${escapeHtml(text)}</pre>` +
            `<p class="tv-diagram__note">Diagram source. It is drawn as a diagram when JavaScript is on.</p>${figcaption}</figure>\n`
          );
        }
        const cls = language ? ` class="language-${escapeHtml(language)}"` : "";
        return `<pre><code${cls}>${escapeHtml(text)}</code></pre>\n`;
      },
      link({ href, title, tokens }) {
        const inner = this.parser.parseInline(tokens);
        const titleAttr = title ? ` title="${escapeHtml(title)}"` : "";
        const external = isExternal(href) && !href.startsWith("mailto:");
        const rel = external ? ' target="_blank" rel="noopener noreferrer"' : "";
        return `<a href="${escapeHtml(href)}"${titleAttr}${rel}>${inner}</a>`;
      },
    },
  });

  let html = marked.parse(source, { async: false });
  // The licence header every file starts with is a source convention, not page copy.
  html = html.replace(/^<p>Copyright \(c\) 2026 Torviello\.<\/p>\n/m, "");
  html = html.replace(/<table>/g, '<div class="tv-prose__table"><table>').replace(/<\/table>/g, "</table></div>");

  const title = all.find((heading) => heading.depth === 1)?.text ?? "";
  const firstParagraph = /<p>([\s\S]*?)<\/p>/.exec(html)?.[1] ?? "";
  const description = stripTags(firstParagraph).slice(0, 200);
  return {
    html,
    title,
    description,
    headings: all.filter((heading) => heading.depth === 2 || heading.depth === 3),
    text: stripTags(
      html
        .replace(/<a class="tv-prose__anchor"[^>]*>#<\/a>/g, " ")
        .replace(/<pre class="mermaid"[\s\S]*?<\/pre>/g, " "),
    ),
  };
}
