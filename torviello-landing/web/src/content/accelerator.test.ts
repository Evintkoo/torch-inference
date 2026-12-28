// Copyright (c) 2026 Torviello.
// LP-23: the Neural Engine figures are medians of the newest report, and a run
// that cannot carry a claim is refused.
import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { accelerator, acceleratorChart, acceleratorPair, measured } from "./accelerator";

const REPORTS = join(import.meta.dir, "..", "..", "..", "..", "torviello-bench", "evaluations", "reports");
const row = (arm: string, rps: number, errors = 0) => ({ round: 0, arm, clients: 2, rps, errors });

test("the page shows the newest accelerator report", () => {
  const newest = readdirSync(REPORTS, { recursive: true, encoding: "utf8" }).filter((path) => /accel-\d+\.\d+\.\d+\.json$/.test(path)).sort().at(-1)!;
  expect(newest).toContain(accelerator.date);
  expect(newest).toEndWith(`accel-${accelerator.version}.json`);
  expect(readFileSync(join(import.meta.dir, "accelerator.ts"), "utf8")).toContain(newest);
});

test("figures are medians; the 1.3.0 run gives 1,561 against 874", () => {
  expect(accelerator).toMatchObject({ engine: 1561.2, rival: 873.5, times: "1.8", win: true });
  expect(acceleratorChart(2).groups[0]!.rows.map((r) => r.text)).toEqual(["1,561", "874", "123"]);
});

test("no win is claimed when the rounds overlap", () => {
  const rows = [10, 20, 30].map((v) => row("engine-coreml", v)).concat([5, 6, 11].map((v) => row("fastapi-ort-coreml", v)));
  expect(acceleratorPair(rows, 2).win).toBe(false);
});

test("too few rounds or a failed request stop the build", () => {
  expect(() => measured([row("engine-coreml", 1)], "engine-coreml", 2)).toThrow("3 or more");
  expect(() => measured([1, 2, 3].map((v) => row("engine-coreml", v, 1)), "engine-coreml", 2)).toThrow("error-free");
});
