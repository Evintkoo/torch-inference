// Copyright (c) 2026 Torviello.
// The page says what Serve and the engine really do: what each setting changes,
// what a restart of the engine applies, and nothing that stopped being true.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { model, points, serve, settings, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State>, hash = "#/settings") => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const waiting = () => page.target.querySelector(".later")?.textContent!.replace(/\s+/g, " ") ?? "";
const form = () => until(() => page.target.querySelector("form"), "the form");
const type = (name: string, value: string) => {
  const label = [...page.target.querySelectorAll("label")].find((l) => l.textContent!.trim().startsWith(name))!;
  const input = document.getElementById(label.htmlFor) as HTMLInputElement;
  input.value = value;
  input.dispatchEvent(new Event("input", { bubbles: true }));
};

test("each setting says what it really changes", async () => {
  start({});
  await form();
  const said = page.text();
  expect(said).toContain("A larger photo or other request is refused. A model file you add may be up to 1,024 MB.");
  expect(said).toContain("Used by models that name what is in a photo, not by detectors; their scores can differ slightly from the processor's.");
  expect(said).toContain("A new one is used once Torviello Serve itself is started again.");
  expect(said).toContain("move them yourself, or download or add them again.");
});

test("a new port alone offers no engine restart and says what to do", async () => {
  start({ settings: settings({ port: 8430 }) });
  await until(waiting, "what waits");
  expect(waiting()).toContain("Port: 8421 now, 8430 after Torviello Serve is started again.");
  expect(waiting()).toContain("Stop Torviello Serve and start it again, then open http://127.0.0.1:8430.");
  expect(waiting()).not.toContain("Restarting stops the engine");
  expect(page.button("Restart the engine")).toBeUndefined();
});

test("a new port beside another change says both", async () => {
  start({ settings: settings({ port: 8430, threads: 4 }) });
  await until(waiting, "what waits");
  expect(waiting()).toContain("Restarting the engine applies everything but the port.");
  expect(waiting()).toContain("Stop Torviello Serve and start it again, then open http://127.0.0.1:8430.");
  expect(page.button("Restart the engine")).toBeDefined();
});

for (const [what, typed, words] of [
  ["the port", [["Port", "8430"]], "Saved. Start Torviello Serve again to use it."],
  ["the port and more", [["Port", "8430"], ["Threads", "4"]], "Saved. Restart the engine to use it; the port needs Torviello Serve started again."],
  ["another setting", [["Threads", "4"]], "Saved. Restart the engine to use it."],
] as const) {
  test(`saving ${what} says how it comes into use`, async () => {
    start({});
    await form();
    for (const [name, value] of typed) type(name, value);
    await page.press("Save settings");
    await page.shows(words);
  });
}

const GONE = "Torviello Serve is not answering.";
/** The message beside a button, which the notice words at greater length. */
const beside = (words: string) => [...page.target.querySelectorAll("p, span")].some((e) => e.textContent!.trim() === words);

/** Stops Serve, presses, and brings it back at the same address. */
async function away(press: () => Promise<unknown>, words: string, state: Partial<State>): Promise<void> {
  const port = Number(new URL(server.url).port);
  server.stop();
  await press();
  await until(() => beside(words), "the message");
  await Bun.sleep(200);
  expect(beside(words)).toBe(true);
  server = serve(state, undefined, port);
  await until(() => !beside(words), "the message to go");
}

test("a call that found Serve gone stops saying so once Serve answers", async () => {
  const state = { models: [model({ state: "ready" })] };
  start(state, "#/models");
  await until(() => page.button("Load"), "the button");
  await away(() => page.press("Load"), GONE, state);
});

test("a save that found Serve gone stops saying so, and the change stays unsaved", async () => {
  start({});
  await form();
  type("Threads", "4");
  await away(() => page.press("Save settings"), `Nothing was saved. ${GONE}`, {});
  await page.shows("Not saved yet.");
});

test("an import that found Serve gone stops saying so", async () => {
  const state = { models: [model({ state: "loaded" })] };
  start(state, "#/models");
  await page.press("Add your own");
  const input = await until(() => page.target.querySelector<HTMLInputElement>("input[data-files]:not(:disabled)"), "the input");
  Object.defineProperty(input, "files", { value: [new File([onnx({ ...CLASSIFIER, weights: 10 })], "pets.onnx")], configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => page.button("Add model") && !page.button("Add model")!.disabled, "ready to add");
  await away(() => page.press("Add model"), GONE, state);
});

test("the queue chart says what it counts, and one model's table lists that model alone", async () => {
  const row = (id: string) => ({ id, requests: 3, errors: 0, p50_ms: 5, p99_ms: 9 });
  start({ models: [model({ state: "loaded" })], points: points([1, 2]), perModel: [row("mobilenet"), row("dfine")] }, "#/activity/mobilenet");
  await page.shows("Each model, in this hour");
  expect(page.text()).toContain("Requests being answered at once");
  expect(page.text()).not.toContain("waiting in the queue");
  const table = [...page.target.querySelectorAll("table")].find((t) => t.querySelector("caption")!.textContent === "Each model, in this hour")!;
  await until(() => table.querySelector("tbody th"), "a row");
  expect([...table.querySelectorAll("tbody tr")].map((r) => r.textContent!.includes("dfine"))).toEqual([false]);
});
