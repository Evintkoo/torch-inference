// Copyright (c) 2026 Torviello.
// The docs site: the SUMMARY.md parser, the Markdown renderer, link resolution
// (a dead link fails the build), the generated pages, the search and the
// chrome around the article.
import { afterEach, beforeEach, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { render } from "svelte/server";

import { generatePages, pageHtml, searchIndex, siteData } from "../scripts/docs-plugin";
import { buildDocsSite } from "../scripts/docs/build-site";
import { apiPages } from "../scripts/docs/api-pages";
import { repoPages } from "../scripts/docs/repo-pages";
import { renderMarkdown } from "../scripts/docs/markdown";
import { parseSummary } from "../scripts/docs/summary";
import DocsPage from "../src/pages/DocsPage.svelte";
import { searchDocs } from "../src/lib/docs-search";
import { footerFromRoot, fromRoot, relativeUrl } from "../src/lib/site-links";

const REPO = resolve(import.meta.dir, "..", "..", "..");
const DOCS = join(REPO, "torviello-docs", "docs");
const identity = (href: string): string => href;

let dir = "";
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "tv-docs-site-"));
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

function tree(files: Record<string, string>): { docs: string; repo: string } {
  const repo = join(dir, "repo");
  const docs = join(repo, "torviello-docs", "docs");
  for (const [path, body] of Object.entries(files)) {
    mkdirSync(join(repo, path, ".."), { recursive: true });
    writeFileSync(join(repo, path), body);
  }
  return { docs, repo };
}

test("SUMMARY.md becomes an introduction plus the named sections, in order", () => {
  const sections = parseSummary(
    "# Summary\n\n[Intro](README.md)\n\n# Ops\n\n- [Install](INSTALL.md)\n- [Deep](a/b.md)\n\n# Decisions\n\n- [One](adr/1.md)\n",
  );
  expect(sections.map((s) => s.title)).toEqual([null, "Ops", "Decisions"]);
  expect(sections[0]!.entries).toEqual([{ title: "Intro", path: "README.md" }]);
  expect(sections[1]!.entries.map((e) => e.path)).toEqual(["INSTALL.md", "a/b.md"]);
});

test("headings get unique ids and anchors; only h2 and h3 reach the table of contents", () => {
  const out = renderMarkdown("# Title\n\n## Same\n\ntext\n\n## Same\n\n### Deep\n\n#### Skipped\n", identity);
  expect(out.title).toBe("Title");
  expect(out.headings.map((h) => h.id)).toEqual(["same", "same-2", "deep"]);
  expect(out.html).toContain('<h2 id="same-2"><a class="tv-prose__anchor" href="#same-2"');
});

test("the search text carries no heading anchor glyphs", () => {
  const out = renderMarkdown("# Title\n\n## Install\n\nRun it.\n", identity);
  expect(out.text).toBe("Title Install Run it.");
});

test("the licence header line is not page copy; the first real paragraph is the description", () => {
  const out = renderMarkdown("# T\n\nCopyright (c) 2026 Torviello.\n\nThe engine serves models.\n", identity);
  expect(out.html).not.toContain("Copyright (c) 2026");
  expect(out.description).toBe("The engine serves models.");
});

test("code is escaped, tables scroll in a wrapper, external links open safely", () => {
  const out = renderMarkdown(
    "```sh\necho '<b>' && ls\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n[x](https://example.com) [y](#here)\n",
    identity,
  );
  expect(out.html).toContain(`<pre><code class="language-sh">echo '&lt;b&gt;' &amp;&amp; ls`);
  expect(out.html).toContain('<div class="tv-prose__table"><table>');
  expect(out.html).toContain('href="https://example.com" target="_blank" rel="noopener noreferrer"');
  expect(out.html).toContain('<a href="#here">y</a>');
});

