// Copyright (c) 2026 Torviello.
// Landing redesign (LP-04, AC-LP-4, ticket 0041) — the proof band shows
// pending metric slots and claims no numbers.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import ProofBand from "./ProofBand.svelte";

const metrics = [{ label: "p99 latency" }, { label: "Throughput" }, { label: "Cold start" }];

const picture = {
  src: "/lic.jpg",
  width: 800,
  height: 1000,
  alt: "A rack of servers with ordered cabling in cool light",
  sources: [{ type: "image/webp", srcset: "/lic-sm.webp 400w, /lic.webp 800w" }],
} as const;

test("the proof band heads itself and renders one slot per metric", () => {
  const html = render(ProofBand, { props: { metrics, picture } }).html;
  expect(html).toContain(">Numbers, not claims.</h2>");
  expect(html.match(/tv-proof__slot"/g)).toHaveLength(3);
  expect(html).toContain(">p99 latency</dt>");
  expect(html).toContain(">Throughput</dt>");
  expect(html).toContain(">Cold start</dt>");
});

test("every slot marks its value pending and renders an em-dash, never digits", () => {
  const html = render(ProofBand, { props: { metrics, picture } }).html;
  expect(html.match(/tv-proof__value" data-pending="true">—</g)).toHaveLength(3);
  expect(html.match(/First benchmark pending/g)).toHaveLength(3);
  expect(html.match(/tv-proof__value"[^>]*>[^<]*\d[^<]*</g)).toBeNull();
});

test("the footnote states no number is claimed before the benchmark publishes", () => {
  const html = render(ProofBand, { props: { metrics, picture } }).html;
  expect(html).toContain(
    "No performance number is claimed until the first benchmark run publishes",
  );
});

test("the proof band carries one lazy, sized, described photo and still claims no number (LP-16)", () => {
  const html = render(ProofBand, { props: { metrics, picture } }).html;
  const img = html.match(/<img [^>]*>/)?.[0] ?? "";
  expect(html.match(/<img /g)).toHaveLength(1);
  expect(img).toContain('loading="lazy"');
  expect(img).toContain('height="1000"');
  expect(img).toMatch(/ alt="[^"]{20,}"/);
  expect(html.match(/tv-proof__value"[^>]*>[^<]*\d[^<]*</g)).toBeNull();
});

// LP-17: with benchmark data the band shows derived counts and links to the report.
import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { proofSummary } from "../../content/benchmark-derive";
import { parseReport } from "../../content/benchmark-report";

test("with benchmark data the band shows the derived headline, three counts, the label and the report link", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, picture, summary } }).html;
  expect(html).toContain("Faster in 2 of 6 comparisons, level in 2, slower in 2.");
  expect(html.match(/tv-proof__slot"/g)).toHaveLength(3);
  expect(html).toContain("LOCAL-ONLY");
  expect(html).toContain('href="./benchmark/"');
  expect(html).toContain(">Read the benchmark report<");
  expect(html).not.toContain("data-pending");
  expect(html).not.toContain("First benchmark pending");
});

test("a band with a loss-only summary still shows a link and no win wording", () => {
  const raw = structuredClone(fixture) as any;
  for (const v of raw.verdicts) { v.beat = false; v.ratio = 0.5; }
  raw.summary.cells_beat = 0;
  const html = render(ProofBand, { props: { metrics, picture, summary: proofSummary(parseReport(raw)) } }).html;
  expect(html).toContain("Faster in 0 of 6 comparisons");
  expect(html).toContain("slower in 6");
});

test("the tally strip draws one decorative cell per test, faster first, and the counts key it (LP-18)", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, picture, summary } }).html;
  const strip = html.slice(html.indexOf('class="tv-proof__tally"'), html.indexOf('class="tv-proof__headline"'));
  expect(strip).toContain('aria-hidden="true"');
  expect([...strip.matchAll(/tv-proof__cell" data-outcome="(\w+)"/g)].map((m) => m[1])).toEqual([
    "win", "win", "tie", "tie", "loss", "loss",
  ]);
  expect([...html.matchAll(/tv-proof__slot" data-outcome="(\w+)"/g)].map((m) => m[1])).toEqual(["win", "tie", "loss"]);
  expect(html).toContain("tv-proof__visual--tallied");
});

test("without benchmark data there is no tally strip and the photograph keeps its frame", () => {
  const html = render(ProofBand, { props: { metrics, picture } }).html;
  expect(html).not.toContain("tv-proof__tally");
  expect(html).not.toContain("tv-proof__visual--tallied");
});
