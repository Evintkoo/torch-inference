// Copyright (c) 2026 Torviello.
// T-APP-1 to 6 and 9: the frame, marking, the limit, the strip, the search, the
// memory bar and how fast an answer shows, in a real browser.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { jpegWith, pngWith } from "../exif";
import { declaredJpeg } from "../jpeg-bytes";
import { detector, engine, line, model, points, serve, settings, type State, type TestServer } from "../server";
import { addPhoto, build, launch, picture, sideways, watched, test } from "./built";

const SLOW = 120_000;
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

const BOXES = [
  { class_id: 0, label: "person", confidence: 0.95, box: { x: 10, y: 10, width: 80, height: 80 } },
  { class_id: 0, label: "laptop", confidence: 0.6, box: { x: 120, y: 30, width: 60, height: 50 } },
  { class_id: 0, label: "cup", confidence: 0.3, box: { x: 20, y: 40, width: 20, height: 20 } },
];

async function withPage(
  state: Partial<State>,
  body: (page: Page, server: TestServer, wrong: string[]) => Promise<void>,
  { width = 1440, height = 900, hash = "" } = {},
): Promise<void> {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url, width);
  try {
    await page.setViewportSize({ width, height });
    await page.goto(server.url + hash);
    await body(page, server, wrong);
    expect(wrong).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

const rows = (page: Page) => page.locator(".tv-share__row");
const boxes = (page: Page) => page.locator(".tv-picture__box");
const send = async (page: Page, name = "photo.jpg") => {
  await addPhoto(page, name, await picture(page, "image/jpeg", 200, 100));
  await rows(page).first().waitFor();
};

const overflow = async (page: Page) => ({
  down: await page.evaluate(() => document.documentElement.scrollHeight - innerHeight),
  side: await sideways(page),
});

test("T-APP-1: the window does not scroll as a whole, and a phone never scrolls sideways", async () => {
  const long = "a-very-long-model-name-".repeat(5);
  const state = {
    models: [detector({ state: "loaded" }), model({ name: long, state: "ready" })], detections: BOXES,
    points: points([1, 2, 3]), perModel: [{ id: "mobilenet", requests: 6, errors: 1, p50_ms: 12, p99_ms: 48 }],
    logs: [line(1, { text: "w".repeat(3000), model: long })], settings: settings({ model_dir: `/Users/someone/${long}`, port: 8430 }),
  };
  for (const [width, height] of [[1440, 900], [1024, 768], [390, 844]] as const) {
    await withPage(state, async (page) => {
      const check = async (screen: string) => {
        const got = await overflow(page);
        expect({ screen, width, ...got }).toEqual({ screen, width, down: 0, side: 0 });
      };
      await send(page, `${long}.jpg`);
      // a running engine leaves no notice, not even its line
      expect(await page.locator(".tv-app__notice").isVisible()).toBe(false);
      await check("playground");
      await page.goto(`${page.url().split("#")[0]}#/models`);
      await page.getByRole("table").waitFor();
      await check("models");
      await page.getByRole("button", { name: "Add your own" }).click();
      await page.getByRole("region", { name: "Add your own" }).waitFor();
      await check("add");
      for (const [screen, ready] of [["activity", ".tv-chart"], ["logs", ".tv-log [role=option]"], ["api", "section[aria-label=API] pre"], ["settings", "form"]] as const) {
        await page.goto(`${page.url().split("#")[0]}#/${screen}`);
        await page.locator(ready).first().waitFor();
        await check(screen);
      }
    }, { width, height });
  }
}, SLOW);

test("T-APP-2: a row marks its box and a box marks its row, by pointer and by focus", async () => {
  await withPage({ models: [detector({ state: "loaded" })], detections: BOXES }, async (page) => {
    await send(page);
    const marked = async () => ({
      rows: await rows(page).evaluateAll((all) => all.map((e) => e.hasAttribute("data-marked"))),
      boxes: await boxes(page).evaluateAll((all) => all.map((e) => e.hasAttribute("data-marked"))),
    });
    const second = { rows: [false, true], boxes: [false, true] };
    const none = { rows: [false, false], boxes: [false, false] };
    await rows(page).nth(1).hover();
    expect(await marked()).toEqual(second);
    expect(await boxes(page).first().evaluate((e) => getComputedStyle(e).opacity)).toBe("0.3");
    await page.mouse.move(5, 5);
    expect(await marked()).toEqual(none);
    await rows(page).nth(1).focus();
    expect(await marked()).toEqual(second);
    await boxes(page).first().focus();
    expect(await marked()).toEqual({ rows: [true, false], boxes: [true, false] });
    await boxes(page).first().blur();
    await boxes(page).nth(1).hover();
    expect(await marked()).toEqual(second);
  });
}, SLOW);

test("T-APP-3: the limit filters rows and boxes together, and says how to get them back", async () => {
  await withPage({ models: [detector({ state: "loaded" })], detections: BOXES }, async (page) => {
    await send(page);
    const counts = async () => [await rows(page).count(), await boxes(page).count()];
    expect(await counts()).toEqual([2, 2]);
    const limit = page.getByRole("slider", { name: "Hide weak results" });
    await limit.fill("0");
    expect(await counts()).toEqual([3, 3]);
    await limit.fill("99");
    expect(await counts()).toEqual([0, 0]);
    await page.getByText("Nothing at or above 99%. Lower the limit below to see the 3 found.").waitFor();
  });
}, SLOW);

test("T-APP-4: one bar per request; this page's bring back photo and answer without asking again", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page, server) => {
    server.note("mobilenet", "classification", { ms: 40 });
    server.note("mobilenet", "classification", { ms: 3, error: "The picture could not be read." });
    const bars = page.locator(".tv-strip__bars [role=option]");
    await bars.nth(1).waitFor();
    // from elsewhere: nothing in the strip offers to be pressed
    const strip = page.locator(".tv-strip__bars");
    const cursor = () => strip.evaluate((e) => getComputedStyle(e).cursor);
    expect(await cursor()).not.toBe("pointer");
    expect(await strip.locator("button, a, [role=button], [tabindex]").count()).toBe(0);

    const shape = (i: number) => bars.nth(i).locator(".tv-strip__bar").evaluate((e) => {
      const s = getComputedStyle(e);
      return { filled: s.backgroundColor !== "rgba(0, 0, 0, 0)", border: s.borderTopWidth };
    });
    expect(await shape(0)).toEqual({ filled: true, border: "0px" });
    expect(await shape(1)).toEqual({ filled: false, border: "2px" });

    await send(page, "first.jpg");
    server.state.predictions = [{ label: "second answer", score: 0.7 }];
    await addPhoto(page, "second.jpg", await picture(page, "image/jpeg", 50, 80));
    await page.locator(".tv-share__row", { hasText: "second answer" }).waitFor();
    await bars.nth(3).waitFor();
    expect(await bars.count()).toBe(server.state.requests.length);
    const calls = server.sent("POST /engine/classify").length;
    // a click far to the left goes to the nearest request that can be opened
    await page.locator(".tv-strip__bars").click({ position: { x: 5, y: 20 } });
    await page.locator(".tv-share__row", { hasText: "tabby cat" }).waitFor();
    expect(await page.locator(".stage img").getAttribute("alt")).toBe("first.jpg");
    expect(await bars.nth(2).getAttribute("data-current")).toBe("true");
    // Enter on one from elsewhere says why and leaves the view as it is
    await strip.focus();
    await page.keyboard.press("Home");
    await page.keyboard.press("Enter");
    await page.locator("[data-tip]", { hasText: "This request cannot be opened" }).waitFor();
    expect(await page.locator(".stage img").getAttribute("alt")).toBe("first.jpg");
    // by keyboard: one stop, right to the newest, Enter
    await page.locator(".tv-strip__bars").focus();
    await page.keyboard.press("End");
    await page.keyboard.press("Enter");
    await page.locator(".tv-share__row", { hasText: "second answer" }).waitFor();
    // UI-8: the box about a request stays under the pointer and closes with Escape
    await bars.nth(0).hover();
    await page.locator("[data-tip]").hover();
    expect(await page.locator("[data-tip]").textContent()).toContain("40 ms");
    await page.keyboard.press("Escape");
    expect(await page.locator("[data-tip]").count()).toBe(0);
    await Bun.sleep(200);
    expect(server.sent("POST /engine/classify")).toHaveLength(calls);
  });
}, SLOW);

