// Copyright (c) 2026 Torviello.
// LP-17 story: two big bars from zero, big numerals, the multiple in words.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import DuelBars from "./DuelBars.svelte";

const props = {
  engine: { name: "Torviello engine", value: 264, figure: "264", unit: "answers every second" },
  rival: { name: "Raw torch", value: 220, figure: "220", unit: "answers every second" },
  multiple: "1.2x faster",
  outcome: "win",
  context: "8 people ask at the same time",
  takeaway: "Torviello engine came out ahead of Raw torch.",
  uid: "d",
} as const;

test("both numbers and the multiple are plain text", () => {
  const html = render(DuelBars, { props }).html;
  expect(html).toContain(">264<");
  expect(html).toContain(">220<");
  expect(html).toContain(">1.2x faster<");
  expect(html).toContain("answers every second");
  expect(html).toContain("When 8 people ask at the same time");
  expect(html).toContain("Torviello engine came out ahead of Raw torch.");
});

test("bars start at zero and the larger one fills the track", () => {
  const html = render(DuelBars, { props }).html;
  expect(html).toContain('x="0%"');
  expect(html).toMatch(/data-side="engine"[^>]*width="100%"/);
  expect(html).toMatch(/data-side="rival"[^>]*width="83\.33%"/);
});

test("a loss and a tie render the same structure with their own badge", () => {
  const loss = render(DuelBars, { props: { ...props, outcome: "loss", multiple: "1.7x slower" } }).html;
  const tie = render(DuelBars, { props: { ...props, outcome: "tie", multiple: "no clear difference" } }).html;
  expect(loss).toContain('data-outcome="loss"');
  expect(tie).toContain('data-outcome="tie"');
  expect(loss.match(/tv-duel__side"/g)).toHaveLength(2);
  expect(tie.match(/tv-duel__side"/g)).toHaveLength(2);
});

test("the svg is hidden from assistive tech and the figure is labelled", () => {
  const html = render(DuelBars, { props }).html;
  expect(html).toContain('aria-hidden="true"');
  expect(html).toContain("<figure");
});
