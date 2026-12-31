// Copyright (c) 2026 Torviello.
// T-E2E-1 and T-E2E-2: a built download, unpacked and started as a person
// starts it, in a real browser. `TORVIELLO_SERVE_PACKAGE` names the archive.
// `TORVIELLO_E2E_MODELS` names a folder with `<id>/model.onnx`, which then
// stands in for the download of the first test; without it the model is fetched
// from Hugging Face, where it is a converted copy.
import { afterAll, beforeAll, expect } from "bun:test";
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createServer, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import type { Browser, Page } from "playwright-core";

import { addPhoto, launch, test, watched } from "../browser/built";

const SLOW = 600_000;
const MODEL = "mobilenetv4-small";
// A photo of the repository, and what the model names first for it (0.52; the
// next answer has 0.23).
const PHOTO = join(import.meta.dir, "../../../../torviello-media/assets/landing/teams.jpg");
const TOP = "notebook";
const LAUNCH_LIMIT = 60_000;
const archive = process.env.TORVIELLO_SERVE_PACKAGE;
const models = process.env.TORVIELLO_E2E_MODELS;
const windows = process.platform === "win32";

let folder: string;
let program: string;
let browser: Browser;
const running: ChildProcess[] = [];

beforeAll(async () => {
  if (!archive) throw new Error("name the archive to test in TORVIELLO_SERVE_PACKAGE");
  folder = mkdtempSync(join(tmpdir(), "serve download é-"));
  // Windows's own tar reads a zip; the one that comes with Git does not.
  const tar = windows ? join(process.env.SystemRoot!, "System32", "tar.exe") : "tar";
  const unpacked = spawnSync(tar, ["-xf", resolve(archive), "-C", folder]);
  if (unpacked.status !== 0) throw new Error(`cannot unpack: ${unpacked.stderr}`);
  program = join(folder, "torviello-serve", windows ? "torviello-serve.exe" : "torviello-serve");
  const late = Bun.sleep(LAUNCH_LIMIT).then(() => {
    throw new Error(`Chrome did not start within ${LAUNCH_LIMIT / 1000} s: Playwright's launch from Bun may hang here`);
  });
  browser = await Promise.race([launch(), late]);
}, SLOW);

afterAll(async () => {
  await browser?.close();
  for (const child of running) {
    const gone = new Promise((done) => child.once("exit", done));
    if (child.exitCode === null && child.kill()) await gone;
  }
  // the engine ends a moment after Serve, and Windows holds its files till then
  rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
}, SLOW);

/** Starts the unpacked program on a data folder of its own; gives its address. */
async function start(data: string, env: Record<string, string> = {}): Promise<string> {
  const port = await new Promise<number>((done) => {
    const probe = createServer().listen(0, "127.0.0.1", () => {
      const { port } = probe.address() as { port: number };
      probe.close(() => done(port));
    });
  });
  const inherited = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/_proxy$/i.test(name)));
  const child = spawn(program, ["--no-open", "--data-dir", data, "--port", String(port)], {
    stdio: ["ignore", "pipe", "inherit"],
    env: { ...inherited, ...env },
  });
  running.push(child);
  const address = await new Promise<string>((done, failed) => {
    let said = "";
    child.stdout!.on("data", (part) => {
      said += part;
      const found = /http:\/\/127\.0\.0\.1:\d+\//.exec(said);
      if (found) done(found[0]);
    });
    child.once("exit", (code) => failed(new Error(`torviello-serve ended with ${code}`)));
    child.once("error", failed);
  });
  await until("the engine runs", async () => (await ask(address, "api/status")).engine.state === "running");
  return address;
}

const ask = async (address: string, path: string): Promise<any> => (await fetch(address + path)).json();

const stateOf = async (address: string): Promise<string> =>
  (await ask(address, "api/models")).models.find((m: { id: string }) => m.id === MODEL).state;

async function until(what: string, holds: () => Promise<boolean> | boolean, ms = 60_000): Promise<void> {
  const end = Date.now() + ms;
  while (!(await holds())) {
    if (Date.now() > end) throw new Error(`waited ${ms / 1000} s until ${what}`);
    await Bun.sleep(100);
  }
}

/** A model file as if it had been downloaded. */
function seed(data: string, file: string): void {
  const to = join(data, "models", MODEL);
  mkdirSync(to, { recursive: true });
  copyFileSync(file, join(to, "asset.bin"));
  const digest = `sha256:${createHash("sha256").update(readFileSync(file)).digest("hex")}`;
  const manifest = { model_id: MODEL, digest, size_bytes: statSync(file).size, activated_at: 0 };
  writeFileSync(join(to, "manifest.json"), JSON.stringify(manifest));
}

const offer = (page: Page) => page.getByRole("region", { name: "Name what is in a photo" });

test("T-E2E-1: the first start of the download leads to a first answer", async () => {
  const data = join(folder, "my data é", "first");
  if (models) seed(data, join(models, MODEL, "model.onnx"));
  const address = await start(data);
  const { page, wrong } = await watched(browser, address);
  await page.goto(address);
  if (!models) {
    await page.getByRole("heading", { name: "Try your first model" }).waitFor();
    await offer(page).getByRole("button", { name: "Download", exact: true }).click();
    await until("the model is downloaded", async () => ["ready", "loading", "loaded"].includes(await stateOf(address)), SLOW);
  }
  const load = page.getByRole("button", { name: "Load", exact: true });
  await until("the model can be loaded", async () => (await stateOf(address)) === "loaded" || (await load.isEnabled().catch(() => false)));
  if ((await stateOf(address)) !== "loaded") await load.click();
  await until("the model is loaded", async () => (await stateOf(address)) === "loaded");
  await addPhoto(page, "photo.jpg", new Uint8Array(readFileSync(PHOTO)));
  const first = page.locator(".tv-share__row").first();
  await first.waitFor();
  expect(await first.innerText()).toStartWith(`${TOP}\n`);
  expect(wrong).toEqual([]);
  await page.close();
}, SLOW);

test("T-E2E-2: closing the tab does not stop a download", async () => {
  // A proxy that takes the engine's connection to Hugging Face, where the converted copy is, and says
  // nothing: the download stays under way for as long as the test needs.
  const held: Socket[] = [];
  let asked = "";
  let ended = 0;
  const proxy = createServer((socket) => {
    held.push(socket);
    socket.on("data", (part) => (asked += part));
    socket.on("close", () => ended++);
    socket.on("error", () => {});
  });
  await new Promise<void>((done) => proxy.listen(0, "127.0.0.1", done));
  const to = `http://127.0.0.1:${(proxy.address() as { port: number }).port}`;
  try {
    const address = await start(join(folder, "my data é", "second"), { HTTPS_PROXY: to });
    const first = await watched(browser, address);
    await first.page.goto(address);
    await offer(first.page).getByRole("button", { name: "Download", exact: true }).click();
    await until("the engine asks for the model", () => asked.startsWith("CONNECT huggingface.co:443"));
    await first.page.close();
    await Bun.sleep(2000);
    expect(ended).toBe(0);
    expect(await stateOf(address)).toBe("downloading");

    const again = await watched(browser, address);
    await again.page.goto(address);
    await offer(again.page).getByRole("progressbar", { name: /Downloading/ }).waitFor();
    // the connection that was held all along ends, and the page says so
    held.forEach((socket) => socket.destroy());
    await offer(again.page).getByRole("button", { name: "Download again" }).waitFor();
    await again.page.close();
  } finally {
    held.forEach((socket) => socket.destroy());
    proxy.close();
  }
}, SLOW);
