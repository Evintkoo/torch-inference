// Copyright (c) 2026 Torviello.
// Typing never closes what is typed in, never moves the focus and never sends:
// a model whose file does not say how many answers it gives, with every field
// of the block filled by keyboard.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { CLASSIFIER, DETR, onnx, type Described } from "../onnx-bytes";
import { model, serve } from "../server";
import { build, launch, watched, test } from "./built";

const SLOW = 180_000;
let built: Awaited<ReturnType<typeof build>>;
let browser: Browser;

beforeAll(async () => {
  built = await build();
  browser = await launch();
}, SLOW);

afterAll(async () => {
  await browser.close();
  built.remove();
}, SLOW);

const UNKNOWN: [string, Described][] = [
  ["a classifier", { ...CLASSIFIER, outputs: { logits: [null, null] } }],
  ["a detector", { ...DETR, outputs: { logits: [null, 300, null], pred_boxes: [null, 300, 4] } }],
];

const where = (page: Page) =>
  page.evaluate(() => {
    const e = document.activeElement as HTMLInputElement;
    return { field: e.labels?.[0]?.textContent!.trim() ?? e.tagName, text: e.value ?? "" };
  });

for (const [kind, described] of UNKNOWN) {
  test(`typing into every field of ${kind} of unknown size sends nothing`, async () => {
    const server = serve({ models: [model({ state: "loaded" })] }, built.folder);
    const { page, wrong } = await watched(browser, server.url);
    try {
      page.setDefaultTimeout(30_000);
      await page.goto(server.url + "/#/models");
      await page.getByRole("button", { name: "Add your own" }).click();
      await page.locator("input[data-files]:not([disabled])").waitFor({ state: "attached" });
      await page.setInputFiles("input[data-files]", { name: "m.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx({ ...described, weights: 10 })) });
      const fill = async (label: string, keys: string, shown: string) => {
        const field = page.getByLabel(label, { exact: true });
        await field.focus();
        await page.keyboard.press("ControlOrMeta+a");
        for (const key of keys) {
          await page.keyboard.press(key === "\n" ? "Enter" : key);
          await page.waitForTimeout(20);
          expect({ after: key, field: (await where(page)).field }).toEqual({ after: key, field: label });
        }
        expect(await where(page)).toEqual({ field: label, text: shown });
      };
      await fill("Names, one per line", "cat\ndog\n", "cat\ndog\n");
      await fill("Name", "pets\n", "pets");
      await fill("Side of the picture it reads, in pixels", "320\n", "320");
      const choose = async (label: string) => {
        await page.getByLabel(label, { exact: true }).focus();
        await page.keyboard.press("ArrowDown");
        await page.keyboard.press("Enter");
        expect((await where(page)).field).toBe(label);
      };
      await choose("What it does");
      await choose("How pictures are prepared");
      // emptied again, the block is still there
      await page.getByLabel("Names, one per line").focus();
      await page.keyboard.press("ControlOrMeta+a");
      await page.keyboard.press("Backspace");
      expect(await where(page)).toEqual({ field: "Names, one per line", text: "" });
      await page.waitForTimeout(200);
      expect(server.sent("POST /api/models/import")).toHaveLength(0);
      expect(wrong).toEqual([]);
    } finally {
      await page.close();
      server.stop();
    }
  }, SLOW);
}
