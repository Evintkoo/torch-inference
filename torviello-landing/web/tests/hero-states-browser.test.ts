// Copyright (c) 2026 Torviello.
// TD-10, in a real browser: the page built without a release that holds Serve
// and built with one. Nothing in or above the hero and the fact strip may differ
// in place, at any width.
import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, type Browser } from "playwright-core";
import { build } from "vite";

import { parseReleases } from "../src/content/releases";
import recorded from "./fixtures/github-releases.json";
import { withServeRelease } from "./fixtures/serve-release";

const WEB = join(import.meta.dir, "..");
// narrow phones, where the two actions wrap, the single column, two columns
const WIDTHS = [320, 360, 390, 430, 467, 600, 768, 781, 900, 1024, 1100, 1440];
const folders: string[] = [];
const servers: { stop: () => void; url: URL }[] = [];
let browser: Browser;

/** The site as built from these releases, served from a folder of its own. */
async function site(raw: unknown) {
  const folder = mkdtempSync(join(tmpdir(), "tv-hero-"));
  folders.push(folder);
  const data = JSON.stringify(parseReleases(raw));
  await build({
    root: WEB,
    configFile: join(WEB, "vite.config.ts"),
    mode: "production",
    logLevel: "error",
    build: { outDir: folder, emptyOutDir: true },
    plugins: [{ name: "releases", enforce: "pre", transform: (_code, id) => (id.endsWith("/content/releases.json") ? data : null) }],
  });
  const server = Bun.serve({
    port: 0,
    fetch: async (request) => {
      const path = new URL(request.url).pathname;
      const file = Bun.file(folder + (path.endsWith("/") ? `${path}index.html` : path));
      return (await file.exists()) ? new Response(file) : new Response("", { status: 404 });
    },
  });
  servers.push(server);
  return server.url.href;
}

let without = "";
let withServe = "";

beforeAll(async () => {
  without = await site(recorded);
  withServe = await site(withServeRelease());
  browser = await chromium.launch({ channel: "chrome" });
}, 120_000);

afterAll(async () => {
  await browser?.close();
  for (const server of servers) server.stop();
  for (const folder of folders) rmSync(folder, { recursive: true, force: true });
}, 60_000);

async function places(url: string, width: number) {
  const page = await browser.newPage({ viewport: { width, height: 900 }, reducedMotion: "reduce" });
  await page.goto(url, { waitUntil: "networkidle" });
  await page.locator(".tv-engine canvas").waitFor();
  await page.evaluate(() => document.fonts.ready);
  const found = await page.evaluate(() => {
    const top = (selector: string) => {
      const box = document.querySelector(selector)!.getBoundingClientRect();
      return [Math.round(box.x), Math.round(box.y + scrollY), Math.round(box.height)];
    };
    const action = document.querySelector<HTMLElement>(".tv-hero__actions a")!;
    const link = [...document.querySelectorAll<HTMLElement>(".tv-hero__secondary")].find((a) => a.checkVisibility({ visibilityProperty: true }))!;
    const spot = link.getBoundingClientRect();
    return {
      still: { h1: top("h1"), action: top(".tv-hero__actions a"), drawing: top(".tv-hero__visual"), hero: top(".tv-hero"), facts: top(".tv-facts") },
      label: action.textContent!.trim(),
      linkTakesClicks: link.contains(document.elementFromPoint(spot.x + spot.width / 2, spot.y + spot.height / 2)),
      sideways: document.documentElement.scrollWidth - innerWidth,
    };
  });
  await page.close();
  return found;
}

test("offering Serve moves nothing in or above the hero and the fact strip (TD-10)", async () => {
  const moved: Record<number, unknown> = {};
  for (const width of WIDTHS) {
    const [off, on] = [await places(without, width), await places(withServe, width)];
    expect([off.label, on.label]).toEqual(["Get started", "Try it on your computer"]);
    expect([width, on.linkTakesClicks, on.sideways]).toEqual([width, true, 0]);
    if (JSON.stringify(off.still) !== JSON.stringify(on.still)) moved[width] = { off: off.still, on: on.still };
  }
  expect(moved).toEqual({});
}, 180_000);
