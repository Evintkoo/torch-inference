// Copyright (c) 2026 Torviello.
// Pressed by keyboard, a control that goes away hands the focus to what took
// its place. It never falls to the body.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { engine, model, serve, type State, type TestServer } from "../server";
import { build, launch, watched, test } from "./built";

const SLOW = 180_000;
let built: Awaited<ReturnType<typeof build>>;
let browser: Browser;

beforeAll(async () => {
  built = await build();
  browser = await launch();
}, SLOW);

afterAll(async () => {
  await browser.close();
  built.remove();
}, SLOW);

async function walk(state: Partial<State>, width: number, hash: string, body: (page: Page, server: TestServer) => Promise<void>,
  /** The refusals a test asks for, which the browser logs. */
  refused: number[] = []): Promise<void> {
  const server = serve(state, built.folder);
  const { page, wrong } = await watched(browser, server.url, width);
  try {
    page.setDefaultTimeout(30_000);
    // listening from the start: switched on at the first wait, a fast Enter beats it
    page.on("filechooser", () => {});
    await page.goto(server.url + hash);
    await body(page, server);
    expect(wrong.filter((w) => !refused.some((status) => w.includes(`status of ${status} `)))).toEqual([]);
  } finally {
    await page.close();
    server.stop();
  }
}

/** What has the focus, once the page has settled. */
const focused = async (page: Page, step: string): Promise<string> => {
  await page.waitForTimeout(150);
  const got = await page.evaluate(() => {
    const e = document.activeElement as HTMLElement | null;
    return !e || e === document.body ? "body" : (e.getAttribute("aria-label") ?? e.textContent ?? "").replace(/\s+/g, " ").trim();
  });
  expect({ step, lost: got === "body" }).toEqual({ step, lost: false });
  return got;
};

const press = async (page: Page, name: string | RegExp) => {
  const button = page.getByRole("button", { name, exact: typeof name === "string" }).filter({ visible: true });
  await button.focus();
  await page.keyboard.press("Enter");
};

test("first start: Download, Cancel, and on to the Playground", async () => {
  await walk({ slow: {} }, 1440, "", async (page, server) => {
    await press(page, "Download");
    await page.locator("progress").first().waitFor();
    expect(await focused(page, "download")).toBe("Cancel");
    await press(page, "Cancel");
    await page.getByRole("button", { name: "Download", exact: true }).waitFor();
    expect(await focused(page, "cancel")).toBe("Download");
    await page.keyboard.press("Enter");
    await page.locator("progress").first().waitFor();
    server.set("mobilenet", { state: "ready", downloaded_bytes: null });
    while (!server.sent("POST /engine/models/mobilenet/load").length) await Bun.sleep(50);
    await focused(page, "downloaded");
    server.set("mobilenet", { state: "loaded" });
    await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
    await focused(page, "loaded");
  });
}, SLOW);

test("the Playground: Load, the sample photo and Start the engine again", async () => {
  await walk({ models: [model({ state: "ready" })] }, 1440, "", async (page, server) => {
    await press(page, "Load");
    while (!server.sent("POST /engine/models/mobilenet/load").length) await Bun.sleep(50);
    await focused(page, "loading");
    server.set("mobilenet", { state: "loaded" });
    await page.getByRole("button", { name: "Load", exact: true }).waitFor({ state: "detached" });
    expect(await focused(page, "loaded")).toContain("Model");
    await press(page, "Try a sample photo");
    await page.locator(".tv-share__row").first().waitFor();
    await focused(page, "sample");
    server.state.engine = engine({ state: "stopped", reason: "Gone." });
    await page.getByRole("button", { name: "Start the engine again" }).waitFor();
    await press(page, "Start the engine again");
    await page.getByText("The engine is starting.").waitFor();
    await focused(page, "start again");
  });
}, SLOW);

for (const width of [1440, 390]) {
  test(`Models at ${width}: add your own, close it, and delete it`, async () => {
    await walk({ models: [model({ state: "loaded" })] }, width, "/#/models", async (page) => {
      await press(page, "Add your own");
      await press(page, "Close");
      await page.getByRole("button", { name: "Unload" }).waitFor();
      await focused(page, "close");
      await press(page, "Add your own");
      await page.locator("input[data-files]").first().waitFor({ state: "attached" });
      await page.getByRole("region", { name: "Add your own" }).locator("label input[type=file]").focus();
      const chooser = page.waitForEvent("filechooser");
      await page.keyboard.press("Enter");
      await (await chooser).setFiles({ name: "pets.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx(CLASSIFIER)) });
      await page.getByRole("button", { name: "Add model" }).waitFor();
      // on the model's name, not on a button that would send it
      expect(await focused(page, "choose a file")).toBe("pets");
      await press(page, "Add model");
      await page.getByRole("button", { name: "Try it" }).waitFor();
      expect(await focused(page, "add model")).toBe("Try it");
      await press(page, "Delete");
      await page.getByRole("button", { name: "Keep it" }).waitFor();
      expect(await focused(page, "ask")).toBe("Keep it");
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: "Keep it" }).waitFor({ state: "detached" });
      expect(await focused(page, "escape")).toBe("Delete");
      await page.keyboard.press("Enter");
      await press(page, "Delete pets");
      await page.getByRole("button", { name: "Delete pets" }).waitFor({ state: "detached" });
      await focused(page, "delete");
    });
  }, SLOW);
}

test("Try again lands on the answer, and a refused delete goes back to Delete", async () => {
  await walk({ models: [model({ state: "loaded" })] }, 1440, "", async (page, server) => {
    server.state.refuse["POST /engine/classify"] = { status: 503, detail: "Busy." };
    await press(page, "Try a sample photo");
    await press(page, "Try again");
    await page.locator(".tv-share__row").first().waitFor();
    expect(await focused(page, "try again")).toContain("Answer");
    server.set("mobilenet", { state: "ready" });
    server.state.refuse["DELETE /engine/api/v1/models/mobilenet"] = { status: 409, detail: "It is in use." };
    server.state.slow["DELETE /engine/api/v1/models/mobilenet"] = 300;
    await page.goto(server.url + "/#/models/mobilenet");
    await press(page, "Delete");
    await press(page, "Delete MobileNetV4 small");
    await page.getByText("It is in use.").filter({ visible: true }).first().waitFor();
    await page.waitForTimeout(300);
    expect(await focused(page, "refused delete")).toBe("Delete");
  }, [503, 409]);
}, SLOW);
