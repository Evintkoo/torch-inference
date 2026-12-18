/* Copyright (c) 2026 Torviello. */
/**
 * Read the docs unit and produce the data the docs pages are made of.
 *
 * Every page named in SUMMARY.md becomes one static HTML page. A relative
 * link must resolve: to another docs page (rewritten to that page's URL), or
 * to a file or directory of the repository (rewritten to its GitHub URL). A
 * link that resolves nowhere is a defect in the docs source and fails the
 * build, so the published site never carries a dead link.
 */
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, posix, relative, resolve, sep } from "node:path";

import { links } from "../../src/content/site";
import { renderMarkdown, type Heading } from "./markdown";
import { parseSummary } from "./summary";

export interface DocsPage {
  /** Markdown path relative to the docs directory, e.g. "adr/0001-x.md". */
  source: string;
  /** Output path relative to the site's docs root, e.g. "adr/0001-x.html". */
  out: string;
  title: string;
  /** The label SUMMARY.md gives the page in the sidebar. */
  navTitle: string;
  description: string;
  section: string | null;
  html: string;
  headings: Heading[];
  text: string;
}

export interface DocsSite {
  pages: DocsPage[];
}

const outPathOf = (source: string): string =>
  source === "README.md" ? "index.html" : source.replace(/\.md$/, ".html");

const inside = (root: string, path: string): boolean => path === root || path.startsWith(root + sep);

export function buildDocsSite(docsDir: string, repoRoot: string): DocsSite {
  const summary = parseSummary(readFileSync(join(docsDir, "SUMMARY.md"), "utf8"));
  const outBySource = new Map<string, string>();
  for (const section of summary) {
    for (const entry of section.entries) outBySource.set(entry.path, outPathOf(entry.path));
  }

  const dead: string[] = [];
  const pages: DocsPage[] = [];
  for (const section of summary) {
    for (const entry of section.entries) {
      const source = entry.path;
      const out = outBySource.get(source)!;
      const file = join(docsDir, source);
      if (!existsSync(file)) throw new Error(`docs: SUMMARY.md lists ${source}, which does not exist`);

      const resolveHref = (href: string): string => {
        if (!href || href.startsWith("#") || href.startsWith("/") || /^[a-z][a-z0-9+.-]*:/i.test(href)) return href;
        const hashAt = href.indexOf("#");
        const hash = hashAt === -1 ? "" : href.slice(hashAt);
        const path = decodeURI((hashAt === -1 ? href : href.slice(0, hashAt)).split("?")[0]!);
        const target = posix.normalize(posix.join(posix.dirname(source), path));
        const page = outBySource.get(target);
        if (page) return (posix.relative(posix.dirname(out), page) || posix.basename(page)) + hash;
        const absolute = resolve(docsDir, dirname(source), path);
        if (inside(repoRoot, absolute) && existsSync(absolute)) {
          const kind = statSync(absolute).isDirectory() ? "tree" : "blob";
          return `${links.repo}/${kind}/main/${relative(repoRoot, absolute).split(sep).join("/")}${hash}`;
        }
        dead.push(`${source}: ${href}`);
        return href;
      };

      const rendered = renderMarkdown(readFileSync(file, "utf8"), resolveHref);
      pages.push({
        source,
        out,
        title: rendered.title || entry.title,
        navTitle: entry.title,
        description: rendered.description,
        section: section.title,
        html: rendered.html,
        headings: rendered.headings,
        text: rendered.text,
      });
    }
  }
  if (dead.length > 0) {
    throw new Error(`docs: ${dead.length} link(s) resolve nowhere:\n  ${[...new Set(dead)].join("\n  ")}`);
  }
  return { pages };
}
