// Copyright (c) 2026 Torviello.
// T-APP-8: at 1440 and 390 px, every state has targets large enough and text
// and parts that can be seen.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { DETR, onnx } from "../onnx-bytes";
import { detector, engine, line, model, points, serve, settings, type State, type TestServer } from "../server";
import { addPhoto, build, launch, picture, watched, test } from "./built";
import { misses, trackContrast } from "./measure";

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

interface Look {
  state: Partial<State>;
  hash?: string;
  reach: (page: Page, server: TestServer) => Promise<void>;
}

const photo = async (page: Page) => {
  await addPhoto(page, "photo.jpg", await picture(page, "image/jpeg", 200, 100));
  await page.locator(".tv-share__row").first().waitFor();
};
const see = (words: string) => async (page: Page) => void (await page.getByText(words).filter({ visible: true }).first().waitFor());
const loaded = { models: [model({ state: "loaded" }), detector()] };

const STATES: Record<string, Look> = {
  "first start": { state: { models: [model(), detector()] }, reach: see("Try your first model") },
  "first start, downloading": { state: { models: [model({ state: "downloading", downloaded_bytes: 5_000_000 })] }, reach: see("Cancel") },
  "first start, failed": { state: { models: [model({ state: "failed", error: "The file did not match." })] }, reach: see("Download again") },
  "no photo": { state: loaded, reach: see("Try a sample photo") },
  result: {
    state: loaded,
    async reach(page, server) {
      server.note("mobilenet", "classification", { error: "Not a picture." });
      await photo(page);
      await page.locator(".tv-strip__bars [role=option]").nth(1).waitFor({ state: "attached" });
      await page.locator(".tv-share__row").first().focus();
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Tab");
    },
  },
  detection: {
    state: {
      models: [detector({ state: "loaded" })],
      detections: [{ class_id: 0, label: "dog", confidence: 0.9, box: { x: 20, y: 20, width: 60, height: 50 } }],
    },
    reach: photo,
  },
  "engine stopped": { state: { ...loaded, engine: engine({ state: "stopped", reason: "It crashed twice." }) }, reach: see("It crashed twice.") },
  "model menu": { state: loaded, reach: async (page) => page.locator("[aria-haspopup=menu]").click() },
  "not loaded": { state: { models: [model({ state: "ready" })] }, reach: see("Load") },
  search: {
    state: loaded,
    async reach(page) {
      await see("Try a sample photo")(page);
      await page.keyboard.press("Control+k");
      await page.getByRole("combobox").waitFor();
    },
  },
  models: { state: loaded, hash: "/#/models", reach: see("Memory on this computer") },
  "models, downloading": {
    state: { models: [model({ state: "downloading", downloaded_bytes: 1 })] }, hash: "/#/models", reach: see("Cancel"),
  },
  "models, delete": {
    state: { models: [model({ state: "ready" })] }, hash: "/#/models",
    async reach(page) {
      await page.getByRole("button", { name: "Delete" }).click();
      await page.getByRole("button", { name: "Keep it" }).waitFor();
    },
  },
  "add your own": {
    state: loaded, hash: "/#/models",
    async reach(page) {
      await page.getByRole("button", { name: "Add your own" }).click();
      await page.getByRole("region", { name: "Add your own" }).waitFor();
    },
  },
  "add your own, described": {
    state: loaded, hash: "/#/models",
    async reach(page) {
      await page.getByRole("button", { name: "Add your own" }).click();
      const file = Buffer.from(onnx(DETR));
      await page.setInputFiles("input[data-files]", { name: "model.onnx", mimeType: "application/octet-stream", buffer: file });
      // the usual names come from the page's own files, under its policy
      await page.getByText("80 names: person, bicycle, car").waitFor();
      await page.getByRole("button", { name: "Change something" }).click();
    },
  },
};

const PER_MODEL = [{ id: "mobilenet", requests: 6, errors: 1, p50_ms: 12, p99_ms: 48 }];
const LOG = [line(1), line(2, { level: "warn" }), line(3, { level: "error", text: "It failed." })];

Object.assign(STATES, {
  activity: {
    state: { ...loaded, points: points([0, 4, null, 2]), perModel: PER_MODEL },
    hash: "/#/activity",
    async reach(page: Page, server: TestServer) {
      server.note("mobilenet", "classification", { error: "Not a picture." });
      await see("Failed: Not a picture.")(page);
    },
  },
  "activity, empty": { state: loaded, hash: "/#/activity", reach: see("No requests to list.") },
  logs: {
    state: { ...loaded, logs: LOG }, hash: "/#/logs",
    async reach(page: Page) {
      await page.locator(".tv-log__lines [role=option]").nth(2).click();
    },
  },
  api: { state: loaded, hash: "/#/api", reach: see("Your address") },
  settings: {
    state: { ...loaded, settings: settings({ port: 8430, sessions: 2 }) }, hash: "/#/settings",
    async reach(page: Page) {
      await page.getByLabel("Threads").fill("2");
      await see("Waiting for a restart")(page);
    },
  },
  "settings, leaving": {
    state: loaded, hash: "/#/settings",
    async reach(page: Page) {
      await page.getByLabel("Threads").fill("2");
      await page.evaluate(() => (location.hash = "#/logs"));
      await page.getByRole("button", { name: "Stay here" }).waitFor();
    },
  },
});

for (const [width, smallest] of [[1440, 24], [390, 44]] as const) {
  test(`T-APP-8: targets and contrast at ${width} px`, async () => {
    const found: Record<string, string[]> = {};
    for (const [name, look] of Object.entries(STATES)) {
      const server = serve(look.state, built.folder);
      const { page, wrong } = await watched(browser, server.url, width);
      await page.goto(server.url + (look.hash ?? ""));
      page.setDefaultTimeout(20_000);
      await look.reach(page, server).catch((e: Error) => wrong.push(`not reached: ${e.message.slice(0, 200)}`));
      await page.mouse.move(0, 0);
      const got = [...(await misses(page, smallest)), ...wrong];
      if (name === "detection") {
        const track = await trackContrast(page);
        if (track < 3) got.push(`part ${track.toFixed(2)} slider track`);
      }
      if (name === "models, downloading") {
        const track = await trackContrast(page, "progress");
        if (track < 3) got.push(`part ${track.toFixed(2)} progress track`);
      }
      if (got.length) found[name] = got;
      await page.close();
      server.stop();
    }
    expect(found).toEqual({});
  }, SLOW);
}
