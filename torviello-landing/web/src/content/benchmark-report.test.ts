// Copyright (c) 2026 Torviello.
// LP-17: the loader rejects anything that is not exactly the declared
// results contract, so a page can never render a half-valid or invented number.
import { expect, test } from "bun:test";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "./benchmark-report";

const clone = (): any => structuredClone(fixture);

test("the synthetic fixture parses and keeps its shape", () => {
  const report = parseReport(clone());
  expect(report.label).toBe("LOCAL-ONLY");
  expect(report.workloads.length).toBe(3);
  expect(report.verdicts.length).toBe(6);
  expect(report.contenders.filter((c) => c.excluded !== null)).toHaveLength(1);
});

test("a missing field is rejected with its path", () => {
  const raw = clone();
  delete raw.host.chip;
  expect(() => parseReport(raw)).toThrow(/host\.chip/);
});

test("an extra field is rejected with its path", () => {
  const raw = clone();
  raw.cells[0].surprise = 1;
  expect(() => parseReport(raw)).toThrow(/cells\[0\].*surprise/);
});

test("NaN, Infinity and strings where numbers belong are rejected", () => {
  for (const bad of [Number.NaN, Number.POSITIVE_INFINITY, "12"]) {
    const raw = clone();
    raw.cells[1].median.rps = bad;
    expect(() => parseReport(raw)).toThrow(/cells\[1\]\.median\.rps/);
  }
});

test("a wrong schema id or label is rejected", () => {
  const a = clone();
  a.schema = "other/1";
  expect(() => parseReport(a)).toThrow(/schema/);
  const b = clone();
  b.label = "PRODUCTION";
  expect(() => parseReport(b)).toThrow(/label/);
});

test("references must resolve: unknown workload or contender is rejected", () => {
  const a = clone();
  a.cells[0].workload = "nope";
  expect(() => parseReport(a)).toThrow(/unknown workload/);
  const b = clone();
  b.verdicts[0].fastest_rival = "nope";
  expect(() => parseReport(b)).toThrow(/unknown contender/);
});

test("the summary must agree with the verdicts", () => {
  const raw = clone();
  raw.summary.cells_beat = 5;
  expect(() => parseReport(raw)).toThrow(/cells_beat/);
});

test("a beat verdict whose ratio is not above 1 is contradictory", () => {
  const raw = clone();
  const v = raw.verdicts.find((x: any) => !x.beat);
  v.beat = true;
  v.ratio = 0.5;
  raw.summary.cells_beat += 1;
  expect(() => parseReport(raw)).toThrow(/ratio/);
});

test("non-objects are rejected", () => {
  expect(() => parseReport(null)).toThrow(/report/);
  expect(() => parseReport([])).toThrow(/report/);
});
