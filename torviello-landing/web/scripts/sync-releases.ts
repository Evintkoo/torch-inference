/* Copyright (c) 2026 Torviello. */
/**
 * Write the published releases into src/content/releases.json (TD-08).
 *
 * Usage (from web/):
 *   gh api "repos/Evintkoo/torch-inference/releases?per_page=100" | bun run scripts/sync-releases.ts
 *
 * An answer that is not a list of releases exits 1 and leaves the file alone.
 */
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { parseReleases } from "../src/content/releases";

try {
  const entries = parseReleases(JSON.parse(await Bun.stdin.text()));
  writeFileSync(fileURLToPath(new URL("../src/content/releases.json", import.meta.url)), `${JSON.stringify(entries, null, 2)}\n`);
  process.stdout.write(`sync-releases: ${entries.length} releases, newest v${entries[0]!.version}\n`);
} catch (error) {
  process.stderr.write(`sync-releases: ${(error as Error).message}\n`);
  process.exit(1);
}
