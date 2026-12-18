// Copyright (c) 2026 Torviello.
// LP-17: build-side loader. Reads the synced results file, checks it against
// its recorded sha256 and validates it. Throws (failing the build) when the
// file is absent, tampered with or invalid: there is no empty-page fallback.
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { parseReport, type BenchmarkReport } from "./benchmark-report";

export const RESULTS_FILE = "benchmark-results.json";
export const SHA_FILE = "benchmark-results.sha256";

export function sha256Of(bytes: Uint8Array): string {
  return createHash("sha256").update(bytes).digest("hex");
}

export function parseBytes(bytes: Uint8Array, from: string): BenchmarkReport {
  let raw: unknown;
  try {
    raw = JSON.parse(new TextDecoder().decode(bytes));
  } catch {
    throw new Error(`benchmark results at ${from} are not valid JSON`);
  }
  return parseReport(raw);
}

export function loadBenchmarkSource(dir: string): BenchmarkReport {
  const file = join(dir, RESULTS_FILE);
  const shaFile = join(dir, SHA_FILE);
  if (!existsSync(file) || !existsSync(shaFile)) {
    throw new Error(
      `benchmark results are absent (${file}). Run: bun run scripts/sync-benchmark.ts <path to results.json>`,
    );
  }
  const bytes = readFileSync(file);
  const recorded = readFileSync(shaFile, "utf8").trim().split(/\s+/)[0];
  if (recorded !== sha256Of(bytes)) {
    throw new Error(`benchmark results do not match the recorded sha256 in ${shaFile}; re-run sync-benchmark`);
  }
  return parseBytes(bytes, file);
}