test("UI-7: on a phone a tap on the strip lists this page's requests", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page) => {
    await send(page);
    await page.locator(".tv-strip__bars [role=option]").first().waitFor();
    await page.locator(".tv-strip__bars").click();
    const list = page.getByRole("dialog", { name: "Requests from this page" });
    const room = (await list.boundingBox())!;
    expect(room.x).toBeGreaterThanOrEqual(0);
    expect(room.x + room.width).toBeLessThanOrEqual(390);
    await list.getByRole("button", { name: /MobileNetV4 small/ }).click();
    expect(await list.count()).toBe(0);
  }, { width: 390, height: 844 });
}, SLOW);

test("UI-7: the phone list keeps this page's requests however much others send", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page, server) => {
    await send(page);
    for (let i = 0; i < 260; i++) server.note("mobilenet", "classification");
    const bars = page.locator(".tv-strip__bars [role=option]");
    await page.waitForFunction(() => !document.querySelector(".tv-strip [data-own]"), undefined, { timeout: 20_000 });
    expect(await bars.count()).toBeGreaterThan(0);
    await page.locator(".tv-strip__bars").click();
    await page.getByRole("dialog").getByRole("button", { name: /MobileNetV4 small/ }).click();
    await rows(page).first().waitFor();
  }, { width: 390, height: 844 });
}, SLOW);

