// Copyright (c) 2026 Torviello.
// The running page says what it does not know: not loaded yet, failed, or
// empty are three things, and a number nobody gave is never shown.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { engine, line, model, points, serve, type State, type TestServer } from "../server";
import { build, launch, sideways, watched, test } from "./built";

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

async function at(state: Partial<State>, hash: string, body: (page: Page, server: TestServer) => Promise<void>) {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url);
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

const screen = (page: Page, name: string) => page.locator(`section[aria-label=${name}]`);
const words = async (page: Page, name: string) => (await screen(page, name).innerText()).replace(/\s+/g, " ");
const loaded = () => [model({ state: "loaded" })];
const EMPTY = "No requests to list.";

test("a chart's words give the readings, not the floor of its axis", async () => {
  const series = points([null, null, 3, null]).map((p) => ({ ...p, memory_bytes: 1200 * 1024 ** 2 }));
  await at({ points: series }, "/#/activity", async (page) => {
    await page.locator(".tv-chart__summary").first().waitFor({ state: "attached" });
    const said = await page.locator(".tv-chart__summary").allTextContents();
    expect(said.find((t) => t.startsWith("Requests per second"))).toEndWith(": 3 req/s.");
    expect(said.find((t) => t.startsWith("Memory"))).toContain("Lowest 1,200 MB, highest 1,200 MB");
  });
}, SLOW);

test("the latest requests are loading, then listed or empty; a list that cannot be read is said", async () => {
  await at({ slow: { "GET /api/requests": 3000 } }, "/#/activity", async (page) => {
    await page.getByText("Fetching the latest requests…").waitFor();
    // the heading names what is loading
    expect(await page.getByText("Latest requests", { exact: true }).isVisible()).toBe(true);
    expect(await words(page, "Activity")).not.toContain(EMPTY);
    await page.getByText(EMPTY).waitFor();
  });
  await at({ garbled: { "GET /api/requests": '{"requests":3}' } }, "/#/activity", async (page, server) => {
    await screen(page, "Activity").getByText("Serve sent an answer this page cannot read.", { exact: false }).waitFor();
    expect(await words(page, "Activity")).not.toContain(EMPTY);
    // and the reason stands under its own heading, not under the table before
    expect(await words(page, "Activity")).toContain("Latest requests Serve sent an answer this page cannot read.");
    expect(await page.locator(".tv-strip").innerText()).not.toContain("request shows here");
    delete server.state.garbled["GET /api/requests"];
    await page.getByText(EMPTY).waitFor();
  });
}, SLOW);

test("Pause ends when the screen is left or another model chosen", async () => {
  await at({ models: loaded(), points: points([1, 2]) }, "/#/activity", async (page) => {
    const pause = () => screen(page, "Activity").getByRole("button", { name: "Pause", exact: true });
    const paused = () => page.getByText("Paused:", { exact: false }).count();
    await pause().click();
    await page.getByRole("link", { name: "Logs" }).click();
    expect(await page.locator(".tv-strip__pause").textContent()).toBe("Pause");
    await page.getByRole("link", { name: "Activity" }).click();
    await pause().waitFor();
    expect(await paused()).toBe(0);
    await pause().click();
    await page.locator("#activity-model").selectOption("mobilenet");
    await pause().waitFor();
    expect(await paused()).toBe(0);
  });
}, SLOW);

for (const [what, call, body] of [
  ["a log line without its fields", "GET /api/logs", '{"lines":[{"seq":1}],"next":1}'],
  ["a log answer without next", "GET /api/logs", '{"lines":[]}'],
  ["a settings answer of words", "GET /api/settings", '{"settings":"a","active":"b","limits":"c"}'],
  ["a model without a name", "GET /api/models", '{"models":[{"id":"x"}],"disk_free_bytes":1,"computer_memory_bytes":1,"available_memory_bytes":1}'],
  ["a reading of words", "GET /api/activity", '{"now":1,"points":[{"at":"noon"}],"models":[]}'],
] as const) {
  test(`${what} is said to be unreadable, and nothing breaks`, async () => {
    const name = call.endsWith("logs") ? "Logs" : call.endsWith("settings") ? "Settings" : "Activity";
    await at({ garbled: { [call]: body }, logs: [line(1)] }, `/#/${name.toLowerCase()}`, async (page, server) => {
      await page.getByText("Serve sent an answer this page cannot read.", { exact: false }).first().waitFor();
      expect(await page.getByText("Fetching the log…").count()).toBe(0);
      delete server.state.garbled[call];
      await page.getByText("cannot read", { exact: false }).first().waitFor({ state: "detached" });
    });
  }, SLOW);
}

