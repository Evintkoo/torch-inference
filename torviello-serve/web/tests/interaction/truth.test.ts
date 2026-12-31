// Copyright (c) 2026 Torviello.
// The page says what Serve and the engine really do: what each setting changes,
// what a restart of the engine applies, and nothing that stopped being true.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { CLASSIFIER, onnx } from "../onnx-bytes";
import { engine, model, points, serve, settings, type State, type TestServer } from "../server";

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
  await until(() => beside(UNSURE), "what became of the press");
});

const UNSURE = "The connection was lost, so it is not known whether this was done.";
const LOAD = "POST /engine/models/mobilenet/load";

/** Presses Load on a connection that is cut, with Serve otherwise answering. */
async function cut(): Promise<void> {
  start({ models: [model({ state: "ready" })], drop: LOAD }, "#/models");
  await page.press("Load");
  for (let i = 0; i < 100 && !beside(UNSURE); i++) await Bun.sleep(100);
  expect(beside(UNSURE)).toBe(true);
  delete server.state.drop;
}

test("one dropped call with Serve alive says that the press may have failed, until the next press", async () => {
  await cut();
  await Bun.sleep(300);
  expect(beside(UNSURE)).toBe(true);
  server.state.slow[LOAD] = 300;
  await page.press("Load");
  expect(beside(UNSURE)).toBe(false);
}, 20_000);

test("what was said of a dropped call goes when the model's state changes", async () => {
  await cut();
  server.set("mobilenet", { state: "loaded" });
  await until(() => !beside(UNSURE), "the words to go");
}, 20_000);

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
  await away(() => page.press("Add model"), GONE, { ...state, engine: engine({ state: "stopped", reason: "Gone." }) });
  await until(() => beside(UNSURE), "what became of the press");
});

test("a chosen model that was not asked is spoken of by name, whatever the others did", async () => {
  const models = [model({ state: "loaded" }), model({ id: "dfine", name: "D-FINE small", task: "detection", state: "loaded" })];
  start({ models, points: points([0, 0]), perModel: [{ id: "dfine", requests: 7, errors: 0, p50_ms: 5, p99_ms: 9 }] }, "#/activity/mobilenet");
  await page.shows("MobileNetV4 small was not asked in this hour.");
  expect(page.text()).toContain("No requests to MobileNetV4 small in this hour.");
  expect(page.text()).not.toContain("No model was asked");
  expect(page.text()).not.toContain("No requests in this hour");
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

const GIVEN = "This start was given a port with --port, and uses 8421; the saved port is used at the next start without --port.";
const about = () => page.text();

test("a port given at the start is said, and is no reason to start Serve again", async () => {
  start({ portGiven: true, settings: settings({ port: 8430 }) });
  await form();
  expect(about()).toContain(GIVEN);
  expect(about()).not.toContain("A new one is used once");
  expect(page.target.querySelector(".later")).toBeNull();
  type("Port", "8440");
  await until(() => page.button("Discard changes"), "a change");
  expect(about()).not.toContain("The new address is");
  await page.press("Save settings");
  await page.shows("Saved.");
  expect(about()).not.toContain("Torviello Serve again");
  expect(page.target.querySelector(".later")).toBeNull();
});

test("a given port beside another change asks for the engine alone", async () => {
  start({ portGiven: true, settings: settings({ port: 8430, threads: 4 }) });
  await until(waiting, "what waits");
  expect(waiting()).not.toContain("Port:");
  expect(waiting()).not.toContain("start it again");
  expect(page.button("Restart the engine")).toBeDefined();
});

test("an answer that does not say whether a port was given counts as not", async () => {
  start({ settings: settings({ port: 8430 }) });
  await until(waiting, "what waits");
  expect(waiting()).toContain("Stop Torviello Serve and start it again");
  expect(about()).not.toContain("--port");
});

const before = (rps: (number | null)[]) => points(rps).map((p) => (p.rps === null ? { ...p, errors: null } : p));

test("an hour partly before Serve started speaks of the time since it did", async () => {
  start({ models: [model({ state: "loaded" })], points: before([null, null, 0, 0]) }, "#/activity");
  await page.shows("No requests since Torviello Serve started.");
  expect(about()).toContain("No model was asked since Torviello Serve started.");
  expect(about()).not.toContain("Not known for this hour.");
  expect(about()).not.toContain("No requests in this hour");
  page.go("#/activity/mobilenet");
  await page.shows("MobileNetV4 small was not asked since Torviello Serve started.");
  expect(about()).toContain("No requests to MobileNetV4 small since Torviello Serve started.");
  server.state.points = before([0, 0]);
  await page.shows("MobileNetV4 small was not asked in this hour.");
  server.state.points = before([null, null]);
  await page.shows("Not known for this hour.");
  // the list of latest requests has its own words for being empty
  expect(about()).not.toMatch(/No requests (since|in this hour|to Mobile)/);
});

// Serve could not have the saved port and took the next one. Nothing waits for
// a restart, and the saved port's address belongs to another program.
test("a port another program has is said, not waited for", async () => {
  start({ portTaken: 8421, settings: settings({ port: 8421 }), active: settings({ port: 8422 }) }, "#/settings");
  await page.shows("Port 8421 was taken by another program, so this page is at 8422.");
  expect(page.text()).not.toContain("Waiting for a restart");
  expect(page.text()).not.toContain("127.0.0.1:8421");
  expect(page.text()).not.toContain("The number at the end of this page's address");
});