test("a picture too large to turn upright is said to be too large", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page, server) => {
    await addPhoto(page, "huge.jpg", jpegWith(declaredJpeg(65_500, 65_500), 6));
    await page.getByText("too large").waitFor();
    expect(server.sent("POST /engine/classify")).toHaveLength(0);
  });
}, SLOW);

test("a broken turned picture is said to be unreadable, not too large", async () => {
  const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xda, 0, 2, 0xff, 0xd9]);
  const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0, 0, 0, 0]);
  await withPage({ models: [model({ state: "loaded" })] }, async (page, server) => {
    for (const [name, bytes] of [["a.jpg", jpegWith(jpeg, 6)], ["b.png", pngWith(png, 6)]] as const) {
      await addPhoto(page, name, bytes);
      await page.getByText("not a picture the app can read").waitFor();
      expect(await page.getByText("too large").count()).toBe(0);
    }
    expect(server.sent("POST /engine/classify")).toHaveLength(0);
  });
}, SLOW);

test("T-APP-5: Cmd+K and Ctrl+K open the search; arrows, Enter and Escape work; focus returns", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page) => {
    const opener = page.getByRole("button", { name: /^Search/ });
    await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
    const dialog = page.getByRole("dialog", { name: "Search" });
    const field = page.getByRole("combobox", { name: "Search" });
    const focused = () => page.evaluate(() => (document.activeElement?.textContent ?? "").trim().slice(0, 6));
    for (const key of ["Meta+k", "Control+k"]) {
      await opener.focus();
      await page.keyboard.press(key);
      await field.waitFor();
      expect(await field.evaluate((e) => e === document.activeElement)).toBe(true);
      await page.keyboard.press("Escape");
      expect(await dialog.count()).toBe(0);
      expect(await focused()).toBe("Search");
    }
    // shut and opened again at once: the first closing must not shut the second
    await page.keyboard.press("Control+k");
    await field.evaluate((e) => {
      e.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, cancelable: true }));
    });
    await Bun.sleep(100);
    expect(await dialog.count()).toBe(1);
    await page.keyboard.press("Escape");
    await page.keyboard.press("Control+k");
    await page.keyboard.press("ArrowDown");
    expect(await dialog.locator("[role=option][aria-selected=true]").textContent()).toBe("Models");
    await page.keyboard.press("Enter");
    await page.getByRole("table").waitFor();
    expect(page.url()).toEndWith("#/models");
  });
}, SLOW);

