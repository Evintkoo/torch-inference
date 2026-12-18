// Copyright (c) 2026 Torviello.
// LP-17: grouped bars start at zero, label themselves directly, show run
// ranges as whiskers and mark withheld rows with a pattern, not colour alone.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import BarCompare from "./BarCompare.svelte";

const groups = [
  {
    heading: "1 request at a time",
    outcome: "win",
    rows: [
      { id: "torviello", label: "Torviello engine", value: 120, text: "120 req/s", tone: "engine", lo: 116, hi: 124 },
      { id: "fastapi", label: "FastAPI + torch", value: 60, text: "60 req/s", tone: "rival" },
      { id: "lit", label: "LitServe", value: 90, text: "90 req/s", tone: "withheld", note: "not comparable: outputs differ" },
    ],
  },
] as const;

const props = { title: "Requests per second", description: "Higher is better.", groups, uid: "t1" };

test("the figure carries a caption and a description", () => {
  const html = render(BarCompare, { props }).html;
  expect(html).toContain("<figure");
  expect(html).toContain(">Requests per second</figcaption>");
  expect(html).toContain("Higher is better.");
});

test("every row is directly labelled with its value in text", () => {
  const html = render(BarCompare, { props }).html;
  expect(html.match(/tv-bars__row"/g)).toHaveLength(3);
  expect(html).toContain(">Torviello engine<");
  expect(html).toContain(">120 req/s<");
  expect(html).toContain("not comparable: outputs differ");
});

test("bars are anchored at zero and scaled to the common maximum", () => {
  const html = render(BarCompare, { props }).html;
  // max is the largest hi/value: 124, so the engine bar is 120/124
  expect(html).toContain('x="0%"');
  expect(html).toMatch(/data-tone="engine"[^>]*width="96\.77%"/);
  expect(html).toMatch(/data-tone="rival"[^>]*width="48\.39%"/);
});

test("run ranges draw whiskers only where min and max exist", () => {
  const html = render(BarCompare, { props }).html;
  expect(html.match(/tv-bars__whisker/g)).toHaveLength(3); // one range = stem + two caps
});

test("a withheld row uses the hatch pattern", () => {
  const html = render(BarCompare, { props }).html;
  expect(html).toContain('<pattern id="t1-hatch-0-lit"');
  expect(html).toContain('fill="url(#t1-hatch-0-lit)"');
});

test("the group heading shows its outcome badge", () => {
  const html = render(BarCompare, { props }).html;
  expect(html).toContain('data-outcome="win"');
});

test("the svg is decorative to assistive tech (the text rows carry the data)", () => {
  const html = render(BarCompare, { props }).html;
  expect(html).toContain('aria-hidden="true"');
  expect(html).not.toContain("<svg role=");
});
