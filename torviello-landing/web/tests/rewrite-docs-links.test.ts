// Copyright (c) 2026 Torviello.
// The rendered docs must not carry links that 404 on the Pages site.
import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { rewriteDocsLinks } from "../scripts/rewrite-docs-links";

let root = "";
let book = "";
let source = "";
beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "tv-docs-"));
  source = join(root, "torviello-docs", "docs");
  book = join(root, "dist", "docs");
  mkdirSync(join(source, "adr"), { recursive: true });
  mkdirSync(join(book, "adr"), { recursive: true });
  mkdirSync(join(root, "torviello-engine"), { recursive: true });
  writeFileSync(join(root, "torviello-engine", "README.md"), "# engine");
  writeFileSync(join(source, "adr", "0001.md"), "# adr");
  writeFileSync(join(book, "adr", "0001.html"), "<p>adr</p>");
  writeFileSync(join(book, "ARCHITECTURE.html"), "<p>arch</p>");
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

const page = (body: string): string => {
  writeFileSync(join(book, "INSTALL.html"), body);
  return join(book, "INSTALL.html");
};

test("a link outside the book becomes a GitHub blob link, anchor kept", () => {
  const file = page('<a href="../../torviello-engine/README.html#quickstart">q</a>');
  const result = rewriteDocsLinks(book, root, source);
  expect(result.rewritten).toBe(1);
  expect(readFileSync(file, "utf8")).toContain(
    'href="https://github.com/Evintkoo/torch-inference/blob/main/torviello-engine/README.md#quickstart"',
  );
});

test("a directory outside the book becomes a tree link", () => {
  const file = page('<a href="../../torviello-engine/">e</a>');
  rewriteDocsLinks(book, root, source);
  expect(readFileSync(file, "utf8")).toContain("/tree/main/torviello-engine");
});

test("links that resolve inside the book, anchors and external links stay untouched", () => {
  const body =
    '<a href="ARCHITECTURE.html#x">a</a><a href="adr/0001.html">b</a><a href="#top">c</a><a href="https://example.com/">d</a><a href="/">e</a>';
  const file = page(body);
  expect(rewriteDocsLinks(book, root, source)).toEqual({ rewritten: 0, dead: [] });
  expect(readFileSync(file, "utf8")).toBe(body);
});

test("a link that resolves nowhere is left alone and reported as dead", () => {
  const body = '<a href="../SECURITY.html">s</a>';
  const file = page(body);
  const result = rewriteDocsLinks(book, root, source);
  expect(result.rewritten).toBe(0);
  expect(result.dead).toEqual(["INSTALL.html: ../SECURITY.html"]);
  expect(readFileSync(file, "utf8")).toBe(body);
});
