// Copyright (c) 2026 Torviello.
// Visual QA driver — drives the locally installed Chrome through CDP against
// the dev server. Not part of the unit test suite; run manually per the
// evaluation report:
//   bun run qa:visual   (dev server must be running on :5173)
// Checks: menu button, overflow, every section, the drawn engine and its motion,
// at eight widths; captures full-page screenshots for review.

import { chromium } from "playwright-core";

/** Operator CLI output (OBS-01 scope: this is a CLI, not a runtime service):
 * explicit stream writes, the repository's CLI convention (torviello_roles
 * writes through sys.stdout). */
const out = (line: string): void => void process.stdout.write(`${line}\n`);

const chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const outDir = process.argv[2] ?? "./qa-out";
const widths = [1536, 1440, 1280, 1024, 768, 390, 375, 320];
const heights: Record<number, number> = {
  1536: 1012,
  1440: 900,
  1280: 800,
  1024: 768,
  768: 1024,
  390: 844,
  375: 812,
  320: 900,
};

const browser = await chromium.launch({
  executablePath: chrome,
  args: ["--disable-gpu"],
});

let failures = 0;

for (const width of widths) {
  const page = await browser.newPage({
    viewport: { width, height: heights[width] ?? 900 },
  });
  await page.goto(`http://localhost:${process.env.QA_PORT ?? 5173}/`, { waitUntil: "networkidle" });

  // LP-09 reveal: walk the page so IntersectionObserver reveals fire before
  // the full-page capture (the fallback timer is the safety net). The walk
  // forces instant jumps — the page's smooth scroll-behavior would otherwise
  // animate every step and never reach the lower sections.
  await page.evaluate(async () => {
    const step = window.innerHeight / 2;
    for (let y = 0; y <= document.body.scrollHeight; y += step) {
      window.scrollTo({ top: y, behavior: "instant" });
      await new Promise((resolve) => setTimeout(resolve, 120));
    }
    window.scrollTo({ top: 0, behavior: "instant" });
  });
  await page.waitForTimeout(900);

  // TD-02: the drawing is a lazy chunk; wait for it before reading pixels.
  await page.waitForSelector(".tv-engine__canvas");
  await page.waitForTimeout(400);
  const report = await page.evaluate(() => {
    const menu = document.querySelector(".tv-navbar__menu");
    const canvas = document.querySelector<HTMLCanvasElement>(".tv-engine__canvas");
    const data = canvas?.getContext("2d")?.getImageData(0, 0, canvas.width, canvas.height).data;
    let painted = 0;
    for (let i = 3; data && i < data.length; i += 4) if (data[i]! > 0) painted += 1;
    return {
      menuDisplay: menu ? getComputedStyle(menu).display : "missing",
      overflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
      h1Count: document.querySelectorAll("h1").length,
      sections: ["product", "performance", "install", "operations", "commercial", "community"].filter((id) => !document.getElementById(id)),
      tabs: document.querySelectorAll('[role="tab"]').length,
      painted,
    };
  });

  const menuVisible = width <= 980 ? report.menuDisplay !== "none" : report.menuDisplay === "none";
  const ok = menuVisible && report.overflow <= 0 && report.h1Count === 1 && report.sections.length === 0 && report.tabs === 8 && report.painted > 10_000;
  if (!ok) failures += 1;
  out(
    `${String(width).padStart(4)}px  menu:${report.menuDisplay}  overflow:${report.overflow}px  h1:${report.h1Count}  missing:${report.sections.join(",") || "none"}  tabs:${report.tabs}  engine-pixels:${report.painted}  ${ok ? "ok" : "FAIL"}`,
  );

  await page.screenshot({ path: `${outDir}/${width}.png`, fullPage: true });
  await page.close();
}

// TD-02: nothing animates at idle, with or without reduced motion, and under
// reduced motion a toggle lands on its end state at once.
for (const reduced of [false, true]) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, reducedMotion: reduced ? "reduce" : "no-preference" });
  await page.goto(`http://localhost:${process.env.QA_PORT ?? 5173}/`, { waitUntil: "networkidle" });
  await page.waitForSelector(".tv-engine__canvas");
  await page.waitForTimeout(400);
  const frame = (): Promise<string> =>
    page.evaluate(() => document.querySelector<HTMLCanvasElement>(".tv-engine__canvas")!.toDataURL());
  const first = await frame();
  await page.waitForTimeout(700);
  const idle = first === (await frame());
  await page.click(".tv-engine__toggle");
  await page.waitForTimeout(100);
  const early = await frame();
  await page.waitForTimeout(800);
  const late = await frame();
  const ok = idle && late !== first && (reduced ? early === late : early !== late);
  if (!ok) failures += 1;
  out(`motion:${reduced ? "reduce" : "no-preference"} idle:${idle ? "still" : "moving"} toggle:${early === late ? "immediate" : "animated"}(${ok ? "ok" : "FAIL"})`);
  await page.close();
}

await browser.close();
out(failures === 0 ? "VISUAL QA PASS" : `VISUAL QA: ${failures} width(s) failing`);
process.exit(failures === 0 ? 0 : 1);
