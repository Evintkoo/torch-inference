// Copyright (c) 2026 Torviello.
// What more than one screen needs is written once, in the design unit.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dir, "../../../..");
const sources = ["torviello-design/src", "torviello-serve/web/src"].flatMap((folder) =>
  [...new Bun.Glob("**/*.{svelte,ts,css}").scanSync(join(root, folder))].map((file) => `${folder}/${file}`));
const holding = (pattern: RegExp) => sources.filter((file) => pattern.test(readFileSync(join(root, file), "utf8"))).toSorted();

for (const [what, pattern, place] of [
  ["copying to the clipboard", /navigator\.clipboard/, "torviello-design/src/lib/copy.ts"],
  ["the clock", /new Intl\.DateTimeFormat/, "torviello-design/src/lib/clock.ts"],
  ["the look of what went wrong", /\.(why|tv-alert)\s*\{/, "torviello-design/src/typography/type.css"],
  ["the look of a screen's bar", /(^|\s|\()(h1|\.space|\.tv-screen__space)\)?\s*[,{]/m, "torviello-design/src/layout/AppScreen.svelte"],
] as const) {
  test(`${what} is in one place`, () => {
    // headings of the document and of long text are their own matter, not a bar
    const found = holding(pattern).filter((file) => what !== "the look of a screen's bar" || !/\/(styles|typography)\//.test(file));
    expect(found).toEqual([place]);
  });
}
