/* Copyright (c) 2026 Torviello. */
/**
 * Vite plugin: the docs site, built from the docs unit's Markdown.
 *
 * At config time it renders every page named in SUMMARY.md, the documents of
 * other units that the site links to and the API pages (LP-24), and writes one
 * static HTML page per document into web/docs/ (generated, gitignored). Those
 * pages are added as Vite inputs, so they are bundled, hashed and emitted next
 * to the landing page and the benchmark report at dist/docs/**. Each page
 * carries its article as static markup (readable without scripts, indexable);
 * the client mounts the shared chrome around it. Two virtual modules carry the
 * page list (`virtual:docs-site`) and the search index (`virtual:docs-search`).
 * A dead link in the docs source throws, which fails the build.
 */
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, posix, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

import type { DocsSearchEntry, DocsSiteData } from "../src/content/docs-types";
import { buildDocsSite, type DocsPage, type DocsSite } from "./docs/build-site";
import { CONTRACT, repoPages } from "./docs/repo-pages";

const SITE = "virtual:docs-site";
const SEARCH = "virtual:docs-search";
const WEB = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPO_ROOT = resolve(WEB, "..", "..");
const DOCS_DIR = join(REPO_ROOT, "torviello-docs", "docs");

const ESCAPES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const escapeAttr = (text: string): string => text.replace(/[&<>"]/g, (char) => ESCAPES[char]!);

export function pageHtml(page: DocsPage): string {
  const title = `${page.title} — Torviello docs`;
  const url = `%VITE_SITE_URL%/docs/${page.out === "index.html" ? "" : page.out}`;
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <meta name="theme-color" content="#0b1020" />
    <title>${escapeAttr(title)}</title>
    <meta name="description" content="${escapeAttr(page.description)}" />
    <link rel="canonical" href="${url}" />
    <meta name="robots" content="index, follow" />
    <meta property="og:type" content="article" />
    <meta property="og:site_name" content="Torviello" />
    <meta property="og:url" content="${url}" />
    <meta property="og:title" content="${escapeAttr(title)}" />
    <meta property="og:description" content="${escapeAttr(page.description)}" />
    <meta property="og:image" content="%VITE_SITE_URL%/og-image.jpg" />
    <meta name="twitter:card" content="summary_large_image" />
  </head>
  <body data-docs-page="${escapeAttr(page.out)}">
    <div id="app"></div>
    <article id="docs-article" class="tv-prose">
${page.html}
    </article>
    <script type="module" src="/src/docs-main.ts"></script>
  </body>
</html>
`;
}

export function siteData(site: DocsSite): DocsSiteData {
  return {
    pages: site.pages.map((page) => ({
      out: page.out,
      title: page.title,
      navTitle: page.navTitle,
      section: page.section,
      headings: page.headings,
    })),
  };
}

export function searchIndex(site: DocsSite): DocsSearchEntry[] {
  return site.pages.map((page) => ({ out: page.out, title: page.title, section: page.section, text: page.text }));
}

/** Write the generated pages and return their Vite inputs keyed by output path. */
export function generatePages(site: DocsSite, outDir: string): Record<string, string> {
  rmSync(outDir, { recursive: true, force: true });
  const inputs: Record<string, string> = {};
  for (const page of site.pages) {
    const file = join(outDir, page.out);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, pageHtml(page));
    inputs[posix.join("docs", page.out.replace(/\.html$/, ""))] = file;
  }
  return inputs;
}

export function docsSite(): Plugin {
  const site = buildDocsSite(DOCS_DIR, REPO_ROOT, repoPages(REPO_ROOT));
  const contract = join(REPO_ROOT, CONTRACT);
  return {
    name: "torviello-docs-site",
    config() {
      const input = generatePages(site, join(WEB, "docs"));
      copyFileSync(contract, join(WEB, "docs", "openapi.yaml")); // for the dev server
      return { build: { rollupOptions: { input } } };
    },
    generateBundle() {
      // The file the contract page offers for download.
      this.emitFile({ type: "asset", fileName: "docs/openapi.yaml", source: readFileSync(contract) });
    },
    resolveId(id) {
      return id === SITE || id === SEARCH ? `\0${id}` : null;
    },
    load(id) {
      if (id === `\0${SITE}`) return `export default ${JSON.stringify(siteData(site))};`;
      if (id === `\0${SEARCH}`) return `export default ${JSON.stringify(searchIndex(site))};`;
      return null;
    },
  };
}
