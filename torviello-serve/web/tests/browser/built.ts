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
