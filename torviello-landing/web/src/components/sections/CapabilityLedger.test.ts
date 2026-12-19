// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-03 superseded, AC-LP-12).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import CapabilityLedger from "./CapabilityLedger.svelte";

const rows = [
  { route: "POST /classify", purpose: "Image classification with ordered top-k results.", status: "implemented" },
  { route: "POST /tts", purpose: "Text to speech, with a streaming variant.", status: "specified" },
];
const contractHref = "https://github.com/Evintkoo/torch-inference/blob/main/torviello-engine/contracts/openapi.yaml";
const props = {
  rows,
    contract: { label: "Read the contract", href: contractHref, icon: "book-open", external: true },
} as const;

test("the ledger is the product section with a heading and one row per route group", () => {
  const html = render(CapabilityLedger, { props }).html;
  expect(html).toContain('id="product"');
  expect(html).toContain(">What it serves.</h2>");
  expect(html.match(/class="tv-ledger__row"/g)).toHaveLength(2);
  expect(html).toContain(">POST /classify</code>");
});

test("every row carries a status in words and in a data attribute, not color alone", () => {
  const html = render(CapabilityLedger, { props }).html;
  expect(html).toContain('data-status="implemented"');
  expect(html).toContain('data-status="specified"');
  expect(html).toContain(">Implemented</p>");
  expect(html).toContain(">In the contract</p>");
});

test("a legend defines both statuses and the contract link is a safe external", () => {
  const html = render(CapabilityLedger, { props }).html;
  expect(html).toContain("served by the engine today");
  expect(html).toContain("not yet built");
  const link = html.slice(html.indexOf("tv-button--ghost"), html.indexOf(">Read the contract</a>"));
  expect(link).toContain(contractHref);
  expect(link).toContain('rel="noopener noreferrer"');
});

test("the ledger claims no performance figures", () => {
  const html = render(CapabilityLedger, { props }).html;
  expect(html).not.toMatch(/\d+\s?(ms|%|x|rps|req)/i);
});

test("the ledger has no photograph and counts its own rows (every mark means something)", () => {
  const html = render(CapabilityLedger, { props }).html;
  expect(html).not.toContain("<img ");
  const count = html.match(/<p class="tv-ledger__count"[^>]*>(.*?)<\/p>/s)?.[1].replace(/<!--.*?-->/g, "") ?? "";
  expect(count).toContain("<strong>1</strong> of 2 routes implemented");
  expect(count).toContain("1 in the contract");
});
