// Copyright (c) 2026 Torviello.
// An answer that never comes: what only starts something gives up with a
// reason; what may rightly take long says so and can be left.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State>, hash = "#/models") => {
  server = serve(state);
  page = open(server.url, hash, "", 400);
};
afterEach(() => {
  page.close();
  server.stop();
});

const NEVER = 3000;
const GAVE_UP = "Serve did not answer in time, so it is not known whether this was done.";
const LONG = "This is taking longer than usual.";
const usable = (label: string) => until(() => page.button(label) && !page.button(label)!.disabled, `${label} usable again`);

for (const [what, state, label, call] of [
  ["Download", { models: [model()] }, "Download 15 MB", "POST /engine/models/mobilenet/download"],
  ["Cancel", { models: [model({ state: "downloading", downloaded_bytes: 5 })] }, "Cancel", "DELETE /engine/models/mobilenet/download"],
] as const) {
  test(`${what} that is never answered gives up and can be pressed again`, async () => {
    start({ ...state, models: [...state.models], slow: { [call]: NEVER } });
    await page.press(label);
    await page.shows(GAVE_UP);
    await usable(label);
  });
}

test("a save and a restart that are never answered give up", async () => {
  start({ slow: { "PUT /api/settings": NEVER } }, "#/settings");
  await until(() => page.target.querySelector("form"), "the form");
  const threads = page.target.querySelector<HTMLInputElement>('input[type="number"][max="1024"]')!;
  threads.value = "3";
  threads.dispatchEvent(new Event("input", { bubbles: true }));
  await page.press("Save settings");
  await page.shows(GAVE_UP);
  // the press is not ignored
  delete server.state.slow["PUT /api/settings"];
  await page.press("Save settings");
  await page.shows("Saved. Restart the engine to use it.");
  server.state.slow["POST /api/engine/restart"] = NEVER;
  await page.press("Restart the engine");
  await page.shows(GAVE_UP);
  await usable("Restart the engine");
});

for (const [what, state, label, call] of [
  ["Load", { models: [model({ state: "ready" })] }, "Load", "POST /engine/models/mobilenet/load"],
  ["Unload", { models: [model({ state: "loaded" })] }, "Unload", "POST /engine/models/mobilenet/unload"],
] as const) {
  test(`${what} that takes long says so, and waiting can be stopped`, async () => {
    start({ ...state, models: [...state.models], slow: { [call]: NEVER } });
    await page.press(label);
    await page.shows(LONG);
    await page.press("Stop waiting");
    await usable(label);
    expect(page.text()).not.toContain(LONG);
  });
}

test("a photo that takes long says so, and waiting can be stopped", async () => {
  start({ models: [model({ state: "loaded" })], slow: { "POST /engine/classify": NEVER } }, "#/playground");
  await page.choose(jpeg());
  await page.shows(LONG);
  await page.press("Stop waiting");
  await page.shows("Stopped waiting.");
  await usable("Try again");
});

test("an import that takes long says so and is not hidden", async () => {
  start({ models: [model({ state: "loaded" })], slow: { "POST /api/models/import": 600 } });
  await page.press("Add your own");
  const input = await until(() => page.target.querySelector<HTMLInputElement>("input[data-files]:not(:disabled)"), "the input");
  Object.defineProperty(input, "files", { value: [new File([onnx({ ...CLASSIFIER, weights: 10 })], "pets.onnx")], configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
  await page.press("Add model");
  await page.shows(LONG);
  expect(page.button("Stop waiting")).toBeUndefined();
  await page.shows("Try it");
});

test("questions that are never answered end too, so that nothing stays locked", async () => {
  start({ models: [model({ state: "ready" })] });
  await page.shows("MobileNetV4 small");
  server.state.slow["GET /api/status"] = NEVER;
  await page.press("Load");
  await page.shows("Torviello Serve is not answering.");
});
