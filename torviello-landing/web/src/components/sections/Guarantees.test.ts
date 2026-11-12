// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-13, AC-LP-13).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import Guarantees from "./Guarantees.svelte";

const items = [
  { statement: "Binds to loopback.", evidence: "127.0.0.1:8000" },
  { statement: "Authentication is on.", evidence: "The shipped configuration cannot disable it." },
  { statement: "Failures name themselves.", evidence: "RFC 9457 problem documents" },
  { statement: "No account required.", evidence: "No control plane." },
];

const picture = {
  src: "/lic.jpg",
  width: 800,
  height: 1000,
  alt: "A rack of servers with ordered cabling in cool light",
  sources: [{ type: "image/webp", srcset: "/lic-sm.webp 400w, /lic.webp 800w" }],
} as const;

test("the section heads itself and renders each statement with its evidence", () => {
  const html = render(Guarantees, { props: { items, picture } }).html;
  expect(html).toContain(">Local by default.</h2>");
  expect(html.match(/class="tv-guarantees__item"/g)).toHaveLength(4);
  for (const item of items) {
    expect(html).toContain(`>${item.statement}</dt>`);
    expect(html).toContain(`>${item.evidence}</dd>`);
  }
});

test("statements are a description list so each term pairs with its evidence", () => {
  const html = render(Guarantees, { props: { items, picture } }).html;
  expect(html).toContain('<dl class="tv-guarantees__list"');
  expect(html).not.toContain("<h3");
});

test("the guarantees carry one lazy, sized, described photo above the statements (LP-16)", () => {
  const html = render(Guarantees, { props: { items, picture } }).html;
  const img = html.match(/<img [^>]*>/)?.[0] ?? "";
  expect(html.match(/<img /g)).toHaveLength(1);
  expect(img).toContain('loading="lazy"');
  expect(img).toContain('width="800"');
  expect(img).toContain('alt="A rack of servers with ordered cabling in cool light"');
  expect(html.indexOf("<img ")).toBeLessThan(html.indexOf("tv-guarantees__list"));
});
