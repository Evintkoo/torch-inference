/* Copyright (c) 2026 Torviello. */
// LP3-07 (specifications/landing-3d-redesign.md): the hero drawing is a lazy
// chunk of at most 8 kB gzip, and the landing page loads neither three.js nor a
// hero image. Hermetic: a real Vite build into its own directory, read back.
import { afterAll, beforeAll, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { gzipSync } from "node:zlib";

import { syncBenchmark } from "../../web/scripts/sync-benchmark";

const WEB = join(resolve(import.meta.dir, "../.."), "web");
const OUT = join(WEB, "dist-chunk");
const DATA_DIR = mkdtempSync(join(tmpdir(), "tv-chunk-bench-"));
let assets: string[] = [];

beforeAll(() => {
  syncBenchmark(join(WEB, "tests", "fixtures", "benchmark-results.fixture.json"), DATA_DIR);
  const built = spawnSync(Bun.which("bun") as string, ["run", "build", "--outDir", "dist-chunk", "--emptyOutDir"], {
    cwd: WEB,
    encoding: "utf8",
    env: { ...process.env, BENCHMARK_RESULTS_DIR: DATA_DIR },
  });
  if (built.status !== 0) throw new Error(`build failed: ${built.stderr}`);
  assets = readdirSync(join(OUT, "assets"));
}, 120_000);

afterAll(() => {
  rmSync(OUT, { recursive: true, force: true });
  rmSync(DATA_DIR, { recursive: true, force: true });
});

test("the engine drawing is its own chunk of at most 8 kB gzip", () => {
  const chunks = assets.filter((name) => /^EngineStack-.*\.(js|css)$/.test(name));
  expect(chunks.some((name) => name.endsWith(".js"))).toBe(true);
  const bytes = chunks.reduce((sum, name) => sum + gzipSync(readFileSync(join(OUT, "assets", name))).length, 0);
  expect(bytes).toBeLessThanOrEqual(8 * 1024);
});

test("the build carries no three.js scene and no hero photograph", () => {
  expect(assets.filter((name) => /hero-scene|lic-hero/.test(name))).toEqual([]);
});
