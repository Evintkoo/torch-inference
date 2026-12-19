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


test("the section heads itself and renders each statement with its evidence", () => {
  const html = render(Guarantees, { props: { items } }).html;
  expect(html).toContain(">Local by default.</h2>");
  expect(html.match(/class="tv-guarantees__item"/g)).toHaveLength(4);
  for (const item of items) {
    expect(html).toContain(`>${item.statement}</dt>`);
    expect(html).toContain(`>${item.evidence}</dd>`);
  }
});

test("statements are a description list so each term pairs with its evidence", () => {
  const html = render(Guarantees, { props: { items } }).html;
  expect(html).toContain('<dl class="tv-guarantees__list"');
  expect(html).not.toContain("<h3");
});

test("the guarantees carry no photograph: the statements and their evidence are the content", () => {
  const html = render(Guarantees, { props: { items } }).html;
  expect(html).not.toContain("<img ");
});
