// Copyright (c) 2026 Torviello.
// The later screens in a real browser: the log follows until scrolled, holds
// 5,000 lines and stays quick; keys after a control has gone do nothing.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { line, model, serve, type State, type TestServer } from "../server";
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

async function at(state: Partial<State>, width: number, hash: string, body: (page: Page, server: TestServer) => Promise<void>,
  refused: number[] = []): Promise<void> {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url, width);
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

/** How far the log is from its newest line. */
const below = (page: Page) => page.locator(".tv-log__lines").evaluate((e) => Math.round(e.scrollHeight - e.scrollTop - e.clientHeight));
/** A row by its own words: in the list's whole text "line 30" runs into the next time, "10:". */
const row = (page: Page, n: number) => page.locator(".tv-log__lines [role=option]").filter({ hasText: new RegExp(`line ${n}$`) });
const many = (n: number) => Array.from({ length: n }, (_, i) => line(i + 1, i % 50 ? {} : { text: "long ".repeat(400) }));

test("the log follows the newest line until the person scrolls up, and says so", async () => {
  await at({ logs: many(300) }, 1440, "/#/logs", async (page, server) => {
    await row(page, 300).waitFor();
    await page.getByText("Following the newest line.").waitFor();
    server.state.logs.push(line(301));
    await row(page, 301).waitFor();
    expect(await below(page)).toBeLessThanOrEqual(1);
    await page.locator(".tv-log__lines").hover();
    await page.mouse.wheel(0, -600);
    await page.getByText("Follow is off because you scrolled up.").waitFor();
    const held = await below(page);
    server.state.logs.push(line(302));
    await page.getByText("1 newer below.").waitFor();
    expect(await below(page)).toBeGreaterThan(held);
    await page.getByRole("button", { name: "Follow", exact: true }).focus();
    await page.keyboard.press("Enter");
    await page.getByText("Following the newest line.").waitFor();
    expect(await below(page)).toBeLessThanOrEqual(1);
    // the button has gone: the message has the focus, and a second press does nothing
    expect(await page.evaluate(() => document.activeElement!.textContent!.trim())).toBe("Following the newest line.");
  });
}, SLOW);

test("T-WEB-6: 5,000 lines with markup and long words stay quick and inside the page", async () => {
  const logs = many(6000);
  logs.push(line(6001, { text: `<img src=x onerror=alert(1)> ${"y".repeat(5000)} \u001b[31m \u202e` }));
  for (const width of [1440, 390]) {
    await at({ logs }, width, "/#/logs", async (page) => {
      await page.locator(".tv-log__lines [role=option]").nth(4999).waitFor({ state: "attached" });
      expect(await page.locator(".tv-log__lines [role=option]").count()).toBe(5000);
      expect(await page.locator(".tv-log img").count()).toBe(0);
      expect(await sideways(page)).toBeLessThanOrEqual(0);
      // a press is answered at once
      const took = await page.evaluate(async () => {
        const rows = document.querySelectorAll<HTMLElement>(".tv-log__lines [role=option]");
        const from = performance.now();
        rows[rows.length - 2]!.click();
        await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
        return performance.now() - from;
      });
      expect(took).toBeLessThan(500);
      await page.locator(".tv-log__lines").focus();
      await page.keyboard.press("ArrowUp");
      expect(await page.locator(".tv-log__lines [aria-selected=true]").count()).toBe(1);
    });
  }
}, SLOW);

