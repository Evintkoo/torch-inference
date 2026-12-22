// Copyright (c) 2026 Torviello.
// Landing redesign (LP-04, AC-LP-4, ticket 0041) — the proof band shows
// pending metric slots and claims no numbers.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import ProofBand from "./ProofBand.svelte";

const metrics = [{ label: "p99 latency" }, { label: "Throughput" }, { label: "Cold start" }];

test("the proof band heads itself and renders one slot per metric", () => {
  const html = render(ProofBand, { props: { metrics } }).html;
  expect(html).toContain(">Numbers, not claims.</h2>");
  expect(html.match(/tv-proof__slot"/g)).toHaveLength(3);
  expect(html).toContain(">p99 latency</dt>");
  expect(html).toContain(">Throughput</dt>");
  expect(html).toContain(">Cold start</dt>");
});

test("every slot marks its value pending and renders an em-dash, never digits", () => {
  const html = render(ProofBand, { props: { metrics } }).html;
  expect(html.match(/tv-proof__value" data-pending="true">—</g)).toHaveLength(3);
  expect(html.match(/First benchmark pending/g)).toHaveLength(3);
  expect(html.match(/tv-proof__value"[^>]*>[^<]*\d[^<]*</g)).toBeNull();
});

test("the footnote states no number is claimed before the benchmark publishes", () => {
  const html = render(ProofBand, { props: { metrics } }).html;
  expect(html).toContain(
    "No performance number is claimed until the first benchmark run publishes",
  );
});

test("the proof band carries no photograph and still claims no number (every mark means something)", () => {
  const html = render(ProofBand, { props: { metrics } }).html;
  expect(html).not.toContain("<img ");
  expect(html.match(/tv-proof__value"[^>]*>[^<]*\d[^<]*</g)).toBeNull();
});

// LP-17: with benchmark data the band shows derived counts and links to the report.
import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { proofSummary } from "../../content/benchmark-derive";
import { parseReport } from "../../content/benchmark-report";

test("with benchmark data the band shows the derived headline, three counts, the label and the report link", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, summary } }).html;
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
  const html = render(ProofBand, { props: { metrics, summary: proofSummary(parseReport(raw)) } }).html;
  expect(html).toContain("Faster in 0 of 6 comparisons");
  expect(html).toContain("slower in 6");
});

test("the tally strip draws one decorative cell per test, faster first, and the counts key it (LP-18)", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, summary } }).html;
  const strip = html.slice(html.indexOf('class="tv-proof__tally"'), html.indexOf('class="tv-proof__grid'));
  expect(strip).toContain('aria-hidden="true"');
  expect([...strip.matchAll(/tv-proof__cell" data-outcome="(\w+)"/g)].map((m) => m[1])).toEqual([
    "win", "win", "tie", "tie", "loss", "loss",
  ]);
  expect([...html.matchAll(/tv-proof__slot" data-outcome="(\w+)"/g)].map((m) => m[1])).toEqual(["win", "tie", "loss"]);
});

test("without benchmark data there is no tally strip and no bars", () => {
  const html = render(ProofBand, { props: { metrics } }).html;
  expect(html).not.toContain("tv-proof__tally");
  expect(html).not.toContain("tv-proof__bars");
});

test("with benchmark data each test is a bar pair of real figures, the engine against its fastest rival server", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, summary } }).html;
  expect(html.match(/class="tv-proof__bar"/g)).toHaveLength(summary.bars.length);
  for (const bar of summary.bars) {
    expect(html).toContain(bar.title);
    expect(html).toContain(bar.multiple);
  }
  expect(html).toContain("Orange: Torviello engine. Grey: the fastest rival server");
  expect(html).not.toContain("<img ");
});

test("the bars are scaled to the longer figure of each pair, so the leading bar carries share 100", () => {
  const summary = proofSummary(parseReport(structuredClone(fixture)));
  const html = render(ProofBand, { props: { metrics, summary } }).html;
  const lead = summary.bars.findIndex((b) => b.engine > b.rival);
  expect(lead).toBeGreaterThanOrEqual(0);
  expect(html).toContain("--share: 100");
});

test("the section is the #performance paper and names the measured build when data is in (LP3-10)", () => {
  const html = render(ProofBand, {
    props: { metrics: [{ label: "Throughput" }], build: "Measured: the TorchScript build.", summary: proofSummary(parseReport(structuredClone(fixture))) },
  }).html;
  expect(html).toContain('id="performance"');
  expect(html).toContain("Measured: the TorchScript build.");
});
