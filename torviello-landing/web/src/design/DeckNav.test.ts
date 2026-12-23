// Copyright (c) 2026 Torviello.
// LP-17 story: the persistent deck strip. Anchor links, so it works without JS.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import DeckNav from "@torviello/design/src/ui/molecules/DeckNav.svelte";

const slides = [
  { id: "hook", heading: "How fast can AI answer?" },
  { id: "race", heading: "6 runners." },
  { id: "close", heading: "Try it." },
] as const;
const meta = { label: "LOCAL-ONLY", date: "2026-12-03", host: "FIXTURE chip" } as const;
const render1 = (active: number) =>
  render(DeckNav, { props: { slides, active, meta, onnavigate: () => {} } }).html;

test("shows the visible counter, the label, the date and the host strip", () => {
  const html = render1(1);
  expect(html).toContain(">2 / 3<");
  expect(html).toContain(">LOCAL-ONLY<");
  expect(html).toContain("2026-12-03");
  expect(html).toContain("FIXTURE chip");
});

test("previous and next are anchors to real slides; the ends are disabled", () => {
  const mid = render1(1);
  expect(mid).toContain('href="#slide-hook"');
  expect(mid).toContain('href="#slide-close"');
  const first = render1(0);
  expect(first).toMatch(/aria-disabled="true"[^>]*>[^<]*Previous/);
  const last = render1(2);
  expect(last).toMatch(/aria-disabled="true"[^>]*>[^<]*Next/);
});

test("one dot per slide, each a labelled link, the current one marked", () => {
  const html = render1(1);
  expect(html.match(/tv-deck-nav__dot"/g)).toHaveLength(3);
  expect(html).toContain('aria-label="Go to slide 2: 6 runners."');
  expect(html.match(/aria-current="step"/g)).toHaveLength(1);
});

test("the progress bar reflects the position and is decorative", () => {
  expect(render1(1)).toContain("width: 66.67%");
  expect(render1(1)).toContain('class="tv-deck-nav__progress" aria-hidden="true"');
});

test("a polite live region announces the slide", () => {
  const html = render1(1);
  expect(html).toContain('aria-live="polite"');
  expect(html).toContain("Slide 2 of 3: 6 runners.");
});
