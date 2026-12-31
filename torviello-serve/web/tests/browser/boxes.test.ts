// Copyright (c) 2026 Torviello.
// The labels of the boxes on a photo: each one that is shown can be read, stays
// inside the picture and beside its own box, however the boxes overlap.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { detector, serve, type State } from "../server";
import { addPhoto, build, launch, watched, test } from "./built";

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

const found = (label: string, confidence: number, x: number, y: number, width: number, height: number) =>
  ({ class_id: 1, label, confidence, box: { x, y, width, height } });

/** A cyclist in snow, as D-FINE small boxes it: three boxes that overlap. */
const CYCLIST = [found("bicycle", 0.93, 336, 383, 637, 266), found("person", 0.81, 520, 171, 243, 440), found("backpack", 0.61, 693, 318, 145, 191)];

/** Sixty boxes within a patch of the picture. */
const CROWD = Array.from({ length: 60 }, (_, i) =>
  found(`person ${i + 1}`, 0.99 - i / 200, 500 + (i % 10) * 14, 300 + Math.floor(i / 10) * 18, 60, 90));

async function at(width: number, detections: State["detections"], body: (page: Page) => Promise<void>) {
  const server = serve({ models: [detector({ state: "loaded" })], detections }, built.folder);
  const { page, wrong } = await watched(browser, server.url, width);
  try {
    page.setDefaultTimeout(30_000);
    await page.goto(server.url);
    const photo = await page.evaluate(() => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 1280, height: 853 });
      const draw = canvas.getContext("2d")!;
      draw.fillStyle = "#456";
      draw.fillRect(0, 0, 1280, 853);
      return canvas.toDataURL("image/jpeg").split(",")[1]!;
    });
    await addPhoto(page, "snow.jpg", new Uint8Array(Buffer.from(photo, "base64")));
    await page.locator(".tv-picture__box").first().waitFor();
    await page.evaluate(() => document.fonts.ready);
    await page.mouse.move(0, 0);
    await page.waitForTimeout(300);
    await body(page);
    expect(wrong).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

/** What is wrong with the labels on view, measured as drawn; and how many there are. */
const measured = (page: Page) =>
  page.evaluate(() => {
    const picture = document.querySelector(".tv-picture__frame img")!.getBoundingClientRect();
    const boxes = [...document.querySelectorAll(".tv-picture__box")].map((b) => b.getBoundingClientRect());
    const shown = [...document.querySelectorAll<HTMLElement>(".tv-picture__label")].filter((l) => l.getClientRects().length);
    const wrong: string[] = [];
    const rects = shown.map((l) => l.getBoundingClientRect());
    shown.forEach((label, i) => {
      const [r, words] = [rects[i]!, label.textContent!.trim()];
      const own = boxes[Number(label.dataset.box ?? [...document.querySelectorAll(".tv-picture__box")].indexOf(label.parentElement!))]!;
      if (r.left < picture.left - 1 || r.right > picture.right + 1 || r.top < picture.top - 1 || r.bottom > picture.bottom + 1) wrong.push(`${words}: outside the picture`);
      // beside its own box: the two touch or overlap
      if (r.left > own.right + 1 || r.right < own.left - 1 || r.top > own.bottom + 1 || r.bottom < own.top - 1) wrong.push(`${words}: away from its box`);
      rects.slice(i + 1).forEach((o, j) => {
        if (r.left < o.right - 0.5 && o.left < r.right - 0.5 && r.top < o.bottom - 0.5 && o.top < r.bottom - 0.5) wrong.push(`${words} lies over ${shown[i + 1 + j]!.textContent!.trim()}`);
      });
      // nothing is drawn across it: not another box's line either
      for (const [x, y] of [[r.left + 2, r.top + 2], [r.right - 2, r.top + 2], [r.left + 2, r.bottom - 2], [r.right - 2, r.bottom - 2], [(r.left + r.right) / 2, (r.top + r.bottom) / 2]]) {
        if (y! < innerHeight && !label.contains(document.elementFromPoint(x!, y!))) wrong.push(`${words}: covered`);
      }
    });
    return { wrong: [...new Set(wrong)], words: shown.map((l) => l.textContent!.trim()) };
  });

for (const width of [390, 1440]) {
  test(`three overlapping boxes each keep a readable label at ${width}`, async () => {
    await at(width, CYCLIST, async (page) => {
      await page.locator(".tv-picture").scrollIntoViewIfNeeded();
      const got = await measured(page);
      expect(got.wrong).toEqual([]);
      expect(got.words.toSorted()).toEqual(["backpack 61%", "bicycle 93%", "person 81%"]);
    });
  }, SLOW);

  test(`sixty boxes in a small area: what is shown can be read, the rest is named when pointed at, at ${width}`, async () => {
    await at(width, CROWD, async (page) => {
      await page.locator(".tv-picture").scrollIntoViewIfNeeded();
      const got = await measured(page);
      expect(got.wrong).toEqual([]);
      expect(got.words.length).toBeGreaterThan(3);
      expect(got.words.length).toBeLessThan(60);
      const unnamed = CROWD.findIndex((d) => !got.words.some((w) => w.startsWith(`${d.label} `)));
      const box = page.locator(".tv-picture__box").nth(unnamed);
      await box.focus();
      const marked = await measured(page);
      expect(marked.words).toContainEqual(expect.stringMatching(new RegExp(`^${CROWD[unnamed]!.label} `)));
      expect(marked.wrong).toEqual([]);
      await box.blur();
      expect((await measured(page)).words).toEqual(got.words);
    });
  }, SLOW);
}
