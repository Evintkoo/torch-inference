// Copyright (c) 2026 Torviello.
// What was true stops being said once it is not: an old error, a timer of an
// earlier photo, a list that arrives after the pause, a malformed refusal.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { engine, model, points, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State>, hash = "#/models", patience = 400) => {
  server = serve(state);
  page = open(server.url, hash, "", patience);
};
afterEach(() => {
  page.close();
  server.stop();
});

const loaded = () => [model({ state: "loaded" })];
const stopped = () => engine({ state: "stopped", reason: "Gone." });
const announced = () => [...page.target.querySelectorAll('[role="status"]')].map((e) => e.textContent).join(" ");
const LONG = "This is taking longer than usual.";
const REFUSED = "The engine cannot be started now.";

test("the error of a refused restart ends when the engine moves on", async () => {
  start({ engine: stopped(), refuse: { "POST /api/engine/restart": { status: 409, detail: REFUSED } } });
  await page.press("Start the engine again");
  await page.shows(REFUSED);
  server.state.engine = engine({ state: "starting" });
  await page.shows("The engine is starting.");
  expect(page.text()).not.toContain(REFUSED);
  server.state.engine = engine();
  await page.shows("The engine is running");
  expect(page.text()).not.toContain(REFUSED);
});

test("Pause before the lists have arrived holds what is shown", async () => {
  start({ models: loaded(), points: points([1, 2]), slow: { "GET /api/requests": 300, "GET /api/activity": 300 } }, "#/activity", 5000);
  server.note("mobilenet", "classification");
  await page.press("Pause");
  await Bun.sleep(700);
  await page.shows("Fetching the latest requests…");
  expect(page.text()).toContain("Fetching the last hour…");
  expect(page.target.querySelector(".tv-strip__empty")?.textContent ?? "").toBe("");
  await page.press("Continue");
  await until(() => !page.text().includes("Fetching"), "the lists");
});

test("a question that is not answered in time is not worded as an action", async () => {
  start({ models: loaded() });
  await page.shows("MobileNetV4 small");
  server.state.slow["GET /api/models"] = 3000;
  await page.shows("Serve did not answer in time.");
  expect(page.text()).not.toContain("whether this was done");
});

test("the timer of an earlier photo does not call the next one slow", async () => {
  start({ models: loaded(), slow: { "POST /engine/classify": 5000 } }, "#/playground", 1000);
  await page.choose(jpeg());
  await until(() => server.sent("POST /engine/classify").length === 1, "the first photo");
  await Bun.sleep(700);
  await page.choose(jpeg("dog.jpg"));
  await until(() => server.sent("POST /engine/classify").length === 2, "the second photo");
  await Bun.sleep(600);
  expect(page.text()).not.toContain(LONG);
  await page.shows(LONG);
});

test("Serve going away during a pressed start is read out", async () => {
  start({ engine: stopped() });
  await page.press("Start the engine again");
  await page.shows("The engine is starting.");
  server.stop();
  await page.shows("Torviello Serve is not answering.");
  await until(() => announced().includes("is not answering"), "the announcement");
});

for (const body of ['{"errors":null}', '{"detail":{"why":"no"},"errors":null}', '{"errors":{"port":5}}', '"no"', '{"detail":["a"],"errors":["b"]}']) {
  test(`a refusal of the shape ${body} is said, and Save stays usable`, async () => {
    start({ refuse: { "PUT /api/settings": { status: 422, detail: "", body } } }, "#/settings");
    const threads = await until(() => page.target.querySelector<HTMLInputElement>('input[type="number"][max="1024"]'), "the form");
    threads.value = "3";
    threads.dispatchEvent(new Event("input", { bubbles: true }));
    await page.press("Save settings");
    await page.shows("Nothing was saved. The request failed with status 422.");
    await page.press("Save settings");
    await page.shows("Saved. Restart the engine to use it.");
  });
}

test("a photo the model gave no answer for says so", async () => {
  start({ models: loaded(), garbled: { "POST /engine/classify": '{"data":[],"meta":{"latency_ms":9,"request_id":"r1"}}' } }, "#/playground");
  await page.choose(jpeg());
  await page.shows("The model gave no answer for this photo.");
  expect(page.text()).not.toContain("Best matches");
});

test("Serve not answering is said once on Activity", async () => {
  start({ models: loaded(), points: points([1, 2]) }, "#/activity");
  await page.shows("No requests to list.");
  server.stop();
  const away = "Nothing new can be shown until Torviello Serve answers.";
  await page.shows(away);
  await Bun.sleep(300);
  expect(page.text().split(away).length - 1).toBe(1);
});
