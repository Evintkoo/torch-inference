// Copyright (c) 2026 Torviello.
// LP-21: the pure scale and tick helpers behind the technical charts.
import { expect, test } from "bun:test";

import { formatTick, linearScale, linearTicks, logScale, logTicks, niceLogDomain } from "./chart-scale";

test("a log scale maps 1..100k monotonically from 0 to 1", () => {
  const s = logScale(1, 100_000);
  const xs = [1, 10, 100, 1000, 10_000, 100_000].map((v) => s.pos(v));
  expect(xs[0]).toBe(0);
  expect(xs[5]).toBe(1);
  for (let i = 1; i < xs.length; i += 1) expect(xs[i]!).toBeGreaterThan(xs[i - 1]!);
  expect(s.pos(100)).toBeCloseTo(0.4, 10);
});

test("a log scale clamps values outside the domain and non-positive values", () => {
  const s = logScale(1, 1000);
  expect(s.pos(0.001)).toBe(0);
  expect(s.pos(1e9)).toBe(1);
  expect(s.pos(0)).toBe(0);
  expect(s.pos(-5)).toBe(0);
  expect(s.pos(Number.NaN)).toBe(0);
});

test("a linear scale runs from zero and clamps", () => {
  const s = linearScale(200);
  expect(s.pos(0)).toBe(0);
  expect(s.pos(50)).toBe(0.25);
  expect(s.pos(900)).toBe(1);
  expect(s.pos(-1)).toBe(0);
});

test("the log domain is whole decades around every positive value and ignores zero and junk", () => {
  expect(niceLogDomain([70.7, 346_932, 0, Number.NaN, -3])).toEqual([10, 1_000_000]);
  expect(niceLogDomain([0.05, 3])).toEqual([0.01, 10]);
  expect(niceLogDomain([5, 5])).toEqual([1, 10]);
  expect(niceLogDomain([])).toEqual([1, 10]);
});

test("log ticks are the powers of ten inside the domain", () => {
  expect(logTicks(1, 100_000)).toEqual([1, 10, 100, 1000, 10_000, 100_000]);
  expect(logTicks(0.1, 100)).toEqual([0.1, 1, 10, 100]);
});

test("linear ticks are round numbers that reach past the largest value", () => {
  const t = linearTicks(793, 4);
  expect(t.ticks[0]).toBe(0);
  expect(t.hi).toBe(t.ticks.at(-1)!);
  expect(t.hi).toBeGreaterThanOrEqual(793);
  expect(t.ticks.length).toBeGreaterThanOrEqual(3);
  expect(linearTicks(0, 4).hi).toBeGreaterThan(0);
});

test("tick labels are short and exact for decades", () => {
  expect([0.1, 1, 10, 100, 1000, 10_000, 100_000, 1_000_000].map(formatTick)).toEqual([
    "0.1", "1", "10", "100", "1k", "10k", "100k", "1M",
  ]);
  expect(formatTick(1500)).toBe("1.5k");
});
