// Copyright (c) 2026 Torviello.
// A button that sends is pressed again and again while the answer is slow: one
// call leaves. A call that failed may be sent again.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { engine, model, serve, settings, type State, type TestServer } from "../server";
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

async function at(state: Partial<State>, hash: string, body: (page: Page, server: TestServer) => Promise<void>, refused: number[] = []) {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  try {
    page.setDefaultTimeout(30_000);
    await page.goto(server.url + hash);
    await body(page, server);
    expect(wrong.filter((w) => !refused.some((status) => w.includes(`status of ${status} `)))).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).filter({ visible: true });

/** Enter, then Enter and Space every 300 ms until the slow answers are in. */
async function hammer(page: Page, name: string): Promise<void> {
  await button(page, name).focus();
  await page.keyboard.press("Enter");
  for (let i = 0; i < 12; i++) {
    await page.waitForTimeout(150);
    await page.keyboard.press("Enter");
    await page.waitForTimeout(150);
    await page.keyboard.press("Space");
  }
}

const changes = (server: TestServer) => server.requests.filter((r) => r.method !== "GET").map((r) => `${r.method} ${r.path}`);

async function choose(page: Page, server: TestServer): Promise<void> {
  await button(page, "Add your own").click();
  await page.locator("input[data-files]:not([disabled])").waitFor({ state: "attached" });
  await page.setInputFiles("input[data-files]", { name: "pets.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx(CLASSIFIER)) });
  await button(page, "Add model").waitFor();
}

const loaded = () => [model({ state: "loaded" })];

test("Add model: one import while the list is slow", async () => {
  await at({ models: loaded() }, "/#/models", async (page, server) => {
    await choose(page, server);
    server.state.slow["GET /api/models"] = 2500;
    await hammer(page, "Add model");
    expect(changes(server)).toEqual(["POST /api/models/import"]);
  });
}, SLOW);

test("Add model: a failed import can be sent again", async () => {
  await at({ models: loaded() }, "/#/models", async (page, server) => {
    await choose(page, server);
    server.state.refuse["POST /api/models/import"] = { status: 422, detail: "The model could not be loaded." };
    await button(page, "Add model").click();
    await page.getByText("The model could not be loaded.").waitFor();
    await button(page, "Add model").click();
    await button(page, "Try it").waitFor();
    expect(server.sent("POST /api/models/import")).toHaveLength(2);
  }, [422]);
}, SLOW);

const SENDING: [string, Partial<State>, string, string, string, string?][] = [
  ["Download", { models: [model()] }, "/#/models", "Download 15 MB", "POST /engine/models/mobilenet/download"],
  ["Cancel", { models: [model({ state: "downloading", downloaded_bytes: 5 })] }, "/#/models", "Cancel", "DELETE /engine/models/mobilenet/download"],
  ["Load", { models: [model({ state: "ready" })] }, "/#/models", "Load", "POST /engine/models/mobilenet/load"],
  ["Unload", { models: loaded() }, "/#/models", "Unload", "POST /engine/models/mobilenet/unload"],
  ["Delete", { models: [model({ state: "ready" })] }, "/#/models", "Delete MobileNetV4 small", "DELETE /engine/api/v1/models/mobilenet", "Delete"],
  ["first start: Download", { models: [model()] }, "", "Download", "POST /engine/models/mobilenet/download"],
  ["top bar: Load", { models: [model({ state: "ready" })] }, "", "Load", "POST /engine/models/mobilenet/load"],
  ["Start the engine again", { models: loaded(), engine: engine({ state: "stopped", reason: "Gone." }) }, "", "Start the engine again", "POST /api/engine/restart"],
];

for (const [what, state, hash, name, call, first] of SENDING) {
  test(`${what}: one call while the answers are slow`, async () => {
    await at({ ...state }, hash, async (page, server) => {
      if (first) await button(page, first).click();
      await button(page, name).waitFor();
      server.state.slow[call] = 1200;
      server.state.slow["GET /api/models"] = 1200;
      server.state.slow["GET /api/status"] = 1200;
      await hammer(page, name);
      expect(changes(server)).toEqual([call]);
    });
  }, SLOW);
}

test("Try again: one call while the answer is slow", async () => {
  await at({ models: loaded(), refuse: { "POST /engine/classify": { status: 503, detail: "Busy." } } }, "", async (page, server) => {
    await button(page, "Try a sample photo").click();
    await button(page, "Try again").waitFor();
    server.state.slow["POST /engine/classify"] = 1500;
    await hammer(page, "Try again");
    expect(server.sent("POST /engine/classify")).toHaveLength(2);
  }, [503]);
}, SLOW);

test("Save and Restart in Settings: one call each while the answers are slow", async () => {
  await at({ models: loaded() }, "/#/settings", async (page, server) => {
    await page.getByLabel("Port").fill("8430");
    server.state.slow["PUT /api/settings"] = 1500;
    await hammer(page, "Save settings");
    expect(server.sent("PUT /api/settings")).toHaveLength(1);
    await button(page, "Restart the engine").waitFor();
    server.state.slow["POST /api/engine/restart"] = 1200;
    server.state.slow["GET /api/settings"] = 2000;
    server.state.slow["GET /api/status"] = 1200;
    await hammer(page, "Restart the engine");
    expect(server.sent("POST /api/engine/restart")).toHaveLength(1);
  });
}, SLOW);

/** The focused element's name and words. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const e = document.activeElement as HTMLElement;
    return { name: e.getAttribute("aria-label") ?? "", words: e.textContent!.replace(/\s+/g, " ").trim(), body: e === document.body };
  });

for (const width of [1440, 390]) {
  test(`the engine comes back under the focus, said once, at ${width} px`, async () => {
    const server = serve({ models: loaded(), engine: engine({ state: "stopped", reason: "Gone." }) }, built.folder);
    const { page, wrong } = await watched(browser, server.url, width);
    try {
      await page.goto(server.url);
      await button(page, "Start the engine again").focus();
      await page.keyboard.press("Enter");
      await page.getByText("The engine is starting.").waitFor();
      await page.waitForTimeout(200);
      expect((await focused(page)).words).toBe("The engine is starting.");
      // the focus reads it; no live region says it too
      const live = () => page.evaluate(() => [...document.querySelectorAll('[role="status"], [aria-live]')].map((e) => e.textContent!.replace(/\s+/g, " ").trim()).filter((t) => t.includes("engine")));
      expect(await live()).toEqual([]);
      server.state.engine = engine();
      await page.getByText("The engine is running.").first().waitFor();
      await page.waitForTimeout(200);
      // this page never saw it running, so not "again"
      expect((await focused(page)).words).toBe("The engine is running.");
      expect(await live()).toEqual(["The engine is running."]);
      expect(wrong).toEqual([]);
    } finally {
      await page.close();
      server.stop();
    }
  }, SLOW);
}

test("a focused row that disappears hands the focus to no other model's progress", async () => {
  const mine = model({ id: "mine", name: "pets", source: "user", state: "ready" });
  await at({ models: [model({ state: "downloading", downloaded_bytes: 5_000_000 }), mine] }, "/#/models", async (page, server) => {
    await page.getByRole("link", { name: "pets" }).focus();
    server.state.models = server.state.models.filter((m) => m.id !== "mine");
    await page.getByRole("link", { name: "pets" }).waitFor({ state: "detached" });
    await page.waitForTimeout(200);
    // on the list's own heading, not on the other model's progress
    expect(await focused(page)).toEqual({ name: "", words: "Memory on this computer", body: false });
  });
}, SLOW);

test("after a sample photo the focused work area has a name", async () => {
  await at({ models: loaded() }, "", async (page) => {
    await button(page, "Try a sample photo").focus();
    await page.keyboard.press("Enter");
    await page.locator(".tv-share__row").first().waitFor();
    await page.waitForTimeout(200);
    expect((await focused(page)).name).toBe("Photo");
  });
}, SLOW);
