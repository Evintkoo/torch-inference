// Copyright (c) 2026 Torviello.
// Visual QA driver — drives the locally installed Chrome through CDP against
// the dev server. Not part of the unit test suite; run manually per the
// evaluation report:
//   bun run qa:visual   (dev server must be running on :5173)
// Checks: menu-button visibility across breakpoints, horizontal overflow
// (F-08), board-composition geometry at the 1536px reference (BC-01), and
// captures full-page screenshots for review.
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

  const report = await page.evaluate(() => {
    const menu = document.querySelector(".tv-navbar__menu");
    const menuDisplay = menu ? getComputedStyle(menu).display : "missing";
    const overflow = document.documentElement.scrollWidth - document.documentElement.clientWidth;
    const h1Count = document.querySelectorAll("h1").length;
    const menuBox = menu ? JSON.parse(JSON.stringify(menu.getBoundingClientRect())) : null;
    const canvas = document.querySelector(".tv-canvas");
    const hero = document.querySelector(".tv-hero");
    const topnav = document.querySelector(".tv-topnav");
    const tabs = document.querySelectorAll('.tv-terminal-band [role="tab"]').length;
    const terminalBand = document.querySelector(".tv-terminal-band");
    const proof = document.querySelector(".tv-proof");
    const proofSlots = document.querySelectorAll(".tv-proof__value[data-pending]").length;
    // LP-17/LP-18: with benchmark data built in the band has no pending slot;
    // it shows three keyed counts and one tally cell per test.
    const proofKeys = document.querySelectorAll(".tv-proof__slot[data-outcome]").length;
    const proofCells = document.querySelectorAll(".tv-proof__cell").length;
    const proofCounted = [...document.querySelectorAll(".tv-proof__value--live")]
      .map((value) => Number(value.textContent))
      .reduce((sum, value) => sum + value, 0);
    // LP-18(a): the path line sits on the hero photograph's lower edge and the
    // stage names are inside the first viewport.
    const visualBox = document.querySelector(".tv-hero__visual")?.getBoundingClientRect();
    const nodeBox = document.querySelector(".tv-path__node")?.getBoundingClientRect();
    const nameBottoms = [...document.querySelectorAll(".tv-path__name")].map((name) => name.getBoundingClientRect().bottom);
    const nodeOnEdge = visualBox && nodeBox ? Math.round(nodeBox.top + nodeBox.height / 2 - visualBox.bottom) : 999;
    const namesInView = nameBottoms.length === 4 && nameBottoms.every((bottom) => bottom <= window.innerHeight);
    const license = document.querySelector(".tv-license");
    const canvasWidth = canvas ? canvas.getBoundingClientRect().width : 0;
    const heroWidth = hero ? hero.getBoundingClientRect().width : 0;
    // LP-12 (ticket 0049): every canvas section except the full-bleed hero
    // shares the nav's content rail, and a section title followed directly by
    // content (not its subline) keeps at least a 24px gap.
    const navInner = document.querySelector(".tv-topnav .tv-navbar__inner");
    const navLeft = navInner ? navInner.getBoundingClientRect().left : 0;
    const railSections = canvas ? [...canvas.children] : [];
    const railOffsets = railSections.map((section) => {
      const box = section.getBoundingClientRect();
      return { left: Math.round(box.left - navLeft), width: Math.round(box.width) };
    });
    const titleGaps = [...document.querySelectorAll(".tv-section__title")]
      .filter((title) => title.nextElementSibling && !title.nextElementSibling.classList.contains("tv-section__sub"))
      // LP-18: content set beside its title (the guarantees photograph from
      // 1024px) does not follow it, so it has no vertical gap to hold.
      .filter(
        (title) =>
          (title.nextElementSibling as Element).getBoundingClientRect().left < title.getBoundingClientRect().right,
      )
      .map((title) =>
        Math.round(
          (title.nextElementSibling as Element).getBoundingClientRect().top - title.getBoundingClientRect().bottom,
        ),
      );
    return {
      railOffsets,
      titleGaps,
      menuDisplay,
      overflow,
      h1Count,
      menuBox,
      tabs,
      terminalBand: Boolean(terminalBand),
      proof: Boolean(proof),
      proofSlots,
      proofKeys,
      proofCells,
      proofCounted,
      nodeOnEdge,
      namesInView,
      license: Boolean(license),
      // LP3-04: the 2D drawing has painted something in each quarter of the box
      // (left to right when wide, top to bottom when tall).
      painted: (() => {
        const canvas = document.querySelector<HTMLCanvasElement>(".tv-engine__canvas");
        const context = canvas?.getContext("2d");
        if (!canvas || !context || canvas.width === 0) return [0, 0, 0, 0];
        const tall = canvas.clientHeight > canvas.clientWidth;
        return [0, 1, 2, 3].map((quarter) => {
          const w = tall ? canvas.width : Math.floor(canvas.width / 4);
          const h = tall ? Math.floor(canvas.height / 4) : canvas.height;
          const data = context.getImageData(tall ? 0 : quarter * w, tall ? quarter * h : 0, w, h).data;
          let count = 0;
          for (let i = 3; i < data.length; i += 4) if (data[i]! > 0) count += 1;
          return count;
        });
      })(),
      // LP-01: the nav wrapper must be position sticky at desktop widths.
      navSticky: topnav ? getComputedStyle(topnav).position === "sticky" : false,
      canvasWidth,
      heroWidth,
    };
  });

  const menuVisible = width < 768 ? report.menuDisplay !== "none" : report.menuDisplay === "none";
  const overflowOk = report.overflow <= 0;
  if (!menuVisible || !overflowOk || report.h1Count !== 1) failures += 1;

  // LP-12: the rail holds at the desktop steps; the title gap holds everywhere.
  const railOk =
    width < 1280 ||
    report.railOffsets.every((offset) => Math.abs(offset.left) <= 2 && offset.width <= 1200);
  const gapOk = report.titleGaps.every((gap) => gap >= 24);
  if (!railOk || !gapOk) failures += 1;
  out(
    `      rail:${railOk ? "ok" : "FAIL " + JSON.stringify(report.railOffsets)}  title-gaps:${report.titleGaps.join("/")}(${gapOk ? "ok" : "FAIL"})`,
  );

  // LP3-04: the engine is drawn at every width.
  const paintedOk = report.painted.every((count) => count > 500);
  if (!paintedOk) failures += 1;
  out(`      engine: painted pixels per quarter ${report.painted.join("/")}(${paintedOk ? "ok" : "FAIL"})`);

  // The sticky nav, the hero on the rail, and every story section present.
  if (width === 1536) {
    const heroFullWidth = report.heroWidth > 0 && report.heroWidth <= 1200;
    const bandsOk = report.terminalBand && report.tabs === 3 && report.proof && report.license && report.navSticky;
    // Pending band: three pending slots. Band with data: three keyed counts
    // whose sum is the number of tally cells.
    const proofOk =
      report.proofSlots === 3 ||
      (report.proofSlots === 0 && report.proofKeys === 3 && report.proofCells > 0 && report.proofCells === report.proofCounted);
    if (!heroFullWidth || !bandsOk || !proofOk) failures += 1;
    out(
      `      nav:sticky(${report.navSticky ? "ok" : "FAIL"})  hero:on-rail ${Math.round(report.heroWidth)}/${Math.round(report.canvasWidth)}(${heroFullWidth ? "ok" : "FAIL"})  sections:${bandsOk ? "ok" : "FAIL"}  proof:${proofOk ? "ok" : "FAIL"}(${report.proofSlots} pending, ${report.proofKeys} keys, ${report.proofCells} cells)  terminal-band:${report.terminalBand ? "ok" : "FAIL"}  license:${report.license ? "ok" : "FAIL"}`,
    );
  }

  // LP-18(a), LP3-08: at the 1440x900 reference the path is attached and
  // its four stage names are in the first viewport.
  if (width === 1440) {
    const attachedOk = Math.abs(report.nodeOnEdge) <= 2 && report.namesInView;
    if (!attachedOk) failures += 1;
    out(`      hero-path: node ${report.nodeOnEdge}px from the photo edge, names in first viewport ${report.namesInView}(${attachedOk ? "ok" : "FAIL"})`);
  }

  out(
    `${String(width).padStart(4)}px  menu:${report.menuDisplay}(${
      menuVisible ? "ok" : "FAIL"
    })  overflow:${report.overflow}px(${overflowOk ? "ok" : "FAIL"})  h1:${report.h1Count}` +
      (report.menuBox ? `  menu-box:${Math.round(report.menuBox.x)},${Math.round(report.menuBox.y)} ${Math.round(report.menuBox.width)}x${Math.round(report.menuBox.height)}` : "")
  );

  await page.screenshot({ path: `${outDir}/${width}.png`, fullPage: true });
  await page.close();
}

