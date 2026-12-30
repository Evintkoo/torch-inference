// Copyright (c) 2026 Torviello.
// The built app in a real browser, served by the test server under the strict
// Content-Security-Policy.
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

export const launch = (): Promise<Browser> => chromium.launch({ channel: "chrome" });

/** A page that records what it must never do: errors, policy breaks, other hosts. */
export async function watched(browser: Browser, url: string, width = 1440) {
  const page: Page = await browser.newPage({ viewport: { width, height: 900 } });
  // a shared machine can be very busy
  page.setDefaultTimeout(90_000);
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
