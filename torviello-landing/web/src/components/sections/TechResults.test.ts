// Copyright (c) 2026 Torviello.
// LP-21: the results are charts; the exact numbers stay in a collapsible table.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { fmtMb, fmtMs, fmtRps } from "../../content/benchmark-derive";
import { parseReport } from "../../content/benchmark-report";
import TechResults from "./TechResults.svelte";

const report = parseReport(structuredClone(fixture));
const html = render(TechResults, { props: { report } }).html;
const figures = html.match(/<figure[^>]*data-chart/g)!.length;

test("one story and one chart per test, plus memory, start-up and size", () => {
  expect(figures).toBe(report.workloads.length + 3);
  expect(html.match(/role="img"/g)).toHaveLength(figures * 2);
  expect(html.match(/<article[^>]*data-workload/g)).toHaveLength(report.workloads.length);
});

test("each chart has its finding as text", () => {
  expect(html.match(/tv-chart__finding/g)).toHaveLength(figures);
  expect(html).toContain("the engine gives 264 answers per second");
});

test("every plotted throughput figure is a figure in the report", () => {
  const plotted = [...html.matchAll(/class="tv-chart__value[^"]*"[^>]*>([^<]+)</g)].map((m) => m[1]!);
  expect(plotted.length).toBeGreaterThan(0);
  const known = new Set(
    report.cells.flatMap((c) => [fmtRps(c.median.rps), fmtMb(c.rss_peak_mb), fmtMs(c.cold_start_ms), fmtMb(c.artifact_mb)]),
  );
  for (const p of plotted) expect({ p, known: known.has(p) }).toEqual({ p, known: true });
});

test("the model-only limit stands apart from the rivals, on a linear axis", () => {
  expect(html).toContain("model only, not a server");
  expect(html).toContain('data-tone="ceiling"');
  const stories = html.slice(0, html.indexOf('data-family="footprint"'));
  expect(stories).not.toContain('data-row="torch-raw"');
  expect(stories).toContain("it is a ceiling and not a rival");
  expect(stories).toContain("linear scale from zero");
  expect(html).not.toContain("log scale");
});

test("a parity-rejected contender is not charted and the page says so", () => {
  expect(html).toContain("Not charted: LitServe");
  expect(html).toContain('data-parity="reject"');
});

test("the memory note says what the engine row is and that no-server runners report none", () => {
  expect(html).toContain("TorchScript build plus libtorch");
  expect(html).toContain("report no memory and no start-up");
});

test("the local-only label, date and host stay beside the charts", () => {
  expect(html).toContain("LOCAL-ONLY");
  expect(html).toContain(report.date);
  expect(html).toContain(report.host.chip);
});

test("the exact numbers sit in a collapsible block with a table row for every cell", () => {
  expect(html).toContain("<details");
  expect(html).toContain("Show the exact numbers");
  expect(html.match(/<table/g)).toHaveLength(report.workloads.length);
  expect(html.match(/tv-tech__cell"/g)).toHaveLength(report.cells.length);
  expect(html).toContain('data-engine="true"');
});

test("no list markup is used for the results", () => {
  expect(html).not.toContain("<ul");
  expect(html).not.toContain("<ol");
});
