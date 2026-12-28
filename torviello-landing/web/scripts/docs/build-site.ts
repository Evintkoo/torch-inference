/* Copyright (c) 2026 Torviello. */
/**
 * Read the docs unit and produce the data the docs pages are made of.
 *
 * Every page named in SUMMARY.md becomes one static HTML page. A relative
 * link must resolve: to another docs page (rewritten to that page's URL), or
 * to a source file or directory of the repository (rewritten to its GitHub
 * URL). A link that resolves nowhere fails the build, and so does a docs page
 * that links to a document without a page of its own (LP-24). Pages copied from
 * other units may still point to documents that only GitHub shows.
 */
import { existsSync, readFileSync, statSync } from "node:fs";
import { dirname, join, posix, relative, resolve, sep } from "node:path";

import { links } from "../../src/content/site";
import { renderMarkdown, type Heading } from "./markdown";
import type { RepoPage } from "./repo-pages";
import { parseSummary } from "./summary";

export interface DocsPage {
  /** Path in the repository, e.g. "torviello-docs/docs/adr/0001-x.md"; empty for a generated page. */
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

/** A text the reader reads, not source code: it needs a page on the site. */
const isDocument = (path: string): boolean => /(\.md|(^|\/)LICENSE|(^|\/)openapi\.yaml)$/.test(path);

export function buildDocsSite(docsDir: string, repoRoot: string, extra: readonly RepoPage[] = []): DocsSite {
  const docs = relative(repoRoot, docsDir).split(sep).join("/");
  const own = parseSummary(readFileSync(join(docsDir, "SUMMARY.md"), "utf8")).flatMap((section) =>
    section.entries.map((entry): Omit<RepoPage, "section"> & { section: string | null } => {
      if (!existsSync(join(docsDir, entry.path))) throw new Error(`docs: SUMMARY.md lists ${entry.path}, which does not exist`);
      return { source: posix.join(docs, entry.path), out: outPathOf(entry.path), navTitle: entry.title, section: section.title };
    }),
  );
  // Extra pages join the section of the same name, or form a new one.
  const all: (RepoPage | (typeof own)[number])[] = [...own];
  for (const page of extra) {
    const last = all.findLastIndex((one) => one.section === page.section);
    all.splice(last !== -1 ? last + 1 : page.first ? 1 : all.length, 0, page);
  }
  const outBySource = new Map(all.filter((page) => page.source).map((page) => [page.source, page.out]));

  const dead: string[] = [];
  const homeless: string[] = [];
  const pages = all.map((entry): DocsPage => {
    const { source, out, generated } = entry;
    const name = source.startsWith(`${docs}/`) ? source.slice(docs.length + 1) : source;
    const resolveHref = (href: string): string => {
      if (generated || !href || href.startsWith("#") || href.startsWith("/") || /^[a-z][a-z0-9+.-]*:/i.test(href)) return href;
      const hashAt = href.indexOf("#");
      const hash = hashAt === -1 ? "" : href.slice(hashAt);
      const path = decodeURI((hashAt === -1 ? href : href.slice(0, hashAt)).split("?")[0]!);
      const absolute = resolve(repoRoot, dirname(source), path);
      const target = relative(repoRoot, absolute).split(sep).join("/");
      const page = outBySource.get(target);
      if (page) return (posix.relative(posix.dirname(out), page) || posix.basename(page)) + hash;
      if (inside(repoRoot, absolute) && existsSync(absolute)) {
        if (name !== source && isDocument(target)) homeless.push(`${name}: ${href}`);
        const kind = statSync(absolute).isDirectory() ? "tree" : "blob";
        return `${links.repo}/${kind}/main/${target}${hash}`;
      }
      dead.push(`${name}: ${href}`);
      return href;
    };

    const rendered = renderMarkdown(generated?.markdown ?? readFileSync(join(repoRoot, source), "utf8"), resolveHref);
    return {
      source,
      out,
      title: rendered.title || entry.navTitle,
      navTitle: entry.navTitle,
      description: rendered.description,
      section: entry.section,
      html: rendered.html,
      headings: rendered.headings,
      text: generated?.text ? renderMarkdown(generated.text, resolveHref).text : rendered.text,
    };
  });
  if (dead.length > 0) {
    throw new Error(`docs: ${dead.length} link(s) resolve nowhere:\n  ${[...new Set(dead)].join("\n  ")}`);
  }
  if (homeless.length > 0) {
    throw new Error(`docs: ${homeless.length} link(s) to a document without a page (LP-24, scripts/docs/repo-pages.ts):\n  ${[...new Set(homeless)].join("\n  ")}`);
  }
  return { pages };
}
