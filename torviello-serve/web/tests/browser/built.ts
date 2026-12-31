// Copyright (c) 2026 Torviello.
// The built app in a real browser, served by the test server under the strict
// Content-Security-Policy.
import { test as bunTest } from "bun:test";
import childProcess, { type ChildProcess } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, type Browser, type Page } from "playwright-core";

export async function build(): Promise<{ folder: string; remove: () => void }> {
  const folder = mkdtempSync(join(tmpdir(), "serve-web-"));
  const vite = Bun.spawn(["bunx", "--bun", "vite", "build", "--outDir", folder, "--emptyOutDir"], {
    cwd: join(import.meta.dir, "..", ".."), stdout: "ignore", stderr: "pipe",
  });
  if ((await vite.exited) !== 0) throw new Error(await new Response(vite.stderr).text());
  return { folder, remove: () => rmSync(folder, { recursive: true, force: true }) };
}

// A Chrome that dies under a test does not always close its pipe under Bun, and
// Playwright rejects a pending call only when the pipe closes: the call would
// wait out the test's whole time limit. So the process itself is watched.
interface Watched {
  process: ChildProcess;
  /** Rejects when Chrome exits without being asked to. */
  died: Promise<never>;
  /** Why it exited, once it has. */
  why: Error | null;
}
let chrome: Watched | null = null;

export async function launch(): Promise<Browser> {
  // Playwright keeps the process it starts to itself, so it is taken as it starts
  const spawn = childProcess.spawn;
  let started: ChildProcess | undefined;
  let said = "";
  childProcess.spawn = ((...args: Parameters<typeof spawn>) => {
    const child = spawn(...args);
    if (/chrome/i.test(String(args[0]))) {
      started = child;
      child.stderr?.on("data", (data) => (said = (said + data).slice(-1500)));
    }
    return child;
  }) as typeof spawn;
  let browser: Browser;
  try {
    browser = await chromium.launch({ channel: "chrome" });
  } finally {
    childProcess.spawn = spawn;
  }
  const ran = started as ChildProcess | undefined;
  if (!ran) throw new Error("the Chrome process could not be watched");

  let asked = false;
  const watched = { process: ran, why: null } as Watched;
  watched.died = new Promise<never>((_, reject) =>
    ran.once("exit", (code, signal) => {
      if (asked) return;
      watched.why = new Error(`Chrome exited during the test: code ${code}, signal ${signal}.\nIts last words:\n${said.trim() || "(none)"}`);
      reject(watched.why);
    }));
  watched.died.catch(() => {});
  chrome = watched;

  const close = browser.close.bind(browser);
  browser.close = async (options) => {
    asked = true;
    // closing a browser that is gone can wait for ever
    if (!watched.why) await close(options);
  };
  return limited(browser);
}

/** How long one call to the browser may take: well under any test's limit. */
export const CALL_LIMIT = 45_000;
let limit = CALL_LIMIT;
/** Gives the calls that follow a shorter limit; for the test of the limit. */
export const allow = (ms: number): void => void (limit = ms);

// A Chrome that hangs without exiting answers nothing, and many calls have no
// time limit of their own. So every call to the browser and its pages has one.
function limited<T extends object>(thing: T): T {
  return new Proxy(thing, {
    get(target, key) {
      const value = Reflect.get(target, key, target);
      if (typeof value !== "function") return key === "keyboard" || key === "mouse" ? limited(value as object) : value;
      return (...args: unknown[]) => {
        const got = value.apply(target, args) as unknown;
        if (got instanceof Promise) return within(got, String(key));
        return got && typeof got === "object" ? limited(got) : got;
      };
    },
  });
}

function within(call: Promise<unknown>, name: string): Promise<unknown> {
  const ms = limit;
  let timer: ReturnType<typeof setTimeout>;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error(`Chrome did not answer ${name} within ${ms / 1000} s (CALL_LIMIT).`)), ms);
  });
  // what a call hands back may be called in turn, such as a new page
  const answered = call.then((value) => (value && typeof value === "object" && "close" in value ? limited(value) : value));
  return Promise.race([answered, late]).finally(() => clearTimeout(timer));
}

