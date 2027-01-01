// Copyright (c) 2026 Torviello.
// What the page says: once, about the right thing, and only what helps.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { detector, engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}, hash?: string) => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const region = () => page.target.querySelector("[data-announce]")!;
// every text the region has held: under load two steps can fall between two looks
let heard: string[] = [];
const listen = () => {
  heard = [];
  new MutationObserver(() => heard.push(region().textContent!)).observe(region(), { subtree: true, childList: true, characterData: true });
};
const says = (words: string) => until(() => heard.includes(words), `${words}, heard ${heard.join(" / ")}`);
const live = () => [...page.target.querySelectorAll('[role="status"], [role="alert"], [aria-live]')].map((e) => e.textContent!.replace(/\s+/g, " ").trim()).filter(Boolean);

test("one region says what became of a model, and nothing on a poll that changes nothing", async () => {
  start({ models: [model()] });
  await page.shows("Try your first model");
  expect(region().textContent).toBe("");
  listen();
  server.set("mobilenet", { state: "downloading", downloaded_bytes: 8_000_000 });
  await says("MobileNetV4 small: downloading, 50%");
  let changes = 0;
  new MutationObserver(() => changes++).observe(region(), { subtree: true, childList: true, characterData: true });
  await Bun.sleep(120);
  expect(changes).toBe(0);
  server.set("mobilenet", { state: "ready", downloaded_bytes: null });
  await says("MobileNetV4 small: downloaded");
  server.set("mobilenet", { state: "loading" });
  await says("MobileNetV4 small: loading");
  expect(live().filter((words) => words.includes("oading"))).toEqual(["MobileNetV4 small: loading"]);
  server.set("mobilenet", { state: "loaded" });
  await says("MobileNetV4 small: loaded");
  server.set("mobilenet", { state: "failed", error: "No space left." });
  await says("MobileNetV4 small: failed: No space left.");
  // on the page it stands; only one place says it aloud
  await page.shows("No space left.");
  // the sentence is Serve's, whole: the page puts no advice of its own after it
  expect(page.text()).not.toContain("Download it again");
  expect(live().filter((words) => words.includes("No space left."))).toHaveLength(1);
});

test("a stopped engine is said once", async () => {
  start({ models: [model({ state: "loaded" })], engine: engine({ state: "stopped", reason: "Gone." }) });
  await page.shows("The engine is stopped. Gone.");
  expect(live().filter((words) => /stopped/i.test(words))).toHaveLength(1);
});

test("the search finds a model by the words for what it does", async () => {
  start({ models: [model({ state: "loaded" }), detector({ state: "loaded" })] });
  await until(() => page.target.querySelector('[aria-haspopup="menu"]'), "the models");
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, cancelable: true }));
  const field = await until(() => document.querySelector<HTMLInputElement>('[role="combobox"]'), "the search");
  for (const [word, found] of [["classifier", "MobileNet"], ["classification", "MobileNet"], ["recognise", "D-FINE"], ["recognize", "MobileNet"], ["detector", "D-FINE"], ["detection", "D-FINE"]]) {
    field.value = word!;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await until(() => [...document.querySelectorAll('[role="option"]')].some((o) => o.textContent!.includes(found!)), word!);
  }
});

test("a picture that cannot be read asks for another, not for the model again", async () => {
  start({ models: [model({ state: "loaded" })] });
  server.state.refuse["POST /engine/classify"] = { status: 400, detail: "The picture could not be read." };
  await page.choose(jpeg());
  await page.shows("The picture could not be read. Try another photo.");
  expect(page.text()).not.toContain("load the model again");
  expect(page.button("Try again")).toBeUndefined();
});

test("a busy engine asks to try again: the photo is not at fault", async () => {
  start({ models: [model({ state: "loaded" })] });
  server.state.refuse["POST /engine/classify"] = { status: 429, detail: "Too many requests." };
  await page.choose(jpeg());
  await page.shows("Too many requests. Try again.");
  expect(page.text()).not.toContain("another photo");
  await page.press("Try again");
  await page.shows("tabby cat");
});

for (const status of [400, 413, 415, 422]) {
  test(`a picture refused with ${status} asks for another`, async () => {
    start({ models: [model({ state: "loaded" })] });
    server.state.refuse["POST /engine/classify"] = { status, detail: "No." };
    await page.choose(jpeg());
    await page.shows("No. Try another photo.");
    expect(page.button("Try again")).toBeUndefined();
  });
}