test("no model and no reading is not an hour without requests", async () => {
  const unknown = points([null, null]).map((p) => ({ ...p, errors: null, queue: null }));
  await at({ models: [], points: unknown }, "/#/activity", async (page) => {
    await page.locator(".tv-chart__summary").first().waitFor({ state: "attached" });
    expect(await words(page, "Activity")).not.toContain("No requests in this hour");
    expect(await words(page, "Activity")).not.toContain("No model was asked");
  });
}, SLOW);

test("Back with unsaved settings keeps every step of the history", async () => {
  await at({}, "/#/playground", async (page) => {
    await page.getByRole("link", { name: "Models" }).click();
    await page.getByRole("link", { name: "Settings" }).click();
    await page.getByLabel("Threads").fill("3");
    await page.goBack();
    await page.getByRole("button", { name: "Stay here" }).click();
    await page.waitForURL(/#\/settings$/);
    await page.goBack();
    await page.getByRole("button", { name: "Leave without saving" }).click();
    await page.waitForURL(/#\/models$/);
    await page.goBack();
    await page.waitForURL(/#\/playground$/);
    await page.goForward();
    await page.waitForURL(/#\/models$/);
    await page.goForward();
    await page.waitForURL(/#\/settings$/);
  });
}, SLOW);

test("engine trouble after a press is read out again, and good news does not stay", async () => {
  await at({ models: loaded(), engine: engine({ state: "stopped", reason: "Gone." }) }, "", async (page, server) => {
    const read = () => page.evaluate(() =>
      [...document.querySelectorAll('[role="status"], [aria-live]')].map((e) => e.textContent!.replace(/\s+/g, " ").trim()).filter((t) => t.includes("engine")));
    await page.getByRole("button", { name: "Start the engine again" }).click();
    await page.getByText("The engine is starting.").first().waitFor();
    server.state.engine = engine();
    await page.getByText("The engine is running.").first().waitFor();
    server.state.engine = engine({ state: "restarting" });
    await page.getByText("The engine stopped and is starting again.").first().waitFor();
    await page.waitForTimeout(300);
    expect(await read()).toEqual(["The engine stopped and is starting again."]);
    server.state.engine = engine();
    await page.getByText("The engine is running again.").first().waitFor();
    await page.locator(".tv-strip").first().click({ position: { x: 5, y: 5 } });
    await page.locator(".tv-app__notice p").waitFor({ state: "detached", timeout: 30_000 });
  });
}, SLOW);

test("a page that never saw the engine running does not say it runs again", async () => {
  await at({ models: loaded(), engine: engine({ state: "starting" }) }, "", async (page, server) => {
    await page.getByText("The engine is starting.").first().waitFor();
    server.state.engine = engine();
    await page.getByText("The engine is running.").first().waitFor();
    expect(await page.getByText("running again").count()).toBe(0);
  });
}, SLOW);

test("a slow request list does not hold the models back", async () => {
  await at({ models: loaded(), slow: { "GET /api/requests": 20_000 } }, "/#/models", async (page) => {
    await screen(page, "Models").getByText("MobileNetV4 small").first().waitFor({ timeout: 5_000 });
  });
}, SLOW);

test("time before Serve started is a gap in the charts, not a zero", async () => {
  const series = points([null, null, 2, 3]).map((p) => (p.rps === null ? { ...p, errors: null } : p));
  await at({ points: series }, "/#/activity", async (page) => {
    await page.locator(".tv-chart__summary").first().waitFor({ state: "attached" });
    const said = await page.locator(".tv-chart__summary").allTextContents();
    expect(said.find((t) => t.startsWith("Requests per second"))).toContain("2 readings");
    expect(said.find((t) => t.startsWith("Errors"))).toContain("2 readings");
  });
}, SLOW);

test("a reason of 200 characters fits the requests at 390, spaces or none", async () => {
  await at({ models: loaded(), points: points([1]) }, "/#/activity", async (page, server) => {
    await page.setViewportSize({ width: 390, height: 844 });
    for (const error of ["x".repeat(200), "The picture could not be read because it is broken. ".repeat(4).slice(0, 200)]) {
      server.note("mobilenet", "classification", { error });
      await page.getByText(`Failed: ${error.trim()}`).waitFor();
    }
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    const work = screen(page, "Activity").locator(".tv-screen__work");
    expect(await work.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
  });
}, SLOW);
