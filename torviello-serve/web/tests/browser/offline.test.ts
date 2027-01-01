// Copyright (c) 2026 Torviello.
// FR-9, the page's side: with every address but Serve's own refused, each screen
// still works and a photo is answered. The page asks no other address at all.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser } from "playwright-core";

import { model, serve } from "../server";
import { addPhoto, build, launch, picture, watched, test } from "./built";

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

test("with nothing but Serve to be reached, every screen works", async () => {
  const server = serve({ models: [model({ state: "loaded" })] }, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  const outside: string[] = [];
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === new URL(server.url).origin || url.protocol === "blob:" || url.protocol === "data:") return route.continue();
    outside.push(url.href);
    return route.abort();
  });
  await page.goto(server.url);
  await addPhoto(page, "cat.png", await picture(page, "image/png"), "image/png");
  await page.locator(".tv-share__row").first().waitFor();
  for (const [screen, label, words] of [
    ["models", "Models", "MobileNetV4 small"], ["activity", "Activity", "Latest requests"], ["logs", "Logs", "Level"],
    ["api", "API", "curl"], ["settings", "Settings", "Model folder"],
  ]) {
    await page.evaluate((to) => (location.hash = `#/${to}`), screen);
    await page.locator(`[aria-label="${label}"].tv-screen`).getByText(words!).filter({ visible: true }).first().waitFor();
  }
  expect(outside).toEqual([]);
  expect(wrong).toEqual([]);
  // and another address is refused: the block is there
  await page.goto("http://example.invalid/").catch(() => null);
  expect(outside).toEqual(["http://example.invalid/"]);
  await page.close();
  server.stop();
}, SLOW);
