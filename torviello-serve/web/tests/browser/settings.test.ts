// Copyright (c) 2026 Torviello.
// Settings on the running page: a saved value is never undone, lost or
// reported as saved when it is not.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { serve, settings, type State, type TestServer } from "../server";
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

async function at(state: Partial<State>, body: (page: Page, server: TestServer) => Promise<void>, refused: number[] = []) {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  try {
    page.setDefaultTimeout(30_000);
    await page.goto(server.url + "/#/settings");
    await page.getByLabel("Port").waitFor();
    await body(page, server);
    expect(wrong.filter((w) => !refused.some((status) => w.includes(`status of ${status} `)))).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

const save = (page: Page) => page.getByRole("button", { name: "Save settings" }).click();
const line = (page: Page) => page.locator("form [role=status]").last();
const value = (page: Page, label: string) => page.getByLabel(label, { exact: true }).inputValue();
const puts = (server: TestServer) => server.sent("PUT /api/settings").length;

/** Waits for the next question about the settings to leave the page. */
async function asked(server: TestServer): Promise<void> {
  const before = server.sent("GET /api/settings").length;
  while (server.sent("GET /api/settings").length === before) await Bun.sleep(20);
}

test("an answer asked before a save and given after it undoes nothing", async () => {
  await at({}, async (page, server) => {
    await page.getByLabel("Threads").fill("3");
    // Chrome would hold the save behind a slow question for the same address, so
    // one answer is taken at once and handed to the page late
    let late = 0;
    await page.route("**/api/settings", async (route) => {
      if (route.request().method() !== "GET" || late) return route.continue();
      late = 1;
      const old = await route.fetch();
      await Bun.sleep(1500);
      await route.fulfill({ response: old });
      late = 2;
    });
    while (!late) await Bun.sleep(20);
    await save(page);
    while (late < 2) await Bun.sleep(20);
    await page.waitForTimeout(300);
    expect(await value(page, "Threads")).toBe("3");
    await page.getByLabel("Sessions").fill("2");
    await save(page);
    while (puts(server) < 2) await Bun.sleep(20);
    expect([server.state.settings.threads, server.state.settings.sessions]).toEqual([3, 2]);
  });
}, SLOW);

test('a new change after a save reads "Not saved yet."', async () => {
  await at({}, async (page) => {
    await page.getByLabel("Threads").fill("3");
    await save(page);
    await page.getByText("Saved. Restart the engine to use it.").waitFor();
    await page.getByLabel("Sessions").fill("2");
    await page.waitForTimeout(100);
    expect(await line(page).textContent()).toBe("Not saved yet.");
  });
}, SLOW);

test("a value saved before is saved again after the settings changed elsewhere", async () => {
  await at({}, async (page, server) => {
    await page.getByLabel("Port").fill("8430");
    await save(page);
    await page.getByText("Saved.", { exact: false }).first().waitFor();
    server.state.settings = settings({ port: 8500 });
    await page.waitForFunction(() => [...document.querySelectorAll("input")].some((i) => i.value === "8500"), null, { timeout: 20_000 });
    // what was said about the earlier save is no longer true of these
    expect(await line(page).textContent()).toBe("");
    await page.getByLabel("Port").fill("8430");
    await save(page);
    while (puts(server) < 2) await Bun.sleep(20);
    expect(server.state.settings.port).toBe(8430);
  });
}, SLOW);

test("a field not typed in follows a change made elsewhere, and saving does not put the old value back", async () => {
  await at({}, async (page, server) => {
    await page.getByLabel("Threads").fill("3");
    server.state.settings = settings({ port: 8500 });
    await asked(server);
    await asked(server);
    expect([await value(page, "Port"), await value(page, "Threads")]).toEqual(["8500", "3"]);
    await save(page);
    while (puts(server) < 1) await Bun.sleep(20);
    expect([server.state.settings.port, server.state.settings.threads]).toEqual([8500, 3]);
  });
}, SLOW);

test("nothing typed, nothing is sent, and that is said", async () => {
  await at({}, async (page, server) => {
    await save(page);
    await page.getByText("Nothing has changed.").waitFor();
    await page.waitForTimeout(300);
    expect(puts(server)).toBe(0);
  });
}, SLOW);

test("a port that cannot be used names no address, and the refusal is in view with its field", async () => {
  await at({}, async (page) => {
    await page.getByLabel("Port").fill("80");
    await page.waitForTimeout(100);
    expect(await page.getByText("The new address is", { exact: false }).count()).toBe(0);
    await save(page);
    await page.getByText("Use 1024 to 65535.").waitFor();
    await page.waitForTimeout(200);
    const work = (await page.locator("section[aria-label=Settings] .tv-screen__work").boundingBox())!;
    for (const part of [page.getByLabel("Port"), line(page)]) {
      const box = (await part.boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(work.y);
      expect(box.y + box.height).toBeLessThanOrEqual(work.y + work.height + 1);
    }
  }, [422]);
}, SLOW);

test("the switch looks like a switch: a track, a knob that moves, and its state in words", async () => {
  for (const width of [1440, 390]) {
    await at({}, async (page) => {
      await page.setViewportSize({ width, height: 900 });
      const control = page.getByRole("switch", { name: "Neural Engine" });
      const look = () => control.evaluate((button) => {
        const canvas = document.createElement("canvas");
        const draw = canvas.getContext("2d", { willReadFrequently: true })!;
        const paint = (...layers: string[]) => {
          draw.clearRect(0, 0, 1, 1);
          for (const layer of layers) {
            draw.fillStyle = layer;
            draw.fillRect(0, 0, 1, 1);
          }
          const [r, g, b] = [...draw.getImageData(0, 0, 1, 1).data].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
          return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
        };
        const ratio = (a: number, b: number) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
        const style = (e: Element) => getComputedStyle(e);
        const [track, knob] = [button.querySelector(".tv-switch__track")!, button.querySelector(".tv-switch__knob")!];
        const page = style(document.body).backgroundColor;
        const inside = paint(page, style(track).backgroundColor);
        return {
          words: button.textContent!.trim(),
          knob: knob.getBoundingClientRect().x - track.getBoundingClientRect().x,
          // the button itself is bare; the track is what is seen
          bare: style(button).borderTopStyle === "none" && style(button).backgroundColor === "rgba(0, 0, 0, 0)",
          edge: ratio(paint(page, style(track).borderTopColor), paint(page)) >= 3,
          mark: ratio(paint(page, style(track).backgroundColor, style(knob).backgroundColor), inside) >= 3,
        };
      });
      const on = await look();
      expect(on).toMatchObject({ words: "On", bare: true, edge: true, mark: true });
      await control.click();
      await page.mouse.move(0, 0);
      await page.waitForTimeout(200);
      const off = await look();
      expect(off).toMatchObject({ words: "Off", bare: true, edge: true, mark: true });
      expect(on.knob - off.knob).toBeGreaterThan(8);
    });
  }
}, SLOW);
