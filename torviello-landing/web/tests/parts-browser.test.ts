// Copyright (c) 2026 Torviello.
// T-DSN-1, in a real browser: a layout no DOM shim computes.
import { afterAll, beforeAll, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { chromium, type Browser } from "playwright-core";
import { compile } from "svelte/compiler";
import { render } from "svelte/server";

const DESIGN = join(import.meta.dir, "..", "..", "..", "torviello-design", "src");
let browser: Browser;

beforeAll(async () => {
  browser = await chromium.launch({ channel: "chrome" });
}, 60_000);

afterAll(async () => {
  await browser.close();
}, 60_000);

/** The part rendered with its own styles, which the test preload drops. */
async function styled(part: string, props: Record<string, unknown>): Promise<string> {
  const file = join(DESIGN, "ui", "molecules", `${part}.svelte`);
  const { js } = compile(readFileSync(file, "utf8"), { filename: file, generate: "server", css: "injected", runes: true });
  const code = js.code.replace(/(["'])(svelte\/internal\/server)\1/g, (_, q, name) => `${q}${Bun.resolveSync(name, import.meta.dir)}${q}`);
  const url = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
  const out = render((await import(url)).default, { props });
  return `<!doctype html><style>${readFileSync(join(DESIGN, "styles", "tokens.css"), "utf8")}</style>${out.head}<body>${out.body}</body>`;
}

test("a narrow table stacks its rows and shows each value's column name", async () => {
  const html = await styled("DataTable", {
    caption: "Models",
    columns: [{ key: "name", label: "Model" }, { key: "size", label: "Size", numeric: true }],
    rows: [{ name: "resnet", size: 98 }],
    rowKey: "name",
    empty: "None",
  });
  const page = await browser.newPage();
  const look = async (width: number) => {
    await page.setViewportSize({ width, height: 600 });
    await page.setContent(html);
    return page.evaluate(() => {
      const style = (selector: string) => getComputedStyle(document.querySelector(selector)!);
      return { row: style("tbody tr").display, name: style(".tv-table__name").display, align: style("td").textAlign };
    });
  };
  expect(await look(1000)).toEqual({ row: "table-row", name: "none", align: "right" });
  expect(await look(390)).toEqual({ row: "block", name: "block", align: "left" });
  await page.close();
}, 60_000);
