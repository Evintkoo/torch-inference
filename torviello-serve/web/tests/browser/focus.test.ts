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
const focused = async (page: Page, step: string): Promise<{ text: string; action: boolean }> => {
  await page.waitForTimeout(150);
  const got = await page.evaluate(() => {
    const e = document.activeElement as HTMLElement | null;
    if (!e || e === document.body) return null;
    return { text: (e.getAttribute("aria-label") ?? e.textContent ?? "").replace(/\s+/g, " ").trim(), action: e.matches("button, a[href], input, select, textarea") };
  });
  expect({ step, lost: got === null }).toEqual({ step, lost: false });
  return got!;
};

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).filter({ visible: true });

const press = async (page: Page, name: string) => {
  await button(page, name).focus();
  await page.keyboard.press("Enter");
};

/** Every call that changes something, in order. */
const changes = (server: TestServer) => server.requests.filter((r) => r.method !== "GET").map((r) => `${r.method} ${r.path}`);

async function sent(server: TestServer, call: string): Promise<void> {
  while (!changes(server).includes(call)) await Bun.sleep(20);
}

const headingOrSays = (page: Page, text: string) => page.getByText(text).filter({ visible: true }).first().waitFor();

const LOAD = "POST /engine/models/mobilenet/load";
const DOWNLOAD = "POST /engine/models/mobilenet/download";
const CANCEL = "DELETE /engine/models/mobilenet/download";
const DELETE = "DELETE /engine/api/v1/models/mobilenet";

interface Gone {
  state: Partial<State>;
  hash?: string;
  /** Brings the page to where the control is, and returns its name. */
  reach: (page: Page, server: TestServer) => Promise<string>;
  /** Waits until the control has gone; `pressed` is false for one that goes by itself. */
  gone: (page: Page, server: TestServer) => Promise<unknown>;
  pressed?: boolean;
  /** Every change the server is asked for, however often the key is pressed. */
  sends: string[];
  /** A part of what then has the focus. */
  on?: string;
  /** The focus is back on what opened the panel, which is a button. */
  opener?: boolean;
  refused?: number[];
}

const removed = (page: Page, name: string) => button(page, name).first().waitFor({ state: "detached" });
const gives = (name: string) => async () => name;
const downloading = () => ({ models: [model({ state: "downloading", downloaded_bytes: 5_000_000 })] });

