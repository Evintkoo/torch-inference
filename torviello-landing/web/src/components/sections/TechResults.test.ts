// Copyright (c) 2026 Torviello.
// LP-17: per-workload tables of rps/p50/p95/p99 per concurrency with run spread,
// memory, cold start, artifact size and parity.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import TechResults from "./TechResults.svelte";

const report = parseReport(structuredClone(fixture));
const html = render(TechResults, { props: { report } }).html;

test("one section per workload, each with a chart and a table", () => {
  expect(html.match(/tv-tech__workload"/g)).toHaveLength(3);
  expect(html.match(/<table/g)).toHaveLength(3);
  expect(html.match(/<figure/g)).toHaveLength(3);
});

test("a table row exists for every cell with its percentiles and spread", () => {
  expect(html.match(/tv-tech__cell"/g)).toHaveLength(report.cells.length);
  const c = report.cells[0]!;
  expect(html).toContain(String(c.median.p99_ms.toFixed(1)));
  expect(html).toContain("min 116");
});

test("memory, cold start and artifact size columns are present", () => {
  for (const h of ["RSS peak", "RSS idle", "Cold start", "Artifact", "Parity"]) expect(html).toContain(h);
});

test("a rejected parity cell is flagged and withheld from the chart ranking", () => {
  expect(html).toContain("reject");
  expect(html).toContain('data-parity="reject"');
  expect(html).toContain('data-tone="withheld"');
});

test("the engine row is marked", () => {
  expect(html).toContain('data-engine="true"');
});
