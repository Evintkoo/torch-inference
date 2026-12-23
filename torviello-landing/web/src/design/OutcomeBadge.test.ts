// Copyright (c) 2026 Torviello.
// LP-17: a win, a tie and a loss render with equal prominence and never by colour alone.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import OutcomeBadge from "@torviello/design/src/ui/atoms/OutcomeBadge.svelte";

test("each outcome has its own word and glyph", () => {
  const win = render(OutcomeBadge, { props: { outcome: "win" } }).html;
  const tie = render(OutcomeBadge, { props: { outcome: "tie" } }).html;
  const loss = render(OutcomeBadge, { props: { outcome: "loss" } }).html;
  expect(win).toContain('data-outcome="win"');
  expect(win).toContain(">Faster<");
  expect(tie).toContain(">Level<");
  expect(loss).toContain(">Slower<");
  expect(new Set([win, tie, loss]).size).toBe(3);
});

test("the glyph is decorative and the word carries the meaning", () => {
  const html = render(OutcomeBadge, { props: { outcome: "loss" } }).html;
  expect(html).toContain('aria-hidden="true"');
});