/** The drawn length of each part, in bytes at the bar's stated length. */
const drawn = (page: Page, length: number) =>
  page.locator(".tv-memory__bar").evaluate((bar, length) =>
    [...bar.querySelectorAll<HTMLElement>("[data-part]")].map((p) => [p.dataset.part, (p.getBoundingClientRect().width / bar.clientWidth) * length]), length);

const MB = 1024 ** 2;

test("T-APP-6: the memory bar's parts equal the numbers beside it", async () => {
  const models = [
    model({ id: "a", name: "Alpha", state: "loaded", memory_bytes: 300 * MB }),
    model({ id: "b", name: "Beta", state: "ready", memory_bytes: 200 * MB }),
  ];
  const state = { models, engine: engine({ memory_bytes: 700 * MB }), computerMemory: 16 * 1024 * MB };
  await withPage(state, async (page, server) => {
    await page.getByRole("table").waitFor();
    await page.locator("tbody tr a", { hasText: "Beta" }).click();
    await page.getByText("Beta would add 200 MB").waitFor();
    await page.getByText("The bar shows 1 GB of your 16 GB.").waitFor();
    const legend = (await page.locator(".tv-memory__legend").textContent())!.replace(/\s+/g, " ");
    expect(legend).toContain("Engine 400 MB");
    expect(legend).toContain("Alpha 300 MB");
    const got = await drawn(page, 1024 * MB);
    expect(got.map(([name]) => name)).toEqual(["Engine", "Alpha", "Beta"]);
    for (const [i, bytes] of [400 * MB, 300 * MB, 200 * MB].entries()) expect(got[i]![1] as number / bytes).toBeCloseTo(1, 1);
    expect(await page.locator("[data-part=Beta]").getAttribute("data-kind")).toBe("add");

    server.state.computerMemory = null;
    server.state.engine = engine({ memory_bytes: null });
    await page.getByText("This computer's memory: not known").waitFor({ timeout: 20_000 });
    expect(await page.locator("[data-part]").count()).toBe(0);
    expect((await page.locator(".tv-memory").textContent())!).toContain("What Torviello uses is not known.");
    expect((await page.locator(".tv-memory").textContent())!).not.toMatch(/\b0 (KB|MB|GB)/);
  }, { hash: "/#/models" });
}, SLOW);

test("T-APP-9: an answer that comes at once is shown within 100 ms, with no waiting sign", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page) => {
    await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
    await page.evaluate(() => {
      const seen = window as unknown as { shownAt?: number; waited?: boolean };
      new MutationObserver(() => {
        if (document.body.textContent!.includes("Reading the photo")) seen.waited = true;
        if (!seen.shownAt && document.querySelector(".tv-share__row")) seen.shownAt = performance.now();
      }).observe(document.body, { subtree: true, childList: true, characterData: true });
    });
    await send(page);
    await Bun.sleep(500);
    const got = await page.evaluate(() => {
      const seen = window as unknown as { shownAt: number; waited?: boolean };
      const answer = performance.getEntriesByType("resource").find((e) => e.name.endsWith("/engine/classify")) as PerformanceResourceTiming;
      return { after: seen.shownAt - answer.responseEnd, waited: !!seen.waited };
    });
    expect(got.waited).toBe(false);
    expect(got.after).toBeLessThan(100);
  });
}, SLOW);

test("UI-18: the sample photo gives a first answer with no file of one's own", async () => {
  await withPage({ models: [model({ state: "loaded" })] }, async (page, server) => {
    await page.getByRole("button", { name: "Try a sample photo" }).click();
    await rows(page).first().waitFor();
    const sent = server.sent("POST /engine/classify")[0]!.form.images as { name: string; bytes: Uint8Array };
    const own = await Bun.file(`${import.meta.dir}/../../../../torviello-media/assets/landing/teams-trim.jpg`).bytes();
    expect(sent.name).toBe("sample-team.jpg");
    expect(Buffer.from(sent.bytes).equals(Buffer.from(own))).toBe(true);
  });
}, SLOW);
