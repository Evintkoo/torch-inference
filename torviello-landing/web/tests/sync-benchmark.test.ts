// Copyright (c) 2026 Torviello.
// LP-17: the sync script validates before it copies, records the sha256, and
// the build-side loader refuses an absent, invalid or tampered source.
import { afterEach, beforeEach, expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { loadBenchmarkSource } from "../src/content/benchmark-source";
import { syncBenchmark } from "../scripts/sync-benchmark";

const FIXTURE = join(import.meta.dir, "fixtures", "benchmark-results.fixture.json");
let dir = "";
beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "tv-bench-"));
});
afterEach(() => rmSync(dir, { recursive: true, force: true }));

test("sync copies a valid file byte for byte and records its sha256", () => {
  const sha = syncBenchmark(FIXTURE, dir);
  const copied = readFileSync(join(dir, "benchmark-results.json"));
  expect(copied.equals(readFileSync(FIXTURE))).toBe(true);
  expect(sha).toBe(createHash("sha256").update(copied).digest("hex"));
  expect(readFileSync(join(dir, "benchmark-results.sha256"), "utf8")).toBe(
    `${sha}  benchmark-results.json\n`,
  );
});

test("sync refuses an invalid file and writes nothing", () => {
  const bad = join(dir, "bad.json");
  writeFileSync(bad, JSON.stringify({ schema: "x" }));
  const out = join(dir, "out");
  expect(() => syncBenchmark(bad, out)).toThrow(/benchmark results invalid/);
  expect(existsSync(join(out, "benchmark-results.json"))).toBe(false);
});

test("sync refuses malformed JSON and a missing file", () => {
  const bad = join(dir, "bad.json");
  writeFileSync(bad, "{nope");
  expect(() => syncBenchmark(bad, dir)).toThrow(/not valid JSON/);
  expect(() => syncBenchmark(join(dir, "absent.json"), dir)).toThrow(/cannot read/);
});

test("the build-side loader returns the report for a synced directory", () => {
  syncBenchmark(FIXTURE, dir);
  expect(loadBenchmarkSource(dir).label).toBe("LOCAL-ONLY");
});

test("the build-side loader fails when the data is absent (no silent empty page)", () => {
  expect(() => loadBenchmarkSource(dir)).toThrow(/absent.*sync-benchmark/s);
});

test("the build-side loader fails when the sha256 record does not match", () => {
  syncBenchmark(FIXTURE, dir);
  writeFileSync(join(dir, "benchmark-results.json"), readFileSync(FIXTURE, "utf8") + " ");
  expect(() => loadBenchmarkSource(dir)).toThrow(/sha256/);
});
