/* Copyright (c) 2026 Torviello. */
/**
 * Make the rendered docs site self-consistent.
 *
 * The docs are written to be read on GitHub, so some links point at files
 * outside the book (../../torviello-engine/README.md, ../SECURITY.md, a
 * directory). mdBook turns every .md link into .html, and a target that is
 * not part of the book then 404s on the Pages site. This step runs after
 * `mdbook build`: a link that does not resolve inside the book but does
 * resolve to a file or directory of the repository becomes a GitHub blob or
 * tree URL; a link that resolves nowhere is left alone and reported, because
 * the source link itself is dead and needs a docs fix.
 *
 * Usage: bun run scripts/rewrite-docs-links.ts <book-dir> [<docs-source-dir>]
 */
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

import { links } from "../src/content/site";

const out = (line: string): void => void process.stdout.write(`${line}\n`);

export interface RewriteResult {
  rewritten: number;
  dead: string[];
}

function htmlFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) =>
    entry.isDirectory()
      ? htmlFiles(join(dir, entry.name))
      : entry.name.endsWith(".html")
        ? [join(dir, entry.name)]
        : [],
  );
}

const inside = (root: string, path: string): boolean => path === root || path.startsWith(root + sep);

function resolvesInBook(book: string, target: string): boolean {
  if (!inside(book, target)) return false;
  if (!existsSync(target)) return false;
  return statSync(target).isDirectory() ? existsSync(join(target, "index.html")) : true;
}

/** Rewrite unresolvable relative links of every page under `book`. */
export function rewriteDocsLinks(book: string, repoRoot: string, source: string): RewriteResult {
  const result: RewriteResult = { rewritten: 0, dead: [] };
  for (const file of htmlFiles(book)) {
    const page = relative(book, file);
    const html = readFileSync(file, "utf8");
    const next = html.replace(/href="([^"]*)"/g, (whole, href: string) => {
      if (!href || href.startsWith("#") || href.startsWith("/") || /^[a-z][a-z0-9+.-]*:/i.test(href)) {
        return whole;
      }
      const hashAt = href.indexOf("#");
      const hash = hashAt === -1 ? "" : href.slice(hashAt);
      const path = decodeURI((hashAt === -1 ? href : href.slice(0, hashAt)).split("?")[0]!);
      if (!path || resolvesInBook(book, resolve(book, dirname(page), path))) return whole;
      const asSource = resolve(source, dirname(page), path).replace(/\.html$/, ".md");
      if (!inside(repoRoot, asSource) || !existsSync(asSource)) {
        result.dead.push(`${page}: ${href}`);
        return whole;
      }
      const kind = statSync(asSource).isDirectory() ? "tree" : "blob";
      result.rewritten += 1;
      return `href="${links.repo}/${kind}/main/${relative(repoRoot, asSource).split(sep).join("/")}${hash}"`;
    });
    if (next !== html) writeFileSync(file, next);
  }
  result.dead = [...new Set(result.dead)];
  return result;
}

if (import.meta.main) {
  const here = dirname(fileURLToPath(import.meta.url));
  const repoRoot = resolve(here, "..", "..", "..");
  const book = resolve(process.argv[2] ?? "");
  const source = resolve(process.argv[3] ?? join(repoRoot, "torviello-docs", "docs"));
  if (!process.argv[2] || !existsSync(book)) {
    out("usage: rewrite-docs-links.ts <book-dir> [<docs-source-dir>]");
    process.exit(2);
  }
  const { rewritten, dead } = rewriteDocsLinks(book, repoRoot, source);
  out(`rewrite-docs-links: ${rewritten} link(s) now point at the repository`);
  for (const line of dead) out(`rewrite-docs-links: dead in the source: ${line}`);
}
