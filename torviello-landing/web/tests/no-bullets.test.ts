// Copyright (c) 2026 Torviello.
// LP-19 (specifications/landing-rules.md): no bullet points on the landing or
// benchmark page. Static scan of every file those pages are built from. The
// documentation pages (/docs/) are Markdown reference prose and are excluded.
import { expect, test } from "bun:test";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const SRC = join(import.meta.dir, "..", "src");
const DESIGN = join(import.meta.dir, "..", "..", "..", "torviello-design", "src");
const DOCS = [
  join("components", "docs"),
  join("pages", "DocsPage.svelte"),
  join("typography", "prose.css"),
  join("lib", "docs-search.ts"),
  join("content", "docs-types.ts"),
  "docs-main.ts",
];
const BULLETS = /[•◦▪▫‣⁃∙]/u;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) return files(full);
    return /\.(svelte|css|ts)$/.test(name) && !/\.test\.ts$/.test(name) ? [full] : [];
  });
}

const pageFiles = [SRC, DESIGN].flatMap((root) =>
  files(root).filter((f) => !DOCS.some((d) => relative(root, f).startsWith(d))),
);

test("the scan covers the components, pages and content the landing is built from", () => {
  const names = pageFiles.map((f) => relative(SRC, f));
  expect(names).toContain(join("components", "sections", "OperationsSection.svelte"));
  expect(names).toContain(join("pages", "BenchmarkPage.svelte"));
  expect(names).toContain(join("content", "landing.ts"));
  expect(pageFiles).toContain(join(DESIGN, "ui", "organisms", "NavBar.svelte"));
  expect(names.some((n) => n.startsWith(join("components", "docs")))).toBe(false);
});

test("no file draws a list marker: list-style is only ever none, and there is no ::marker rule", () => {
  for (const file of pageFiles) {
    const text = readFileSync(file, "utf8");
    for (const match of text.matchAll(/list-style(?:-type|-image)?\s*:\s*([^;}\n]+)/g)) {
      expect({ file: relative(SRC, file), value: match[1]!.trim() }).toEqual({
        file: relative(SRC, file),
        value: "none",
      });
    }
    expect({ file: relative(SRC, file), marker: /::marker/.test(text) }).toEqual({
      file: relative(SRC, file),
      marker: false,
    });
  }
});

test("a component that renders a ul or ol sets list-style: none itself", () => {
  for (const file of pageFiles.filter((f) => f.endsWith(".svelte"))) {
    const text = readFileSync(file, "utf8");
    const markup = text.replace(/<style[\s\S]*?<\/style>/g, "");
    if (/<(ul|ol)[\s>]/.test(markup)) {
      expect({ file: relative(SRC, file), none: /list-style\s*:\s*none/.test(text) }).toEqual({
        file: relative(SRC, file),
        none: true,
      });
    }
  }
});

test("no bullet glyph appears in any component, stylesheet or content file", () => {
  for (const file of pageFiles) {
    const text = readFileSync(file, "utf8");
    expect({ file: relative(SRC, file), glyph: BULLETS.test(text) }).toEqual({
      file: relative(SRC, file),
      glyph: false,
    });
  }
});
