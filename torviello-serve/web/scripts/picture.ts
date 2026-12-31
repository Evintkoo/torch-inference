// Copyright (c) 2026 Torviello.
// Takes the pictures of Torviello Serve that the site shows: a real Serve with a
// real engine and a real model, started for this on a data folder of its own.
//
// Usage (from web/):
//   bun run scripts/picture.ts --serve <program> --engine <program> \
//     --model <asset.onnx> --photo <photo.jpg> --out <folder>
// The model is the file of `--id` (default dfine-small) as downloaded. Writes
// serve-playground.jpg (wide window) and serve-playground-phone.jpg.
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";

const { values } = parseArgs({
  options: {
    serve: { type: "string" },
    engine: { type: "string" },
    model: { type: "string" },
    id: { type: "string", default: "dfine-small" },
    photo: { type: "string" },
    out: { type: "string" },
  },
});
const { serve, engine, model, photo, out, id } = values;
if (!serve || !engine || !model || !photo || !out || !id) throw new Error("name --serve, --engine, --model, --photo and --out");

// The two sizes the site shows the page at. The phone one is taken at twice its
// size, so that its text stays sharp there.
const SHOTS = [
  { file: "serve-playground.jpg", width: 1280, height: 760, scale: 1 },
  { file: "serve-playground-phone.jpg", width: 390, height: 760, scale: 2 },
] as const;

const data = mkdtempSync(join(tmpdir(), "serve-picture-"));
const folder = join(data, "models", id);
mkdirSync(folder, { recursive: true });
copyFileSync(model, join(folder, "asset.bin"));
const digest = `sha256:${createHash("sha256").update(readFileSync(model)).digest("hex")}`;
writeFileSync(join(folder, "manifest.json"), JSON.stringify({ model_id: id, digest, size_bytes: statSync(model).size, activated_at: 0 }));

// Serve takes the first free port from 8421, as it does for a person, and says it.
const child = spawn(resolve(serve), ["--no-open", "--data-dir", data, "--engine", resolve(engine)], {
  stdio: ["ignore", "pipe", "inherit"],
});
const address = await new Promise<string>((done, failed) => {
  let said = "";
  child.stdout!.on("data", (part) => {
    said += part;
    const found = /http:\/\/127\.0\.0\.1:\d+\//.exec(said);
    if (found) done(found[0]);
  });
  child.once("exit", (code) => failed(new Error(`torviello-serve ended with ${code}`)));
});

async function until(what: string, holds: () => Promise<boolean>): Promise<void> {
  const end = Date.now() + 120_000;
  while (!(await holds().catch(() => false))) {
    if (Date.now() > end || child.exitCode !== null) throw new Error(`gave up waiting until ${what}`);
    await Bun.sleep(200);
  }
}
const ask = async (path: string): Promise<any> => (await fetch(address + path)).json();
const stateOf = async (): Promise<string> => (await ask("api/models")).models.find((m: { id: string }) => m.id === id)?.state;

try {
  await until("the engine runs", async () => (await ask("api/status")).engine.state === "running");
  const browser = await chromium.launch({ channel: "chrome" });
  try {
    mkdirSync(out, { recursive: true });
    for (const shot of SHOTS) {
      const page = await browser.newPage({
        viewport: { width: shot.width, height: shot.height },
        deviceScaleFactor: shot.scale,
        reducedMotion: "reduce",
      });
      await page.goto(`${address}#/models/${id}`);
      await until("the model is listed", async () => ["ready", "loaded"].includes(await stateOf()));
      if ((await stateOf()) !== "loaded") {
        await page.getByRole("button", { name: "Load", exact: true }).first().click();
        await until("the model is loaded", async () => (await stateOf()) === "loaded");
      }
      await page.goto(`${address}#/playground`);
      await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
      await page.setInputFiles("input[data-add]", { name: "photo.jpg", mimeType: "image/jpeg", buffer: readFileSync(photo) });
      await page.locator(".tv-share__row").first().waitFor();
      // the loaded-model message and the focus ring are not part of the picture
      await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
      await page.mouse.move(0, 0);
      await page.waitForTimeout(1000);
      await page.screenshot({ path: join(out, shot.file), type: "jpeg", quality: 82 });
      await page.close();
    }
  } finally {
    await browser.close();
  }
} finally {
  const gone = new Promise((done) => child.once("exit", done));
  if (child.exitCode === null && child.kill()) await gone;
  // the engine ends a moment after Serve
  rmSync(data, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
}
