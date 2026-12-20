// Copyright (c) 2026 Torviello.
// A ```mermaid fence becomes a figure whose source stays readable without
// JavaScript; every other fence and a page with no diagram are unchanged.
import { expect, test } from "bun:test";

import { renderMarkdown } from "../scripts/docs/markdown";

const identity = (href: string): string => href;
const md = (source: string) => renderMarkdown(source, identity);

test("a mermaid fence becomes an escaped figure with the preceding heading as caption", () => {
  const { html } = md("# T\n\n## System context\n\n```mermaid\nflowchart LR\n  A[\"<b>x</b>\"] --> B & C\n```\n");
  expect(html).toContain('<figure class="tv-diagram"');
  expect(html).toContain('<pre class="mermaid"');
  expect(html).toContain("flowchart LR");
  expect(html).toContain("&lt;b&gt;x&lt;/b&gt;");
  expect(html).toContain("&amp;");
  expect(html).not.toContain("<b>x</b>");
  expect(html).toContain("<figcaption");
  expect(html).toContain("System context");
  expect(html).toContain('data-label="System context: flowchart diagram"');
  expect(html).toContain("tv-diagram__note");
  expect(html).not.toContain("language-mermaid");
});

test("a diagram before any heading has no caption", () => {
  const { html } = md("```mermaid\nsequenceDiagram\n  A->>B: hi\n```\n");
  expect(html).not.toContain("<figcaption");
  expect(html).toContain('data-label="Sequence diagram"');
});

test("the diagram source is not page search text", () => {
  const { text } = md("# T\n\nBody words.\n\n```mermaid\nflowchart LR\n  Zebra --> Quokka\n```\n");
  expect(text).toContain("Body words.");
  expect(text).not.toContain("Quokka");
});

test("a page with no diagram has no figure and ordinary fences keep their code block", () => {
  const { html } = md("# T\n\n```rust\nfn main() {}\n```\n");
  expect(html).not.toContain("tv-diagram");
  expect(html).toContain('<code class="language-rust">');
});