/** The process id of the Chrome under test. */
export const chromePid = (): number => chrome!.process.pid!;

/** Runs `body`, and fails at once, saying why, if Chrome exits under it. */
export async function alive(body: () => unknown): Promise<void> {
  const watched = chrome;
  if (watched?.why) throw watched.why;
  const run = Promise.resolve(body());
  run.catch(() => {});
  try {
    await (watched ? Promise.race([run, watched.died]) : run);
  } catch (error) {
    // the pipe may report the loss first, in words that leave out why
    if (watched && !watched.why) await Promise.race([watched.died, Bun.sleep(500)]).catch(() => {});
    throw watched?.why ?? error;
  }
}

/** bun's `test`, for a test that drives the browser. */
export const test = (name: string, body: () => unknown, timeout?: number): void => bunTest(name, () => alive(body), timeout);

/** A page that records what it must never do: errors, policy breaks, other hosts. */
export async function watched(browser: Browser, url: string, width = 1440) {
  const page: Page = await browser.newPage({ viewport: { width, height: 900 } });
  // a shared machine can be very busy; still under CALL_LIMIT, so that
  // Playwright's own words come first
  page.setDefaultTimeout(40_000);
  const wrong: string[] = [];
  page.on("pageerror", (error) => wrong.push(String(error)));
  page.on("console", (line) => line.type() === "error" && wrong.push(line.text()));
  page.on("request", (request) => {
    const to = request.url();
    if (!to.startsWith(url) && !to.startsWith("blob:")) wrong.push(`request to ${to}`);
  });
  await page.exposeFunction("brokePolicy", (what: string) => void wrong.push(`policy: ${what}`));
  await page.addInitScript(() => {
    const report = window as unknown as { brokePolicy: (what: string) => void };
    document.addEventListener("securitypolicyviolation", (e) => report.brokePolicy(`${e.violatedDirective} ${e.blockedURI}`));
  });
  return { page, wrong };
}

/** A 64x32 picture, red on the left and blue on the right, encoded by the browser. */
export async function picture(page: Page, type: string, width = 64, height = 32): Promise<Uint8Array<ArrayBuffer>> {
  const encoded = await page.evaluate(async ([type, width, height]) => {
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [width as number, height as number];
    const draw = canvas.getContext("2d")!;
    draw.fillStyle = "#ff0000";
    draw.fillRect(0, 0, canvas.width / 2, canvas.height);
    draw.fillStyle = "#0000ff";
    draw.fillRect(canvas.width / 2, 0, canvas.width / 2, canvas.height);
    const blob = await new Promise<Blob>((done) => canvas.toBlob((b) => done(b!), type as string, 1));
    return [...new Uint8Array(await blob.arrayBuffer())];
  }, [type, width, height] as const);
  return new Uint8Array(encoded);
}

/** Adds a photo through the bar's file input, once it can be used. */
export async function addPhoto(page: Page, name: string, bytes: Uint8Array, mimeType = "image/jpeg"): Promise<void> {
  await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
  await page.setInputFiles("input[data-add]", { name, mimeType, buffer: Buffer.from(bytes) });
}

/** How far the frame or a part of a screen holds more than it shows sideways. */
export const sideways = (page: Page): Promise<number> =>
  page.evaluate(() =>
    Math.max(
      document.documentElement.scrollWidth - innerWidth,
      ...[...document.querySelectorAll<HTMLElement>(".tv-app, .tv-screen, .tv-screen__bar, .tv-screen__work, .tv-screen__details")]
        .filter((e) => e.offsetParent || e.classList.contains("tv-app"))
        .map((e) => e.scrollWidth - e.clientWidth),
    ),
  );
