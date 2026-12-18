// Copyright (c) 2026 Torviello.
// LP-17 story: the deck renders every slide as a plain section (readable with
// no JS and in print) plus the persistent strip. Mechanics are exercised in
// tests/benchmark-interaction.test.ts (client mode).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import { buildStory } from "../../content/benchmark-story";
import StoryDeck from "./StoryDeck.svelte";

const report = parseReport(structuredClone(fixture));
const slides = buildStory(report);
const actions = {
  primary: { label: "Get Started", href: "https://example.test/install", icon: "arrow-right" },
  secondary: { label: "View on GitHub", href: "https://example.test/repo", icon: "github", external: true },
} as const;
const html = render(StoryDeck, {
  props: { slides, meta: { label: report.label, date: report.date, host: report.host.chip }, actions, onproof: () => {} },
}).html;

test("a labelled region holds every slide as its own section in order", () => {
  expect(html).toContain('aria-label="Benchmark story"');
  expect(html.match(/aria-roledescription="slide"/g)).toHaveLength(slides.length);
  const first = html.indexOf('id="slide-hook"');
  const last = html.indexOf('id="slide-close"');
  expect(first).toBeGreaterThan(-1);
  expect(last).toBeGreaterThan(first);
});

test("the persistent strip shows the counter, LOCAL-ONLY and the date", () => {
  expect(html).toContain(">1 / 12<");
  expect(html).toContain(">LOCAL-ONLY<");
  expect(html).toContain("2026-12-03");
});

test("slide headings are the only h2 elements and there is no h1 inside the deck", () => {
  expect(html.match(/<h2/g)).toHaveLength(slides.length);
  expect(html).not.toContain("<h1");
});

test("navigation is anchors, so the story works without scripting", () => {
  expect(html).toContain('href="#slide-race"');
});

// The strip is pinned over the page, so the clearance is a CSS contract (no layout
// in server render); the real-browser measurement is in the 2026-12-03 report README.
import { readFileSync } from "node:fs";
import { join } from "node:path";

test("every slide pads its bottom by the strip height plus the safe-area inset", () => {
  const slide = readFileSync(join(import.meta.dir, "StorySlide.svelte"), "utf8");
  const deck = readFileSync(join(import.meta.dir, "StoryDeck.svelte"), "utf8");
  expect(slide).toMatch(/padding:[^;]*calc\(var\(--tv-deck-strip-h[^;]*env\(safe-area-inset-bottom/s);
  expect(slide).toMatch(/scroll-margin-bottom:[^;]*--tv-deck-strip-h/);
  expect(deck).toMatch(/--tv-deck-strip-h: calc\(var\(--tv-space-16\) \* 2\)/);
  expect(deck).toMatch(/scroll-padding-bottom:[^;]*--tv-deck-strip-h/);
  expect(deck).toMatch(/@media \(min-width: 768px\)[^}]*--tv-deck-strip-h/s);
});
