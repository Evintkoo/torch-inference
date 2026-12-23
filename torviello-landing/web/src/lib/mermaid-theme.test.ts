// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { blend, mermaidConfig, mermaidThemeVariables, parseColor, readTokens, TOKEN_NAMES } from "./mermaid-theme";

// The tokens come from the stylesheet itself, so a renamed token fails here.
const css = readFileSync(join(import.meta.dir, "..", "..", "..", "..", "torviello-design", "src", "styles", "tokens.css"), "utf8");
const declared = new Map([...css.matchAll(/(--tv-[a-z0-9-]+):\s*([^;]+);/g)].map((m) => [m[1]!, m[2]!.trim()]));
const resolve = (name: string, depth = 0): string => {
  const value = declared.get(name) ?? "";
  const ref = /^var\((--tv-[a-z0-9-]+)\)$/.exec(value);
  return ref && depth < 5 ? resolve(ref[1]!, depth + 1) : value;
};
const tokens = readTokens((name) => resolve(name));

test("every token the theme reads is declared in tokens.css", () => {
  for (const name of TOKEN_NAMES) expect(resolve(name), name).not.toBe("");
});

test("colours parse from hex and rgba and blend over the base", () => {
  expect(parseColor("#0b1020")).toEqual({ r: 11, g: 16, b: 32, a: 1 });
  expect(parseColor("rgba(247, 248, 250, 0.1)")).toEqual({ r: 247, g: 248, b: 250, a: 0.1 });
  expect(parseColor("#f7f8fa1a")).toEqual({ r: 247, g: 248, b: 250, a: 0.1 });
  expect(blend("rgba(255, 255, 255, 0.5)", "#000000")).toBe("#808080");
  expect(blend("#ff0000", "#000000")).toBe("#ff0000");
});

test("nodes use the raised surface, text the primary colour, lines a muted tone", () => {
  const v = mermaidThemeVariables(tokens);
  expect(v.primaryColor).toBe(blend(resolve("--tv-surface-raised"), resolve("--tv-surface-base")));
  expect(v.primaryTextColor).toBe("#f6f5f1");
  expect(v.textColor).toBe("#f6f5f1");
  expect(v.lineColor).not.toBe(v.primaryTextColor);
  expect(v.background).toBe("transparent");
  expect(v.fontFamily).toContain("Inter");
});

test("orange is the accent and teal the secondary, nothing else is coloured", () => {
  const v = mermaidThemeVariables(tokens);
  expect(v.specialStateColor).toBe("#ff713f");
  expect(v.activationBorderColor).toBe("#ff713f");
  expect(v.sequenceNumberColor).toBe("#ff713f");
  expect(v.noteBorderColor).toBe("#22d3c5");
});

test("the font is at least 14px and corners are rounded", () => {
  const v = mermaidThemeVariables(tokens);
  expect(parseInt(v.fontSize, 10)).toBeGreaterThanOrEqual(14);
  const prose = readFileSync(join(import.meta.dir, "..", "..", "..", "..", "torviello-design", "src", "typography", "prose.css"), "utf8");
  expect(prose).toMatch(/\.tv-diagram__canvas \.node rect[^{]*\{[^}]*rx:\s*8px/);
});

test("the config uses the base theme, strict security, natural diagram width and no logging", () => {
  const c = mermaidConfig(tokens);
  expect(c.theme).toBe("base");
  expect(c.startOnLoad).toBe(false);
  expect(c.securityLevel).toBe("strict");
  expect(c.logLevel).toBe("fatal");
  expect(c.flowchart.useMaxWidth).toBe(false);
  expect(c.sequence.useMaxWidth).toBe(false);
  expect(c.state.useMaxWidth).toBe(false);
  expect(c.class.useMaxWidth).toBe(false);
  expect(c.er.useMaxWidth).toBe(false);
});
