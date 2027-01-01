// Copyright (c) 2026 Torviello.
// T-WEB-7 and the API screen: the calls as the screen shows them, run as shown.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { detector, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}, sample = "") => {
  server = serve(state);
  page = open(server.url, "#/api", sample);
};
afterEach(() => {
  page.close();
  server.stop();
});

const screen = () => page.target.querySelector<HTMLElement>('section[aria-label="API"]')!;
const blocks = () => [...screen().querySelectorAll("pre")];

const python = Bun.which("python3");
const requests = !!python && Bun.spawnSync([python, "-c", "import requests"]).exitCode === 0;

async function runsAsShown(languages: string[]) {
  start({ models: [model({ state: "loaded" }), detector({ state: "loaded" })] });
  await until(() => screen() && blocks().length === 2, "a call for each task");
  expect(screen().textContent).toContain(`http://127.0.0.1:${new URL(server.url).port}`);
  const folder = mkdtempSync(join(tmpdir(), "api-screen-"));
  await Bun.write(join(folder, "photo.jpg"), "pixels");
  try {
    for (const language of languages) {
      for (const [i, [route, id]] of ([["classify", "mobilenet"], ["detect", "dfine"]] as const).entries()) {
        const tabs = [...screen().querySelectorAll('[role="tablist"]')][i]!;
        [...tabs.querySelectorAll("button")].find((b) => b.textContent!.trim() === language)!.click();
        const code = await until(() => (blocks()[i]!.getAttribute("aria-labelledby")!.endsWith(language.toLowerCase()) ? blocks()[i]!.textContent : ""), language);
        let command = ["sh", "-c", code];
        if (language === "JavaScript") {
          await Bun.write(join(folder, "call.mjs"), code);
          command = [process.execPath, "call.mjs"];
        }
        if (language === "Python") {
          await Bun.write(join(folder, "call.py"), code);
          command = [python!, "call.py"];
        }
        const before = server.sent(`POST /engine/${route}`).length;
        const run = Bun.spawn(command, { cwd: folder, stdout: "pipe", stderr: "pipe" });
        expect([await run.exited, run.exitCode ? await new Response(run.stderr).text() : ""]).toEqual([0, ""]);
        expect(server.sent(`POST /engine/${route}`)).toHaveLength(before + 1);
        expect(server.sent(`POST /engine/${route}`).at(-1)!.form.model_id).toBe(id);
      }
    }
    // no key is asked of the caller
    expect(screen().textContent).not.toMatch(/api.?key|authorization|bearer/i);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

test("T-WEB-7: the curl and JavaScript calls run as shown against the server", () => runsAsShown(["curl", "JavaScript"]), 30_000);

// skipped, and said to be, where requests is missing; in CI that is a failure
test.skipIf(!requests && !process.env.CI)("T-WEB-7: the Python calls run as shown (needs requests)", () => runsAsShown(["Python"]), 30_000);

test("the fields, the refusals and who can call are said in words", async () => {
  start({ models: [model({ state: "ready" })] });
  await until(() => screen() && blocks().length === 1, "one call");
  const words = screen().textContent!.replace(/\s+/g, " ");
  for (const part of ["model_id", "top_k", "429 Too many requests", "409 Model not ready", "503 Unavailable", "Only programs on this computer can use it",
    "MobileNetV4 small is not loaded", "No model for this is on this computer."]) {
    expect(words).toContain(part);
  }
  const ids = [...page.target.querySelectorAll("[id]")].map((e) => e.id);
  expect(new Set(ids).size).toBe(ids.length);
});

test("the curl call runs in an empty folder: it fetches the sample photo it sends", async () => {
  const photos = Bun.serve({ port: 0, hostname: "127.0.0.1", fetch: () => new Response("sample pixels") });
  const folder = mkdtempSync(join(tmpdir(), "api-empty-"));
  try {
    start({ models: [model({ state: "loaded" })] }, `http://127.0.0.1:${photos.port}/assets/team.jpg`);
    await until(() => screen() && blocks().length === 1, "one call");
    const run = Bun.spawn(["sh", "-c", blocks()[0]!.textContent!], { cwd: folder, stdout: "pipe", stderr: "pipe" });
    expect([await run.exited, run.exitCode ? await new Response(run.stderr).text() : ""]).toEqual([0, ""]);
    const sent = server.sent("POST /engine/classify").at(-1)!.form.images as { name: string; bytes: Uint8Array };
    expect([sent.name, new TextDecoder().decode(sent.bytes)]).toEqual(["sample-team.jpg", "sample pixels"]);
    await page.press("Python", screen());
    await until(() => screen().textContent!.includes("Run it in the folder that holds sample-team.jpg."), "where to run it");
    expect(screen().querySelector(`a[href="http://127.0.0.1:${photos.port}/assets/team.jpg"]`)!.textContent).toBe("Save the sample photo");
  } finally {
    void photos.stop(true);
    rmSync(folder, { recursive: true, force: true });
  }
});

test("a model that is not loaded is loaded from the API screen", async () => {
  start({ models: [model({ state: "ready" })] });
  await until(() => screen()?.textContent!.includes("MobileNetV4 small is not loaded"), "what is not loaded");
  await page.press("Load", screen());
  await until(() => server.sent("POST /engine/models/mobilenet/load").length === 1, "a load");
});
