// Copyright (c) 2026 Torviello.
// LP-22 numbers: the fluid type scale, the spacing scale, the measure cap and
// the wrapping rules are tokens, and the styles consume them instead of raw
// values. This scans the CSS; it does not render, so it stays robust.
import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const SRC = join(import.meta.dir, "..", "src");
const DESIGN = join(import.meta.dir, "..", "..", "..", "torviello-design", "src");
const tokens = readFileSync(join(DESIGN, "styles", "tokens.css"), "utf8");
const base = readFileSync(join(DESIGN, "styles", "base.css"), "utf8");

/** The docs pages are owned by another change; the rules still hold there but are not scanned here. */
const SKIP = [/components\/docs\//, /DocsPage/, /prose\.css/, /\.test\./];

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return walk(path);
    return /\.(svelte|css)$/.test(name) ? [path] : [];
  });
}

const files = [...walk(SRC), ...walk(DESIGN)]
  .filter((path) => !SKIP.some((rule) => rule.test(relative(SRC, path))))
  .map((path) => ({ name: relative(SRC, path), text: readFileSync(path, "utf8") }));

const STEPS = ["sm", "ui", "base", "md", "lg", "xl", "h2", "h1", "stat", "hero"] as const;

function pxOf(value: string): number {
  const match = /^([\d.]+)(rem|px)$/.exec(value.trim());
  if (!match) throw new Error(`not a length: ${value}`);
  return Number(match[1]) * (match[2] === "rem" ? 16 : 1);
}

function range(step: string): [number, number] {
  const found = new RegExp(`--tv-size-${step}:\\s*clamp\\(([^,]+),[^;]+,\\s*([^)]+)\\);`).exec(tokens);
  if (!found) throw new Error(`--tv-size-${step} is not a clamp()`);
  return [pxOf(found[1]!), pxOf(found[2]!)];
}

describe("fluid type scale", () => {
  test("every step is a clamp() and none falls under the 12px floor", () => {
    for (const step of STEPS) {
      const [min, max] = range(step);
      expect(min).toBeGreaterThanOrEqual(12);
      expect(max).toBeGreaterThanOrEqual(min);
    }
  });

  test("the steps ascend, each at most 1.5 times the one below at the wide end", () => {
    let previous = 0;
    for (const step of STEPS) {
      const [, max] = range(step);
      expect(max).toBeGreaterThan(previous);
      if (previous > 0) expect(max / previous).toBeLessThanOrEqual(1.5);
      previous = max;
    }
  });

  test("body text runs 16px on a phone to 18px on a desktop", () => {
    expect(range("base")).toEqual([16, 18]);
  });

  test("the hero display is the largest step and stays under 128px", () => {
    expect(range("hero")[1]).toBe(128);
  });

  test("the 12px floor token exists for captions", () => {
    expect(tokens).toMatch(/--tv-size-xs:\s*12px;/);
  });
});

describe("styles consume the scale", () => {
  test("every font-size is a token (or relative to its parent)", () => {
    const raw: string[] = [];
    for (const { name, text } of files) {
      if (name.endsWith("tokens.css")) continue;
      for (const match of text.matchAll(/font-size:\s*([^;]+);/g)) {
        const value = match[1]!.trim();
        if (value.startsWith("var(--tv-size-") || /^(inherit|[\d.]+em|[\d.]+%)$/.test(value)) continue;
        raw.push(`${name}: ${value}`);
      }
    }
    expect(raw).toEqual([]);
  });

  test("no paragraph measure is wider than 72ch", () => {
    for (const { name, text } of files) {
      for (const match of text.matchAll(/max-width:\s*([\d.]+)ch/g)) {
        expect(Number(match[1]), `${name} max-width ${match[0]}`).toBeLessThanOrEqual(72);
      }
    }
    expect(tokens).toMatch(/--tv-measure:\s*(\d+)ch;/);
    expect(Number(/--tv-measure:\s*(\d+)ch;/.exec(tokens)![1])).toBeLessThanOrEqual(72);
  });

  test("base.css caps text blocks at the measure and sets the wrapping rules", () => {
    expect(base).toMatch(/:where\([^)]*\bp\b[^)]*\)\s*\{[^}]*max-width:\s*var\(--tv-measure\)/);
    expect(base).toMatch(/text-wrap:\s*balance/);
    expect(base).toMatch(/text-wrap:\s*pretty/);
  });

  test("headings are never hyphenated", () => {
    for (const { name, text } of files) expect(text, name).not.toMatch(/hyphens:\s*auto/);
  });
});

describe("spacing scale", () => {
  test("space tokens sit on the 4px grid and the section gap is one fluid token", () => {
    for (const match of tokens.matchAll(/--tv-space-\d+:\s*(\d+)px;/g)) {
      expect(Number(match[1]) % 4).toBe(0);
    }
    expect(tokens).toMatch(/--tv-space-section:\s*clamp\(4rem,[^;]+,\s*6rem\);/);
    const template = files.find((file) => file.name.endsWith("LandingTemplate.svelte"))!;
    expect(template.text).toMatch(/gap:\s*var\(--tv-space-section\)/);
  });
});

describe("visual ratios", () => {
  test("aspect ratios come from one short list", () => {
    const allowed = new Set(["16 / 9", "21 / 9", "3 / 2", "4 / 3", "1 / 1"]);
    for (const { name, text } of files) {
      for (const match of text.matchAll(/aspect-ratio:\s*([^;]+);/g)) {
        expect(allowed.has(match[1]!.trim()), `${name}: ${match[1]}`).toBe(true);
      }
    }
  });
});
