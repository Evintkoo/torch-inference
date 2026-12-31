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

/** Many boxes of many sizes, every one above the threshold. */
const many = (n: number) =>
  Array.from({ length: n }, (_, i) => found(["person", "bicycle", "car", "dog"][i % 4]!, 0.99 - i / 800, 300 + ((i * 37) % 300), 250 + ((i * 53) % 200), 60 + (i % 5) * 20, 50 + (i % 4) * 25));

for (const n of [120, 300]) {
  test(`with ${n} boxes no label lies under a box, and the marked box's line is over the others`, async () => {
    await at(1440, many(n), async (page) => {
      const got = await measured(page);
      expect(got.words.length).toBeGreaterThan(10);
      expect(got.wrong).toEqual([]);
      // a large box, so that smaller ones cross its line
      const large = many(n).findIndex((d) => d.box.width === 140 && d.box.height === 125);
      await page.locator(".tv-picture__box").nth(large).focus();
      const under = await page.evaluate(() => {
        // the line takes no pointer; for this look only, it does, to see what is painted there
        const box = document.querySelector<HTMLElement>(".tv-picture__outline")!;
        box.style.pointerEvents = "auto";
        const r = box.getBoundingClientRect();
        return Array.from({ length: 20 }, (_, i) => document.elementFromPoint(r.left + 1, r.top + 1 + ((r.height - 2) * i) / 19)!)
          .filter((e) => e !== box && !e.classList.contains("tv-picture__label")).length;
      });
      expect(under).toBe(0);
      expect((await measured(page)).wrong).toEqual([]);
    });
  }, SLOW);
}

test("a long name is shortened to fit the picture, the percentage kept and the whole name still said", async () => {
  const spaced = "very long name of a person's own class ".repeat(6).slice(0, 200);
  const names = [spaced, spaced.replaceAll(" ", "_")];
  await at(390, names.map((name, i) => found(name, 0.9 - i / 10, 100 + i * 500, 100 + i * 300, 300, 200)), async (page) => {
    await page.locator(".tv-picture").scrollIntoViewIfNeeded();
    const got = await measured(page);
    expect(got.wrong).toEqual([]);
    expect(got.words).toHaveLength(2);
    expect(got.words[0]).toMatch(/^very long name of .*… 90%$/);
    expect(got.words[1]).toMatch(/^very_long_name_of_.*… 80%$/);
    expect(await page.locator(".tv-picture__box").first().getAttribute("aria-label")).toBe(`${names[0]} 90%`);
    expect(await page.locator(".tv-share__row").first().textContent()).toContain(names[0]!.trim());
  });
}, SLOW);

