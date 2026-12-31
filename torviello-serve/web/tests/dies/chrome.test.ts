// Copyright (c) 2026 Torviello.
// A Chrome that dies under a test fails it within seconds and says how it died,
// also when no pending call is ever rejected. The test kills its own Chrome.
// These tests run in a process of their own: Chrome has at times failed to start
// under Bun ("connect ENOENT", thrown by spawn) in a suite that had killed one.
// The cause is not proven; a guess is that file descriptor numbers of a dead
// browser's pipes are used again.
import { afterAll, expect, test } from "bun:test";
import type { Browser } from "playwright-core";

import { alive, allow, CALL_LIMIT, chromePid, launch } from "../browser/built";

const SLOW = 60_000;
let browser: Browser | undefined;

afterAll(async () => {
  await browser?.close();
}, SLOW);

const PENDING: [string, (waiting: Promise<unknown>) => Promise<unknown>][] = [
  ["a pending call", (waiting) => waiting],
  // what a pipe that never closes looks like from a test
  ["a call that never settles", () => new Promise(() => {})],
];

for (const [what, call] of PENDING) {
  for (const signal of ["SIGKILL", "SIGTERM"] as const) {
    test(`${signal} to Chrome fails ${what} and says how it ended`, async () => {
      // the guard under test belongs to the browser launched last
      await browser?.close();
      browser = await launch();
      const page = await browser.newPage();
      let killed = 0;
      const failed = await alive(async () => {
        const waiting = page.locator("#never").waitFor({ timeout: 0 });
        waiting.catch(() => {});
        await page.waitForTimeout(200);
        killed = Date.now();
        process.kill(chromePid(), signal);
        await call(waiting);
      }).then(() => "passed", (error: Error) => error.message);
      expect(failed).toContain("Chrome exited during the test");
      // which of the two depends on the platform
      expect(failed).toMatch(/code \d+, signal null|code null, signal SIG[A-Z]+/);
      expect(Date.now() - killed).toBeLessThan(5_000);
    }, SLOW);
  }
}

test("a Chrome that hangs without exiting fails the call under a named limit", async () => {
  await browser?.close();
  browser = await launch();
  const page = await browser.newPage();
  const pid = chromePid();
  let started = 0;
  process.kill(pid, "SIGSTOP");
  // only the call to the stopped browser has the short limit
  allow(2_000);
  try {
    started = Date.now();
    const failed = await alive(() => page.evaluate(() => 1)).then(() => "passed", (error: Error) => error.message);
    expect(failed).toContain("Chrome did not answer evaluate within 2 s (CALL_LIMIT)");
    expect(Date.now() - started).toBeLessThan(10_000);
  } finally {
    allow(CALL_LIMIT);
    process.kill(pid, "SIGKILL");
  }
}, SLOW);
