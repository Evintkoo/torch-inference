// Copyright (c) 2026 Torviello.
// The Settings screen: the fields and their ranges, a refused value, a restart,
// a new port and leaving with changes that are not saved.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { model, serve, settings, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = async (state: Partial<State> = {}) => {
  server = serve(state);
  page = open(server.url, "#/settings");
  await until(() => page.target.querySelector("form"), "the settings");
};
afterEach(() => {
  page.close();
  server.stop();
});

const form = () => page.target.querySelector("form")!;
const field = (label: string) => {
  const found = [...form().querySelectorAll("label")].find((l) => l.textContent!.trim() === label)!;
  return form().querySelector<HTMLInputElement>(`[id="${found.htmlFor}"]`)!;
};
const type = (label: string, value: string) => {
  field(label).value = value;
  field(label).dispatchEvent(new Event("input", { bubbles: true }));
};
const about = (label: string) => field(label).closest(".tv-field")!.textContent!.replace(/\s+/g, " ");
const saved = () => JSON.parse(server.sent("PUT /api/settings").at(-1)!.body);
const change = (to: string) => {
  location.hash = to;
  window.dispatchEvent(new Event("hashchange"));
};
const dialog = () => page.target.querySelector<HTMLDialogElement>("dialog.tv-confirm")!;

test("each setting says what it changes and its range; only those of the contract are sent", async () => {
  await start();
  expect([...form().querySelectorAll("label, .tv-switch > span")].map((l) => l.textContent!.trim())).toEqual([
    "Model folder", "Port", "Neural Engine", "Sessions", "Threads", "Largest upload, in MB", "Loaded models at most",
  ]);
  expect(about("Port")).toContain("From 1,024 to 65,535.");
  expect(about("Model folder")).toContain("moves no files");
  type("Threads", "2");
  await page.press("Save settings");
  await until(() => server.sent("PUT /api/settings").length, "a save");
  expect(saved()).toEqual(settings({ threads: 2 }));
});

test("a computer without a Neural Engine has no switch for it", async () => {
  await start({ settings: settings({ neural_engine: null }), active: settings({ neural_engine: null }) });
  expect(form().querySelector('[role="switch"]')).toBeNull();
  type("Threads", "2");
  await page.press("Save settings");
  await until(() => server.sent("PUT /api/settings").length, "a save");
  expect(saved().neural_engine).toBeNull();
});

test("a refused value is said beside its field, and the rest stays typed", async () => {
  await start();
  type("Port", "80");
  type("Model folder", "/Users/someone/other");
  type("Sessions", "");
  await page.press("Save settings");
  await until(() => about("Sessions").includes("Enter a number."), "the empty field");
  expect(server.sent("PUT /api/settings")).toHaveLength(0);
  type("Sessions", "4");
  await page.press("Save settings");
  await until(() => about("Port").includes("Use 1024 to 65535."), "the server's reason");
  expect(field("Port").getAttribute("aria-invalid")).toBe("true");
  expect([field("Port").value, field("Model folder").value, field("Sessions").value]).toEqual(["80", "/Users/someone/other", "4"]);
  expect(page.text()).toContain("Nothing was saved.");
  // a poll does not take back what is typed
  await Bun.sleep(100);
  expect(field("Port").value).toBe("80");
});

test("saved and not yet in use: what a restart interrupts, the new address, one button", async () => {
  await start({ models: [model({ state: "loaded" }), model({ id: "b", state: "downloading", downloaded_bytes: 1 })] });
  type("Port", "8430");
  await until(() => about("Port").includes("The new address is http://127.0.0.1:8430."), "the new address");
  await page.press("Save settings");
  await page.shows("Waiting for a restart");
  await page.shows("Port: 8421 now, 8430 after the restart.");
  await page.shows("This page's address becomes http://127.0.0.1:8430.");
  await page.shows("1 loaded model must be loaded again. 1 download under way stops.");
  await page.press("Restart the engine");
  await until(() => server.sent("POST /api/engine/restart").length === 1 && !page.text().includes("Waiting for a restart"), "the restart");
});

test("leaving with changes asks once: Stay keeps them, Leave goes", async () => {
  await start();
  change("#/logs");
  expect(dialog().open).toBe(false);
  change("#/settings");
  await until(() => page.target.querySelector("form"), "the settings again");
  type("Threads", "2");
  await page.shows("Not saved yet.");
  change("#/models");
  await until(() => dialog().open, "the question");
  expect(location.hash).toBe("#/settings");
  await page.press("Stay here", dialog());
  expect([dialog().open, field("Threads").value]).toEqual([false, "2"]);
  change("#/models");
  await until(() => dialog().open, "the question again");
  await page.press("Leave without saving", dialog());
  window.dispatchEvent(new Event("hashchange"));
  await until(() => !page.target.querySelector("form") && location.hash === "#/models", "the models");
  change("#/settings");
  await until(() => page.target.querySelector("form"), "the settings once more");
  expect(field("Threads").value).toBe("0");
});

test("an answer that cannot be read is said on the screen", async () => {
  server = serve();
  server.state.garbled["GET /api/settings"] = "{}";
  page = open(server.url, "#/settings");
  await page.shows("Serve sent an answer this page cannot read.");
  delete server.state.garbled["GET /api/settings"];
  await until(() => page.target.querySelector("form"), "the next answer");
});

test("a restart says only what it would interrupt", async () => {
  await start({ settings: settings({ port: 8430 }) });
  await page.shows("Requests being answered fail.");
  expect(page.text()).not.toMatch(/0 (loaded|download)/);
});