// Ticket 0052 (AC-LP-15): the signal animates by default and is gone under
// reduced motion, where the path is static and complete.
for (const reduced of [false, true]) {
  const page = await browser.newPage({
    viewport: { width: 1280, height: 800 },
    reducedMotion: reduced ? "reduce" : "no-preference",
  });
  await page.goto(`http://localhost:${process.env.QA_PORT ?? 5173}/`, { waitUntil: "networkidle" });
  const signal = await page.evaluate(() => {
    const el = document.querySelector(".tv-path__signal");
    if (!el) return { display: "missing", animation: "none" };
    const style = getComputedStyle(el);
    return { display: style.display, animation: style.animationName };
  });
  const ok = reduced
    ? signal.display === "none" && signal.animation === "none"
    : signal.display !== "none" && signal.animation !== "none";
  if (!ok) failures += 1;
  // LP3-06: under reduced motion the engine is already separated and still;
  // otherwise it is seen separating.
  const frame = (): Promise<string> =>
    page.evaluate(() => document.querySelector<HTMLCanvasElement>(".tv-engine__canvas")?.toDataURL() ?? "");
  await page.waitForSelector(".tv-engine__canvas");
  await page.waitForTimeout(150);
  const early = await frame();
  await page.waitForTimeout(1600);
  const still = early === (await frame());
  if (still !== reduced) failures += 1;
  out(`motion:${reduced ? "reduce" : "no-preference"} engine:${still ? "still" : "separating"}(${still === reduced ? "ok" : "FAIL"})`);
  out(`motion:${reduced ? "reduce" : "no-preference"} signal:${signal.display}/${signal.animation}(${ok ? "ok" : "FAIL"})`);
  await page.close();
}

await browser.close();
out(failures === 0 ? "VISUAL QA PASS" : `VISUAL QA: ${failures} width(s) failing`);
process.exit(failures === 0 ? 0 : 1);