test("a link to another page becomes that page's URL, a source file becomes its GitHub URL", () => {
  const { docs, repo } = tree({
    "torviello-docs/docs/SUMMARY.md": "# Summary\n\n[Home](README.md)\n\n# Ops\n\n- [Install](INSTALL.md)\n- [One](adr/1.md)\n",
    "torviello-docs/docs/README.md": "# Home\n\n[install](INSTALL.md#run) and [adr](adr/1.md)\n",
    "torviello-docs/docs/INSTALL.md": "# Install\n\n[engine](../../torviello-engine/main.rs#L1) [dir](../../torviello-engine/)\n",
    "torviello-docs/docs/adr/1.md": "# One\n\n[back](../INSTALL.md) [root](../README.md)\n",
    "torviello-engine/main.rs": "// engine\n",
  });
  const pages = Object.fromEntries(buildDocsSite(docs, repo).pages.map((p) => [p.out, p.html]));
  expect(pages["index.html"]).toContain('href="INSTALL.html#run"');
  expect(pages["index.html"]).toContain('href="adr/1.html"');
  expect(pages["INSTALL.html"]).toContain(
    'href="https://github.com/Evintkoo/torch-inference/blob/main/torviello-engine/main.rs#L1"',
  );
  expect(pages["INSTALL.html"]).toContain('href="https://github.com/Evintkoo/torch-inference/tree/main/torviello-engine"');
  expect(pages["adr/1.html"]).toContain('href="../INSTALL.html"');
  expect(pages["adr/1.html"]).toContain('href="../index.html"');
});

test("a link that resolves nowhere fails the build and names the page and the link", () => {
  const { docs, repo } = tree({
    "torviello-docs/docs/SUMMARY.md": "# Summary\n\n[Home](README.md)\n",
    "torviello-docs/docs/README.md": "# Home\n\n[gone](../SECURITY.md) [also](missing.md)\n",
  });
  expect(() => buildDocsSite(docs, repo)).toThrow(/README\.md: \.\.\/SECURITY\.md[\s\S]*README\.md: missing\.md/);
});