test("labels are placed also when the photo arrived while another screen was on view", async () => {
  const server = serve({ models: [detector({ state: "loaded" })], detections: [found("bicycle", 0.9, 30, 30, 200, 150), found("person", 0.8, 34, 33, 200, 150)] }, built.folder);
  const { page, wrong } = await watched(browser, server.url, 1440);
  try {
    page.setDefaultTimeout(30_000);
    let release!: () => void;
    const held = new Promise<void>((done) => (release = done));
    await page.route(/\.jpg$/, async (route) => {
      await held;
      await route.continue();
    });
    await page.goto(server.url);
    await page.getByRole("button", { name: "Try a sample photo" }).click();
    await page.getByRole("link", { name: "Models" }).click();
    release();
    await page.waitForTimeout(1500);
    await page.getByRole("link", { name: "Playground" }).click();
    await page.locator(".tv-picture__label").first().waitFor();
    await page.waitForTimeout(500);
    const got = await measured(page);
    expect(got.words).toHaveLength(2);
    expect(got.wrong).toEqual([]);
    expect(wrong).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}, SLOW);

/** A small box inside a big one, clear of both their labels. */
const NESTED = [found("table", 0.9, 100, 100, 800, 600), found("cup", 0.8, 400, 350, 160, 160)];

for (const touch of [false, true]) {
  test(`${touch ? "a tap" : "a click"} on a label chooses its box, and a small box inside the marked one can be chosen`, async () => {
    const server = serve({ models: [detector({ state: "loaded" })], detections: NESTED }, built.folder);
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, hasTouch: touch });
    const wrong: string[] = [];
    page.on("pageerror", (error) => wrong.push(String(error)));
    try {
      page.setDefaultTimeout(30_000);
      await page.goto(server.url);
      const photo = await page.evaluate(() => {
        const canvas = Object.assign(document.createElement("canvas"), { width: 1280, height: 853 });
        return canvas.toDataURL("image/jpeg").split(",")[1]!;
      });
      await addPhoto(page, "snow.jpg", new Uint8Array(Buffer.from(photo, "base64")));
      await page.locator(".tv-picture__label").first().waitFor();
      await page.waitForTimeout(300);
      const press = async (x: number, y: number) => (touch ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
      const middle = async (selector: string, nth: number) => {
        const r = (await page.locator(selector).nth(nth).boundingBox())!;
        return [r.x + r.width / 2, r.y + r.height / 2] as const;
      };
      /** The box that is marked and the box that holds the focus, by place. */
      const chosen = () => page.evaluate(() => {
        const boxes = [...document.querySelectorAll(".tv-picture__box")];
        return { marked: boxes.findIndex((b) => b.hasAttribute("data-marked")), focused: boxes.indexOf(document.activeElement!) };
      });
      const rowMarked = () => page.locator(".tv-share__row").evaluateAll((rows) => rows.findIndex((r) => r.hasAttribute("data-marked")));

      for (const i of [1, 0]) {
        await press(...(await middle(".tv-picture__label", i)));
        await page.waitForTimeout(100);
        expect(await chosen()).toEqual({ marked: i, focused: i });
        expect(await rowMarked()).toBe(i);
      }
      // the big one is marked now; the small one inside it still takes the pointer
      const [x, y] = await middle(".tv-picture__box", 1);
      // asked of the pointer itself: a browser may move a tap's focus to a small target nearby
      await page.evaluate(() => document.addEventListener("pointerdown", (e) =>
        ((window as { under?: string | null }).under = (e.target as Element).getAttribute("aria-label")), true));
      await press(x, y);
      await page.waitForTimeout(100);
      expect(await page.evaluate(() => (window as { under?: string | null }).under)).toBe("cup 80%");
      expect(await chosen()).toEqual({ marked: 1, focused: 1 });
      // the labels are no stops of their own, and are not said twice
      expect(await page.locator(".tv-picture__label").evaluateAll((all) => all.map((l) => [(l as HTMLElement).tabIndex, l.getAttribute("aria-hidden")]))).toEqual([[-1, "true"], [-1, "true"]]);
      expect(wrong).toEqual([]);
    } finally {
      await page.close();
      server.stop();
    }
  }, SLOW);
}

for (const touch of [false, true]) {
  test(`a chosen box stays chosen when ${touch ? "tapped" : "clicked"} again, and is let go by the photo`, async () => {
    const server = serve({ models: [detector({ state: "loaded" })], detections: NESTED }, built.folder);
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, hasTouch: touch });
    try {
      page.setDefaultTimeout(30_000);
      await page.goto(server.url);
      const photo = await page.evaluate(() => {
        const canvas = Object.assign(document.createElement("canvas"), { width: 1280, height: 853 });
        return canvas.toDataURL("image/jpeg").split(",")[1]!;
      });
      await addPhoto(page, "snow.jpg", new Uint8Array(Buffer.from(photo, "base64")));
      await page.locator(".tv-picture__label").first().waitFor();
      await page.waitForTimeout(300);
      const press = async (x: number, y: number) => {
        await (touch ? page.touchscreen.tap(x, y) : page.mouse.click(x, y));
        await page.waitForTimeout(100);
      };
      const chosen = () => page.evaluate(() => {
        const boxes = [...document.querySelectorAll(".tv-picture__box")];
        return { marked: boxes.findIndex((b) => b.hasAttribute("data-marked")), focused: boxes.indexOf(document.activeElement!) };
      });
      const small = (await page.locator(".tv-picture__box").nth(1).boundingBox())!;
      const label = (await page.locator(".tv-picture__label").nth(1).boundingBox())!;
      const onBox = [small.x + small.width / 2, small.y + small.height / 2] as const;
      const onLabel = [label.x + label.width / 2, label.y + label.height / 2] as const;
      for (const at of [onBox, onBox, onLabel, onLabel, onBox]) {
        await press(...at);
        expect(await chosen()).toEqual({ marked: 1, focused: 1 });
      }
      // a corner of the photo, outside every box
      const frame = (await page.locator(".tv-picture__frame").boundingBox())!;
      await press(frame.x + 8, frame.y + frame.height - 8);
      expect(await chosen()).toEqual({ marked: -1, focused: -1 });
    } finally {
      await page.close();
      server.stop();
    }
  }, SLOW);
}
