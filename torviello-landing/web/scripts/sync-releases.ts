/* Copyright (c) 2026 Torviello. */
/**
 * Write the published releases into src/content/releases.json, and their notes as
 * HTML into src/content/release-notes.json (TD-08).
 *
 * Usage (from web/):
 *   gh api "repos/Evintkoo/torch-inference/releases?per_page=100" | bun run scripts/sync-releases.ts
 *
 * An answer that is not a list of releases exits 1 and leaves the file alone.
 */
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { parseReleases } from "../src/content/releases";
import { renderNotes } from "./release-notes";

const write = (name: string, data: unknown): void =>
  writeFileSync(fileURLToPath(new URL(`../src/content/${name}.json`, import.meta.url)), `${JSON.stringify(data, null, 2)}\n`);

try {
  const raw = JSON.parse(await Bun.stdin.text());
  const entries = parseReleases(raw);
  const notes = entries.map(({ version }) => {
    const body = raw.find((release: { tag_name: string }) => release.tag_name === `v${version}`).body;
    return [version, renderNotes(String(body ?? ""))];
  });
  write("releases", entries);
  write("release-notes", Object.fromEntries(notes));
  process.stdout.write(`sync-releases: ${entries.length} releases, newest v${entries[0]!.version}\n`);
} catch (error) {
  process.stderr.write(`sync-releases: ${(error as Error).message}\n`);
  process.exit(1);
}
