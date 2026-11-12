// Copyright (c) 2026 Torviello.
// LP-16 / ticket 0055: every image under assets/landing has a provenance
// manifest entry with an allowed license id. Run: bun test torviello-media/tests/unit
import { expect, test } from "bun:test";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const dir = join(import.meta.dir, "../../assets/landing");
const IMAGE = /\.(jpe?g|webp|png|svg|avif)$/i;
const ALLOWED = ["CC0-1.0", "Unsplash", "Pexels", "Pixabay", "LicenseRef-project-original"];
const THIRD_PARTY = ["CC0-1.0", "Unsplash", "Pexels", "Pixabay"];

interface Entry {
  id: string;
  files: string[];
  license: string;
  licenseUrl?: string;
  sourceUrl?: string;
  author?: string;
  retrieved?: string;
  originalWidth?: number;
  originalHeight?: number;
  processing?: string;
}
const manifest: { entries: Entry[] } = JSON.parse(readFileSync(join(dir, "provenance.json"), "utf8"));
const files = readdirSync(dir).filter((f) => IMAGE.test(f) && statSync(join(dir, f)).isFile());

test("every image file under assets/landing is covered by a manifest entry", () => {
  const covered = new Set(manifest.entries.flatMap((e) => e.files));
  expect(files.filter((f) => !covered.has(f))).toEqual([]);
});

test("every manifest file exists and is listed once", () => {
  const listed = manifest.entries.flatMap((e) => e.files);
  expect(new Set(listed).size).toBe(listed.length);
  expect(listed.filter((f) => !files.includes(f))).toEqual([]);
});

test("every entry uses an allowed license id", () => {
  for (const e of manifest.entries) expect(ALLOWED).toContain(e.license);
});

test("third-party entries carry full provenance", () => {
  const third = manifest.entries.filter((e) => THIRD_PARTY.includes(e.license));
  expect(third.length).toBeGreaterThanOrEqual(5);
  for (const e of third) {
    expect(e.sourceUrl).toMatch(/^https:\/\//);
    expect(e.licenseUrl).toMatch(/^https:\/\//);
    expect(e.author?.length).toBeGreaterThan(1);
    expect(e.retrieved).toMatch(/^\d{4}-\d{2}-\d{2}$/);
    expect(e.originalWidth).toBeGreaterThan(0);
    expect(e.originalHeight).toBeGreaterThan(0);
    expect(e.processing?.length).toBeGreaterThan(10);
  }
});

test("a file with a disallowed license id would be rejected (the check can fail)", () => {
  expect(ALLOWED).not.toContain("CC-BY-SA-4.0");
  expect(ALLOWED).not.toContain("CC-BY-NC-4.0");
});