test("leaving Settings asks once, with the safe answer under the focus", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "/#/settings", async (page) => {
    // with nothing typed the screen is left at once
    await page.getByRole("link", { name: "Logs" }).click();
    await page.getByRole("heading", { name: "Logs" }).waitFor();
    expect(await page.getByRole("alertdialog").count()).toBe(0);
    await page.getByRole("link", { name: "Settings" }).click();
    await page.getByLabel("Threads").fill("3");
    await page.getByRole("link", { name: "Models" }).click();
    const stay = page.getByRole("button", { name: "Stay here" });
    await stay.waitFor();
    expect(await stay.evaluate((e) => e === document.activeElement)).toBe(true);
    await page.keyboard.press("Escape");
    expect(await page.getByRole("alertdialog").count()).toBe(0);
    expect(page.url()).toEndWith("#/settings");
    expect(await page.getByLabel("Threads").inputValue()).toBe("3");
    await page.getByRole("link", { name: "Models" }).click();
    await page.getByRole("button", { name: "Leave without saving" }).click();
    await page.getByRole("table").waitFor();
    expect(page.url()).toEndWith("#/models");
    // what was typed and not saved is gone
    await page.getByRole("link", { name: "Settings" }).click();
    expect(await page.getByLabel("Threads").inputValue()).toBe("0");
  });
}, SLOW);

test("on a phone API and Settings are under More", async () => {
  await at({}, 390, "", async (page) => {
    expect(await page.getByRole("link", { name: "Settings" }).filter({ visible: true }).count()).toBe(0);
    await page.getByRole("button", { name: "More" }).click();
    await page.getByRole("link", { name: "API" }).click();
    await page.getByRole("button", { name: "Copy the address" }).waitFor();
    expect(await page.getByRole("button", { name: "More" }).getAttribute("data-current")).toBe("true");
  });
}, SLOW);

test("restarting from Settings leaves the focus on no button", async () => {
  await at({}, 1440, "/#/settings", async (page, server) => {
    await page.getByLabel("Threads").fill("3");
    await page.getByRole("button", { name: "Save settings" }).click();
    const restart = page.getByRole("button", { name: "Restart the engine" });
    await restart.focus();
    await page.keyboard.press("Enter");
    await restart.waitFor({ state: "detached" });
    await page.waitForTimeout(200);
    expect(await page.evaluate(() => document.activeElement!.matches("button, a, input, body"))).toBe(false);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Space");
    expect(server.sent("POST /api/engine/restart")).toHaveLength(1);
  });
}, SLOW);

test("a refused save brings the marked field into view and keeps the button's focus", async () => {
  await at({}, 1440, "/#/settings", async (page) => {
    await page.getByLabel("Port").fill("80");
    await page.getByRole("button", { name: "Save settings" }).click();
    await page.getByText("Use 1024 to 65535.").waitFor();
    await page.waitForTimeout(100);
    const [field, work] = await Promise.all([page.getByLabel("Port").boundingBox(), page.locator("section[aria-label=Settings] .tv-screen__work").boundingBox()]);
    expect(field!.y).toBeGreaterThanOrEqual(work!.y);
    expect(field!.y + field!.height).toBeLessThanOrEqual(work!.y + work!.height);
  }, [422]);
}, SLOW);

test("Activity has one Pause, the other screens the strip's", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "/#/activity", async (page) => {
    const buttons = () => page.getByRole("button", { name: /^(Pause|Continue)$/ }).filter({ visible: true });
    await buttons().first().waitFor();
    expect(await buttons().count()).toBe(1);
    await buttons().click();
    await page.getByText("paused", { exact: true }).waitFor();
    await page.getByRole("link", { name: "Logs" }).click();
    expect(await buttons().count()).toBe(1);
  });
}, SLOW);

test("the API screen says each call's heading once", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "/#/api", async (page) => {
    await page.locator("section[aria-label=API] pre").waitFor();
    expect(await page.locator("section[aria-label=API]").getByText("Call it from your code").count()).toBe(0);
    await page.getByRole("link", { name: "Playground" }).click();
    await page.getByRole("heading", { name: "Call it from your code" }).waitFor();
  });
}, SLOW);

test("the code block's heading starts where the answer's does", async () => {
  await at({ models: [model({ state: "loaded" })] }, 1440, "/#/playground", async (page) => {
    const left = async (name: string) => (await page.getByText(name, { exact: true }).boundingBox())!.x;
    await page.getByRole("button", { name: "Try a sample photo" }).click();
    await page.getByText("Best matches", { exact: true }).waitFor();
    expect(Math.abs((await left("Call it from your code")) - (await left("Best matches")))).toBeLessThanOrEqual(1);
  });
}, SLOW);