test("a document of another unit needs a page: with one the link leads there, without one the build fails (LP-24)", () => {
  const { docs, repo } = tree({
    "torviello-docs/docs/SUMMARY.md": "# Summary\n\n[Home](README.md)\n",
    "torviello-docs/docs/README.md": "# Home\n\n[engine](../../torviello-engine/README.md#start)\n",
    "torviello-engine/README.md": "# Engine\n\n[home](../torviello-docs/docs/README.md) [notes](notes.md)\n",
    "torviello-engine/notes.md": "# Notes\n",
  });
  expect(() => buildDocsSite(docs, repo)).toThrow(/without a page[\s\S]*README\.md: \.\.\/\.\.\/torviello-engine\/README\.md#start/);
  const extra = [{ source: "torviello-engine/README.md", out: "engine.html", navTitle: "Engine", section: "Engine" }];
  const [home, engine] = buildDocsSite(docs, repo, extra).pages;
  expect(home!.html).toContain('href="engine.html#start"');
  expect(engine!.html).toContain('href="index.html"');
  expect(engine!.html).toContain("blob/main/torviello-engine/notes.md");
});

test("a page listed in SUMMARY.md that does not exist fails the build", () => {
  const { docs, repo } = tree({ "torviello-docs/docs/SUMMARY.md": "# Summary\n\n[Home](README.md)\n" });
  expect(() => buildDocsSite(docs, repo)).toThrow(/lists README\.md, which does not exist/);
});

test("the real docs build: every SUMMARY.md page, unique outputs, no dead links", () => {
  const site = buildDocsSite(DOCS, REPO, repoPages(REPO));
  expect(site.pages.length).toBeGreaterThanOrEqual(30);
  expect(new Set(site.pages.map((p) => p.out)).size).toBe(site.pages.length);
  expect(site.pages[0]!.out).toBe("index.html");
  for (const page of site.pages) expect(page.title.length).toBeGreaterThan(0);
  const install = site.pages.find((p) => p.out === "INSTALL.html")!;
  expect(install.html).toContain("releases/latest/download/");
  expect(install.html).not.toContain(".md)");
});

test("generated pages carry the article as static markup, a canonical URL and an escaped title", () => {
  const site = buildDocsSite(DOCS, REPO, repoPages(REPO));
  const html = pageHtml({ ...site.pages.find((page) => page.out === "ARCHITECTURE.html")!, title: 'A <b> "quoted" title' });
  expect(html).toContain("<title>A &lt;b&gt; &quot;quoted&quot; title — Torviello docs</title>");
  expect(html).toContain('<article id="docs-article" class="tv-prose">');
  expect(html).toContain('href="%VITE_SITE_URL%/docs/ARCHITECTURE.html"');
  expect(html).toContain('<body data-docs-page="ARCHITECTURE.html">');
  expect(html).toContain('<script type="module" src="/src/docs-main.ts">');
  expect(pageHtml(site.pages[0]!)).toContain('href="%VITE_SITE_URL%/docs/"');
});

test("each page is written once and returned as a Vite input", () => {
  const site = buildDocsSite(DOCS, REPO, repoPages(REPO));
  const inputs = generatePages(site, join(dir, "docs"));
  expect(Object.keys(inputs)).toContain("docs/adr/0001-local-first-rust-engine");
  expect(Object.keys(inputs)).toContain("docs/index");
  expect(readFileSync(inputs["docs/INSTALL"]!, "utf8")).toContain("<h1");
  expect(siteData(site).pages[0]).not.toHaveProperty("html");
  expect(searchIndex(site)[0]).toHaveProperty("text");
});

test("search needs every word, weighs titles over bodies, and ignores an empty query", () => {
  const entries = [
    { out: "a.html", title: "Installation", section: null, text: "download the bundle and run it" },
    { out: "b.html", title: "Privacy", section: null, text: "the installation sends nothing; download is optional" },
    { out: "c.html", title: "Threats", section: null, text: "nothing here" },
  ];
  expect(searchDocs(entries, "installation").map((h) => h.entry.out)).toEqual(["a.html", "b.html"]);
  expect(searchDocs(entries, "installation download").map((h) => h.entry.out)).toEqual(["a.html", "b.html"]);
  expect(searchDocs(entries, "installation sends").map((h) => h.entry.out)).toEqual(["b.html"]);
  expect(searchDocs(entries, "  ")).toEqual([]);
  expect(searchDocs(entries, "zzzz")).toEqual([]);
});

test("same-site links climb to the root from any depth", () => {
  expect(fromRoot("./docs/", 1)).toBe("../docs/");
  expect(fromRoot("./docs/INSTALL.html", 2)).toBe("../../docs/INSTALL.html");
  expect(fromRoot("#download", 2)).toBe("../../#download");
  expect(fromRoot("https://example.com/", 2)).toBe("https://example.com/");
  const footer = footerFromRoot({ legal: "L", links: [{ label: "Docs", href: "./docs/" }] }, 1);
  expect(footer.links[0]!.href).toBe("../docs/");
  expect(relativeUrl("index.html", "INSTALL.html")).toBe("INSTALL.html");
  expect(relativeUrl("adr/1.html", "INSTALL.html")).toBe("../INSTALL.html");
  expect(relativeUrl("adr/1.html", "adr/2.html")).toBe("2.html");
  expect(relativeUrl("INSTALL.html", "adr/2.html")).toBe("adr/2.html");
});

test("the page wraps the article in the landing page's nav and footer, with the current page marked", () => {
  const site = siteData(buildDocsSite(DOCS, REPO, repoPages(REPO)));
  const html = render(DocsPage, {
    props: { site, current: "adr/0003-packaging-automation.html", loadSearch: async () => [] },
  }).html;
  expect(html).toContain('class="tv-navbar"');
  expect(html).toContain('class="tv-footer"');
  expect(html).toContain('aria-label="Documentation"');
  expect(html).toMatch(/aria-current="page">0003 Packaging automation</);
  expect(html).toContain('href="../../benchmark/"');
  expect(html).toContain('href="../../docs/INSTALL.html"');
  expect(html).toContain('rel="prev"');
  expect(html).toContain('rel="next"');
  expect(html).toContain('aria-label="On this page"');
});

test("a contract that is ahead of the newest release says so", () => {
  const source = readFileSync(join(REPO, "torviello-engine/contracts/openapi.yaml"), "utf8");
  const document = Bun.YAML.parse(source) as Record<string, any>;
  const version = document.info.version as string;
  const ahead = apiPages(document, source, ["0.9.0"]);
  for (const page of [ahead.reference, ahead.contract]) {
    expect(page).toContain(`Version ${version} is not released yet. The newest release is 0.9.0`);
  }
  const released = apiPages(document, source, [version, "0.9.0"]);
  expect(released.reference + released.contract).not.toContain("not released yet");
});