const GONE: Record<string, Gone> = {
  "first start: Download": {
    state: { models: [model()] }, reach: gives("Download"), gone: (page) => removed(page, "Download"), sends: [DOWNLOAD], on: "%",
  },
  "first start: Cancel": {
    state: downloading(), reach: gives("Cancel"), gone: (page) => removed(page, "Cancel"), sends: [CANCEL],
  },
  "first start: a download that ends by itself": {
    state: downloading(), reach: gives("Cancel"), pressed: false,
    async gone(page, server) {
      server.set("mobilenet", { state: "ready", downloaded_bytes: null });
      await sent(server, LOAD);
      await removed(page, "Cancel");
    },
    sends: [LOAD],
  },
  "details: Download": {
    state: { models: [model()] }, hash: "/#/models", reach: gives("Download 15 MB"), gone: (page) => removed(page, "Download 15 MB"),
    sends: [DOWNLOAD], on: "%",
  },
  "details: Cancel": {
    state: downloading(), hash: "/#/models", reach: gives("Cancel"), gone: (page) => removed(page, "Cancel"), sends: [CANCEL], on: "MobileNetV4 small",
  },
  "details: a download that ends by itself": {
    state: downloading(), hash: "/#/models", reach: gives("Cancel"), pressed: false,
    async gone(page, server) {
      server.set("mobilenet", { state: "ready", downloaded_bytes: null });
      await sent(server, LOAD);
      await removed(page, "Cancel");
    },
    // the first model is loaded as soon as it has arrived
    sends: [LOAD],
  },
  "details: Load": {
    state: { models: [model({ state: "ready" })] }, hash: "/#/models", reach: gives("Load"), gone: (page) => removed(page, "Load"),
    sends: [LOAD], on: "Loading it into memory",
  },
  "details: Unload": {
    state: { models: [model({ state: "loaded" })] }, hash: "/#/models", reach: gives("Unload"), gone: (page) => removed(page, "Unload"),
    sends: ["POST /engine/models/mobilenet/unload"], on: "MobileNetV4 small",
  },
  "details: Delete a catalog model": {
    state: { models: [model({ state: "ready" })] }, hash: "/#/models",
    async reach(page) {
      await press(page, "Delete");
      return "Delete MobileNetV4 small";
    },
    gone: (page) => removed(page, "Delete MobileNetV4 small"), sends: [DELETE], on: "MobileNetV4 small",
  },
  "the top bar: Load": {
    state: { models: [model({ state: "ready" })] }, reach: gives("Load"), gone: (page) => removed(page, "Load"), sends: [LOAD],
  },
  "Add model": {
    state: { models: [model({ state: "loaded" })] }, hash: "/#/models",
    async reach(page) {
      await press(page, "Add your own");
      await page.locator("input[data-files]:not([disabled])").waitFor({ state: "attached" });
      await page.setInputFiles("input[data-files]", { name: "pets.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx(CLASSIFIER)) });
      return "Add model";
    },
    gone: (page) => button(page, "Try it").waitFor(), sends: ["POST /api/models/import"], on: "pets",
  },
  "Try it": {
    state: { models: [model({ state: "loaded" })] }, hash: "/#/models",
    async reach(page) {
      await press(page, "Add your own");
      await page.locator("input[data-files]:not([disabled])").waitFor({ state: "attached" });
      await page.setInputFiles("input[data-files]", { name: "pets.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx(CLASSIFIER)) });
      await press(page, "Add model");
      return "Try it";
    },
    gone: (page) => removed(page, "Try it"), sends: ["POST /api/models/import", "POST /engine/models/mine/load"],
  },
  "Close on Add your own": {
    state: { models: [model({ state: "loaded" })] }, hash: "/#/models",
    async reach(page) {
      await press(page, "Add your own");
      return "Close";
    },
    gone: (page) => removed(page, "Close"), sends: [], on: "Add your own", opener: true,
  },
  "Start the engine again": {
    state: { models: [model({ state: "loaded" })], engine: engine({ state: "stopped", reason: "Gone." }) },
    reach: gives("Start the engine again"), gone: (page) => headingOrSays(page, "The engine is starting."), sends: ["POST /api/engine/restart"],
  },
  "Try a sample photo": {
    state: { models: [model({ state: "loaded" })] }, reach: gives("Try a sample photo"), gone: (page) => page.locator(".tv-share__row").first().waitFor(),
    sends: ["POST /engine/classify"],
  },
  "Try again": {
    state: { models: [model({ state: "loaded" })], refuse: { "POST /engine/classify": { status: 503, detail: "Busy." } } },
    async reach(page) {
      await press(page, "Try a sample photo");
      return "Try again";
    },
    gone: (page) => page.locator(".tv-share__row").first().waitFor(), sends: ["POST /engine/classify", "POST /engine/classify"],
    refused: [503],
  },
};

for (const [what, it] of Object.entries(GONE)) {
  test(`${what}: Enter twice and Space twice do nothing more`, async () => {
    for (const key of ["Enter", "Space"]) {
      // a fresh copy: the server changes what it is given
      const state = { ...it.state, refuse: { ...it.state.refuse } };
      await walk(state, 1440, it.hash ?? "", async (page, server) => {
        const name = await it.reach(page, server);
        await button(page, name).focus();
        if (it.pressed !== false) await page.keyboard.press(key);
        await it.gone(page, server);
        const first = await focused(page, `${what}, ${key}`);
        expect({ key, action: first.action }).toEqual({ key, action: !!it.opener });
        if (it.on) expect(first.text).toContain(it.on);
        await page.keyboard.press(key);
        if (it.pressed === false) await page.keyboard.press(key);
        await page.waitForTimeout(400);
        expect({ key, sent: changes(server) }).toEqual({ key, sent: it.sends });
      }, it.refused);
    }
  }, SLOW);
}

for (const width of [1440, 390]) {
  test(`Models at ${width}: add your own, close it, and delete it`, async () => {
    await walk({ models: [model({ state: "loaded" })] }, width, "/#/models", async (page) => {
      await press(page, "Add your own");
      await press(page, "Close");
      await page.getByRole("button", { name: "Unload" }).waitFor();
      expect((await focused(page, "close")).text).toBe("Add your own");
      await press(page, "Add your own");
      await page.locator("input[data-files]").first().waitFor({ state: "attached" });
      await page.getByRole("region", { name: "Add your own" }).locator("label input[type=file]").focus();
      const chooser = page.waitForEvent("filechooser");
      await page.keyboard.press("Enter");
      await (await chooser).setFiles({ name: "pets.onnx", mimeType: "application/octet-stream", buffer: Buffer.from(onnx(CLASSIFIER)) });
      await page.getByRole("button", { name: "Add model" }).waitFor();
      // on the model's name, not on a button that would send it
      expect((await focused(page, "choose a file")).text).toBe("pets");
      await press(page, "Add model");
      await page.getByRole("button", { name: "Try it" }).waitFor();
      expect((await focused(page, "add model")).action).toBe(false);
      await press(page, "Delete");
      await page.getByRole("button", { name: "Keep it" }).waitFor();
      expect(await focused(page, "ask")).toMatchObject({ text: "Keep it" });
      await page.keyboard.press("Escape");
      await page.getByRole("button", { name: "Keep it" }).waitFor({ state: "detached" });
      expect((await focused(page, "escape")).text).toBe("Delete");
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
    expect((await focused(page, "try again")).text).toContain("Answer");
    server.set("mobilenet", { state: "ready" });
    server.state.refuse["DELETE /engine/api/v1/models/mobilenet"] = { status: 409, detail: "It is in use." };
    server.state.slow["DELETE /engine/api/v1/models/mobilenet"] = 300;
    await page.goto(server.url + "/#/models/mobilenet");
    await press(page, "Delete");
    await press(page, "Delete MobileNetV4 small");
    await page.getByText("It is in use.").filter({ visible: true }).first().waitFor();
    await page.waitForTimeout(300);
    expect((await focused(page, "refused delete")).text).toBe("Delete");
  }, [503, 409]);
}, SLOW);
