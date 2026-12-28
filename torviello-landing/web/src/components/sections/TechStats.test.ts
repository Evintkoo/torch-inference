// Copyright (c) 2026 Torviello.
// LP-17: verdicts (ratio, one-sided p), fault injection, reproduction and limits.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import TechStats from "./TechStats.svelte";

const report = parseReport(structuredClone(fixture));
const sha256 = "ab".repeat(32);
const html = render(TechStats, { props: { report, sha256 } }).html;

test("a verdict row per workload and concurrency with ratio, p and outcome", () => {
  expect(html.match(/tv-tech__verdict"/g)).toHaveLength(6);
  expect(html).toContain(">0.60<");
  expect(html).toContain(">1.20<");
  expect(html).toContain(">0.012<");
  expect(html).toContain('data-outcome="win"');
  expect(html).toContain('data-outcome="loss"');
  expect(html).toContain('data-outcome="tie"');
});

test("fault rows show the edit, the expectation, the observation and whether it tripped", () => {
  expect(html.match(/tv-tech__fault"/g)).toHaveLength(2);
  expect(html).toContain("Swap the model weights for random noise");
  expect(html).toContain("tripped");
});

test("an untripped fault is flagged as a failed proof, not hidden", () => {
  const raw = structuredClone(fixture) as any;
  raw.faults[0].tripped = false;
  const out = render(TechStats, { props: { report: parseReport(raw), sha256 } }).html;
  expect(out).toContain("NOT TRIPPED");
});

test("reproduction names the source file, the sha256 and the sync command", () => {
  expect(html).toContain("torviello-bench/evaluations/reports/2026-12-03-competitive-cpu/results.json");
  expect(html).toContain(sha256);
  expect(html).toContain("bun run scripts/sync-benchmark.ts");
});

test("limits from the data are listed", () => {
  expect(html).toContain("FIXTURE: synthetic numbers.");
});

test("the run's own summary sentence is shown", () => {
  expect(html).toContain("Run summary: FIXTURE headline (synthetic data, not a real result).");
});

test("the latency chart pairs the engine with the fastest rival for every comparison", () => {
  expect(html).toContain("tv-chart__finding");
  // The wide layout keeps every heading on one line, so one heading is one comparison.
  const wide = html.match(/<svg[^>]*data-layout="wide"[\s\S]*?<\/svg>/)![0];
  expect(wide.match(/class="tv-chart__group[ "]/g)).toHaveLength(6);
  expect(html).toContain("milliseconds");
  expect(html).toContain("log scale");
  expect(html).not.toContain("model only, not a server");
});

test("the verdict table is inside a collapsible block", () => {
  expect(html).toContain("<details");
  expect(html).toContain("Show the exact numbers");
});