test("a cancelled download and a deleted model are each said once, by name", async () => {
  const own = model({ id: "mine", name: "pets", state: "ready", source: "user" });
  start({ models: [model({ state: "downloading", downloaded_bytes: 1 }), detector({ state: "ready" }), own] }, "#/models");
  await page.shows("pets");
  listen();
  server.set("mobilenet", { state: "absent", downloaded_bytes: null });
  await says("MobileNetV4 small: download cancelled");
  server.set("dfine", { state: "absent" });
  await says("D-FINE small: deleted");
  server.state.models = server.state.models.filter((m) => m.id !== "mine");
  await says("pets: deleted");
  await Bun.sleep(100);
  expect(heard.filter((words) => words.includes("deleted"))).toEqual(["D-FINE small: deleted", "pets: deleted"]);
});

test("the memory warning asks to unload only when a model is loaded", async () => {
  const big = model({ state: "ready", memory_bytes: 12 * 1024 ** 3 });
  start({ models: [big] }, "#/models/mobilenet");
  await page.shows("This model needs 12 GB of memory and about 8 GB is left. Close other programs first.");
  server.state.models = [big, detector({ state: "loaded" })];
  await page.shows("about 8 GB is left. Unload another model first.");
});

test("no detections say so without a note about percents", async () => {
  start({ models: [detector({ state: "loaded" })], detections: [] });
  await page.choose(jpeg());
  await page.shows("Nothing was found in this photo.");
  expect(page.text()).not.toContain("own estimate");
});

test("empty areas ask for nothing that cannot be done", async () => {
  start({ models: [] }, "#/models");
  await page.shows("There are no models yet.");
  // the request list is asked beside the models, and may arrive after them
  await page.shows("No requests yet.");
  expect(page.text()).not.toContain("Select a model");
  const strip = page.target.querySelector(".tv-strip")!.textContent!.replace(/\s+/g, " ");
  expect(strip).toContain("No requests yet.");
  expect(strip).not.toContain("photo");
  expect(strip).not.toContain("none yet");
});

test("the delete question is an alert dialog that says what is lost, and Escape keeps", async () => {
  start({ models: [model({ state: "ready" })] }, "#/models");
  await page.press("Delete");
  const ask = await until(() => page.target.querySelector('[role="alertdialog"]'), "the question");
  expect(document.getElementById(ask.getAttribute("aria-describedby")!)!.textContent).toContain("are removed from this computer");
  ask.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  await until(() => !page.target.querySelector('[role="alertdialog"]') && document.activeElement?.textContent!.trim() === "Delete", "kept");
});

test("a model larger than the computer's memory is said to be", async () => {
  start({ models: [model({ state: "ready", memory_bytes: 20 * 1024 ** 3 })] }, "#/models");
  await page.shows("This model needs 20 GB of memory, more than this computer has (16 GB).");
  expect(page.text()).not.toContain("Unload another model first");
});

test("the count of guesses is said once, with the usual names counted", async () => {
  start({ models: [model({ state: "loaded" })] }, "#/models");
  await page.press("Add your own");
  const said = new Set<string>();
  new MutationObserver(() => {
    const words = /\d answers? (?:is a guess|are guesses)/.exec(page.target.querySelector(".add")?.textContent ?? "")?.[0];
    if (words) said.add(words);
  }).observe(page.target, { subtree: true, childList: true, characterData: true });
  const input = await until(() => page.target.querySelector<HTMLInputElement>("input[data-files]"), "the input");
  const file = new File([onnx({ ...CLASSIFIER, outputs: { logits: [null, 1000] }, weights: 10 })], "m.onnx");
  Object.defineProperty(input, "files", { value: [file], configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
  await page.shows("1,000 names: tench");
  await page.shows("3 answers are guesses");
  expect([...said]).toEqual(["3 answers are guesses"]);
});

test("the phone list tells equal requests apart by file and first answer", async () => {
  start({ models: [model({ state: "loaded" })] });
  await page.choose(jpeg("kitchen.jpg"));
  await page.shows("tabby cat");
  const narrow = window.matchMedia;
  window.matchMedia = () => ({ matches: true }) as MediaQueryList;
  const bars = page.target.querySelector<HTMLElement>(".tv-strip__bars")!;
  await until(() => page.target.querySelector(".tv-strip [data-own]"), "the bar");
  bars.click();
  await until(() => page.target.querySelector(".tv-strip__list button")?.textContent!.includes("kitchen.jpg, tabby cat"), "the file and answer");
  window.matchMedia = narrow;
});
