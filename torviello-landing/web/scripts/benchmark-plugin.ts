/* Copyright (c) 2026 Torviello. */
/**
 * Vite plugin: the build-time gate for the benchmark data (spec LP-17).
 *
 * Exposes `virtual:benchmark-report` ({ report, sha256 }) read from
 * src/content/benchmark-results.json after verifying its recorded sha256 and
 * validating it against the torviello.bench.compete/1 contract. An absent,
 * tampered or invalid file throws, which fails `vite build` and the dev
 * server alike: there is no empty-page or placeholder fallback.
 * BENCHMARK_RESULTS_DIR overrides the directory (tests build against a
 * temporary synced copy; nothing synthetic is ever written into src/).
 */
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

import { loadBenchmarkSource, RESULTS_FILE, sha256Of } from "../src/content/benchmark-source";

const VIRTUAL = "virtual:benchmark-report";
const RESOLVED = `\0${VIRTUAL}`;
const DEFAULT_DIR = resolve(dirname(fileURLToPath(import.meta.url)), "..", "src", "content");

export function benchmarkReport(): Plugin {
  const dir = process.env.BENCHMARK_RESULTS_DIR ? resolve(process.env.BENCHMARK_RESULTS_DIR) : DEFAULT_DIR;
  return {
    name: "torviello-benchmark-report",
    buildStart() {
      // Fail fast on every build, even before the virtual module is requested.
      loadBenchmarkSource(dir);
    },
    resolveId(id) {
      return id === VIRTUAL ? RESOLVED : null;
    },
    load(id) {
      if (id !== RESOLVED) return null;
      loadBenchmarkSource(dir);
      const bytes = readFileSync(join(dir, RESULTS_FILE));
      this.addWatchFile(join(dir, RESULTS_FILE));
      return `export default ${JSON.stringify({ report: JSON.parse(new TextDecoder().decode(bytes)), sha256: sha256Of(bytes) })};`;
    },
  };
}
