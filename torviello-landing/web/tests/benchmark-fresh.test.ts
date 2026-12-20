// Copyright (c) 2026 Torviello.
// LP-23: the landing and benchmark pages show the newest competitive report.
// A new `*-competitive-cpu*/results.json` committed without resyncing fails here;
// `just bench-publish <results.json>` does the resync and opens the PR.
import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dir, "..", "..", "..");
const REPORTS = join(ROOT, "torviello-bench", "evaluations", "reports");
const SYNCED = join(import.meta.dir, "..", "src", "content", "benchmark-results.json");

function newestCompetitiveReport(): string {
  const dirs = readdirSync(REPORTS)
    .filter((d) => /^\d{4}-\d{2}-\d{2}-competitive-cpu$/.test(d) && existsSync(join(REPORTS, d, "results.json")))
    .sort();
  return join(REPORTS, dirs.at(-1)!, "results.json");
}

test("the landing's benchmark data is the newest plain competitive-cpu report, byte for byte", () => {
  const newest = readFileSync(newestCompetitiveReport());
  const shown = readFileSync(SYNCED);
  const sha = (b: Uint8Array): string => createHash("sha256").update(b).digest("hex");
  expect(sha(shown)).toBe(sha(newest));
});
