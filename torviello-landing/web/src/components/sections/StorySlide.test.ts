// Copyright (c) 2026 Torviello.
// LP-17 story: one slide, one idea. Each visual type renders its own picture,
// every slide carries its own heading, and outcomes keep the same weight.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import { buildStory } from "../../content/benchmark-story";
import StorySlide from "./StorySlide.svelte";

const slides = buildStory(parseReport(structuredClone(fixture)));
const actions = {
  primary: { label: "Get Started", href: "https://example.test/install", icon: "arrow-right" },
  secondary: { label: "View on GitHub", href: "https://example.test/repo", icon: "github", external: true },
} as const;
const html = (i: number) =>
  render(StorySlide, { props: { slide: slides[i]!, index: i, total: slides.length, onproof: () => {}, actions } }).html;
const byType = (t: string) => slides.findIndex((s) => s.visual.type === t);

test("every slide is a section with its own heading and slide semantics", () => {
  for (let i = 0; i < slides.length; i++) {
    const out = html(i);
    expect(out).toContain(`id="slide-${slides[i]!.id}"`);
    expect(out).toContain('aria-roledescription="slide"');
    expect(out).toContain(`aria-labelledby="slide-${slides[i]!.id}-title"`);
    expect(out).toMatch(/<h2[^>]*tabindex="-1"/);
    expect(out.match(/<h2/g)).toHaveLength(1);
  }
});

test("the hook shows the question and two rows of dots that mean answers", () => {
  const out = html(byType("question"));
  expect(out).toContain("How fast can AI answer?");
  expect(out).toContain("Fastest rival server");
  expect(out).toContain("Torviello engine");
  expect(out).toContain("Each dot is one answer.");
  expect(out).toMatch(/the middle result of \d+ tests, \d+ requests at once/);
});

test("the race slide lists the runners", () => {
  expect(html(byType("race"))).toContain("tv-race__lane");
});

test("the rules slide has three icons with text", () => {
  const out = html(byType("rules"));
  expect(out.match(/data-icon=/g)).toHaveLength(3);
  expect(out).toContain("Wrong answers don't count.");
});

test("the verdict shows three equal figures: faster, level, slower", () => {
  const out = html(byType("tally"));
  expect(out.match(/tv-slide__tally-item"/g)).toHaveLength(3);
  expect(out).toContain("comparisons faster");
  expect(out).toContain("comparisons level");
  expect(out).toContain("comparisons slower");
});

test("a workload slide shows the duel; a loss, a tie and a win render the same structure", () => {
  const duels = slides.map((s, i) => [s, i] as const).filter(([s]) => s.visual.type === "duel");
  const shapes = duels.map(([, i]) => html(i).replace(/>[^<]*</g, "><").replace(/(width|data-outcome|title|id|aria-\w+)="[^"]*"/g, ""));
  expect(new Set(shapes).size).toBe(1);
});

test("the where-it-loses slide lists every non-win and the no-server ceiling, each with an outcome badge", () => {
  const out = html(byType("list"));
  expect(out.match(/tv-slide__list-item"/g)).toHaveLength(5);
  expect(out).toContain("No-server runners");
  expect(out).toContain('data-outcome="loss"');
  expect(out).toContain('data-outcome="tie"');
});

test("the footprint slide compares three things", () => {
  const out = html(byType("compare"));
  expect(out.match(/tv-slide__cmp"/g)).toHaveLength(3);
  expect(out).toContain("Memory used");
});

test("the proof slide has a button that asks for the technical view", () => {
  const out = html(byType("proof"));
  expect(out).toContain("<button");
  expect(out).toContain("See the proof");
});

test("the closing slide carries the existing call-to-action links", () => {
  const out = html(byType("close"));
  expect(out).toContain('href="https://example.test/install"');
  expect(out).toContain('href="https://example.test/repo"');
});
