// Copyright (c) 2026 Torviello.
// T-DSN-1: the app parts take colour, font and size from the design tokens only.
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const DESIGN = join(import.meta.dir, "..", "..", "..", "..", "torviello-design", "src");
const PARTS = [
  "ui/molecules/DataTable", "ui/molecules/FileDrop", "ui/molecules/StatusPill", "ui/molecules/TextField",
  "ui/molecules/LineChart", "ui/molecules/Progress", "ui/molecules/PictureBoxes", "ui/molecules/SelectField",
  "ui/molecules/MenuButton", "ui/molecules/SearchDialog", "ui/molecules/RequestStrip", "ui/molecules/MemoryBar",
  "ui/molecules/Slider", "layout/AppFrame", "layout/AppScreen",
];
const COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgb|hsl|oklch|oklab|lab|lch)a?\(|:\s*[^;{}]*\b(?:white|black|red|green|blue|gray|grey|orange|yellow|teal)\b/i;

describe.each(PARTS)("%s", (part) => {
  const source = readFileSync(join(DESIGN, `${part}.svelte`), "utf8");
  const style = /<style>([\s\S]*)<\/style>/.exec(source)![1]!;

  test("no raw colour", () => {
    // token names may hold a colour word, so they go first
    expect(COLOUR.exec(style.replace(/var\(--tv-[\w-]+\)/g, "token"))?.[0]).toBeUndefined();
    expect(source).not.toMatch(/(?:fill|stroke)="(?!none|currentColor)/);
  });

  test("every font is a token", () => {
    for (const [, property, value] of style.matchAll(/\b(font(?:-family|-size|-weight)?)\s*:\s*([^;]+);/g)) {
      expect({ property, value: value!.trim() }).toEqual({ property, value: expect.stringMatching(/^(var\(--tv-|inherit$)/) });
    }
  });

  test("spacing and radius are tokens", () => {
    for (const [, property, value] of style.matchAll(/\b(margin|padding|gap|row-gap|column-gap|border-radius)(?:-[a-z]+)*\s*:\s*([^;]+);/g)) {
      const raw = value!.replace(/var\([^)]*\)/g, "").match(/[\d.]+(?:px|rem|em)\b/g);
      expect({ property, raw: raw?.filter((length) => length !== "1px") ?? [] }).toEqual({ property, raw: [] });
    }
  });
});
