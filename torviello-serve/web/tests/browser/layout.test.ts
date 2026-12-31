// Copyright (c) 2026 Torviello.
// What only a layout shows: what wraps, what is cut and what is left out.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { detector, model, serve, type State, type TestServer } from "../server";
import { addPhoto, build, launch, picture, watched, test } from "./built";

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

async function at(state: Partial<State>, width: number, hash: string, body: (page: Page, server: TestServer) => Promise<void>): Promise<void> {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url, width);
  try {
    page.setDefaultTimeout(30_000);
    await page.goto(server.url + hash);
    await body(page, server);
    expect(wrong).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

const long = "a-model-with-a-very-long-name-".repeat(4);

test("only a model's name wraps in the table", async () => {
  await at({ models: [detector({ state: "ready", name: long }), model({ state: "loaded", name: long + "2" })] }, 1440, "/#/models", async (page) => {
    await page.locator("tbody tr").nth(1).waitFor();
    const tall = await page.locator("tbody td").evaluateAll((cells) =>
      cells.map((cell) => {
        const range = document.createRange();
        range.selectNodeContents(cell.querySelector(".tv-table__value")!);
        // boxes that overlap in height stand on one line
        let bottom = -Infinity;
        let lines = 0;
        for (const r of [...range.getClientRects()].filter((r) => r.height > 8 && r.width > 1).sort((a, b) => a.top - b.top)) {
          if (r.top >= bottom - 2) lines++;
          bottom = Math.max(bottom, r.bottom);
        }
        return lines;
      }));
    expect(tall.every((lines) => lines <= 1)).toBe(true);
  });
}, SLOW);

test("the table shows what fits at 1024 px", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1024, "/#/models", async (page) => {
    await page.locator("tbody tr").first().waitFor();
    expect(await page.getByRole("columnheader").filter({ visible: true }).allTextContents()).toEqual(["Model", "Size", "Memory", "State"]);
  });
}, SLOW);

test("at 390 px the name of a model that is not loaded is not cut for its state", async () => {
  await at({ models: [model({ state: "ready" })] }, 390, "", async (page) => {
    const name = page.locator(".tv-menu__text");
    await name.waitFor();
    expect(await name.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
    await page.getByRole("button", { name: "Model: MobileNetV4 small, not loaded" }).waitFor();
  });
}, SLOW);

test("a box's label stays inside the picture at its right edge", async () => {
  const box = { class_id: 0, label: "dining table", confidence: 0.6, box: { x: 180, y: 40, width: 20, height: 30 } };
  await at({ models: [detector({ state: "loaded" })], detections: [box] }, 1440, "", async (page) => {
    await addPhoto(page, "p.jpg", await picture(page, "image/jpeg", 200, 100));
    await page.locator(".tv-picture__label").waitFor();
    const [label, image] = await Promise.all([page.locator(".tv-picture__label").boundingBox(), page.locator(".stage img").boundingBox()]);
    expect(label!.x + label!.width).toBeLessThanOrEqual(image!.x + image!.width + 1);
    expect(label!.x).toBeGreaterThanOrEqual(image!.x - 1);
  });
}, SLOW);

test("Pause and Continue are one width, and the code scrolls inside its block", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "", async (page) => {
    const button = page.locator(".tv-strip__pause");
    const before = (await button.boundingBox())!.width;
    await button.click();
    expect((await button.boundingBox())!.width).toBe(before);
    const code = await page.locator("pre").evaluate((pre) => ({
      lines: pre.textContent!.split("\n").length,
      rows: Math.round((pre.clientHeight - parseFloat(getComputedStyle(pre).paddingTop) * 2) / parseFloat(getComputedStyle(pre).lineHeight)),
      font: getComputedStyle(pre.querySelector("code")!).fontFamily === getComputedStyle(pre).fontFamily,
      stop: pre.tabIndex,
    }));
    expect(code).toEqual({ lines: 3, rows: 3, font: true, stop: 0 });
  });
}, SLOW);

test("the strip's tooltip says why nothing opens, closes with Escape and goes with the pointer", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "", async (page, server) => {
    server.note("mobilenet", "classification", { ms: 40 });
    const bar = page.locator(".tv-strip__bars [role=option]").first();
    await bar.hover();
    const tip = page.locator("[data-tip]");
    await tip.waitFor();
    await page.keyboard.press("Escape");
    expect(await tip.count()).toBe(0);
    await page.mouse.move(5, 5);
    await bar.hover();
    await tip.waitFor();
    await page.locator(".tv-strip__legend").hover();
    expect(await tip.count()).toBe(0);
    await page.locator(".tv-strip__bars").click({ position: { x: 5, y: 20 } });
    expect(await tip.textContent()).toContain("This request cannot be opened");
  });
}, SLOW);
