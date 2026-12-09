/* Copyright (c) 2026 Torviello. */
/**
 * Copy a competitive-benchmark results.json into the landing content directory.
 *
 * Usage (from web/): bun run scripts/sync-benchmark.ts <results.json>
 *
 * The file is validated against the torviello.bench.compete/1 contract before
 * anything is written, copied byte for byte to src/content/benchmark-results.json
 * and its sha256 is recorded in src/content/benchmark-results.sha256. The
 * production build refuses to run without both (spec LP-17).
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { parseBytes, RESULTS_FILE, SHA_FILE, sha256Of } from "../src/content/benchmark-source";

const out = (line: string): void => void process.stdout.write(`${line}\n`);

export const CONTENT_DIR = resolve(dirname(fileURLToPath(import.meta.url)), "..", "src", "content");

/** Validate `source`, copy it into `destDir`, record the sha256 and return it. */
export function syncBenchmark(source: string, destDir: string = CONTENT_DIR): string {
  let bytes: Uint8Array;
  try {
    bytes = readFileSync(source);
  } catch {
    throw new Error(`sync-benchmark: cannot read ${source}`);
  }
  parseBytes(bytes, source);
  const sha = sha256Of(bytes);
  mkdirSync(destDir, { recursive: true });
  writeFileSync(join(destDir, RESULTS_FILE), bytes);
  writeFileSync(join(destDir, SHA_FILE), `${sha}  ${RESULTS_FILE}\n`);
  return sha;
}

if (import.meta.main) {
  const source = process.argv[2];
  if (!source) {
    process.stderr.write("usage: bun run scripts/sync-benchmark.ts <results.json>\n");
    process.exit(2);
  }
  try {
    const sha = syncBenchmark(resolve(source));
    out(`sync-benchmark: ${RESULTS_FILE} synced, sha256 ${sha}`);
  } catch (error) {
    process.stderr.write(`${(error as Error).message}\n`);
    process.exit(1);
  }
}
