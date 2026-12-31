// Copyright (c) 2026 Torviello.
// What was true stops being said once it is not: an old error, a timer of an
// earlier photo, a list that arrives after the pause, a malformed refusal.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { engine, model, points, serve, settings, type State, type TestServer } from "../server";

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
  // nothing is being fetched for this screen, so it does not say so
  await page.shows("Paused before the latest requests were loaded.");
  expect(page.text()).toContain("Paused before the last hour was loaded.");
  expect(page.text()).not.toContain("Fetching");
  expect(page.target.querySelector(".tv-strip__empty")?.textContent ?? "").toBe("");
  await page.press("Continue");
  await until(() => !/Fetching|were loaded|was loaded/.test(page.text()), "the lists");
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
  expect(announced()).toContain("The model gave no answer for this photo.");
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

const notice = () => page.target.querySelector(".tv-app__notice")?.textContent ?? "";
const SILENT = "Serve did not answer in time";

for (const [what, patience, refusal] of [
  ["a timeout", 400, undefined],
  ["a 409", 5000, { status: 409, detail: REFUSED }],
] as const) {
  test(`${what} that comes after the engine is running again says nothing`, async () => {
    start({
      engine: stopped(),
      // an answer that is given up on must not arrive and restart the engine here
      slow: { "POST /api/engine/restart": refusal ? 700 : 5000 },
      refuse: refusal ? { "POST /api/engine/restart": refusal } : {},
    }, "#/models", patience);
    await page.press("Start the engine again");
    server.state.engine = engine();
    await page.shows("The engine is running");
    await Bun.sleep(1000);
    expect(notice()).not.toContain(refusal ? REFUSED : SILENT);
    expect(announced()).not.toContain(refusal ? REFUSED : SILENT);
    // and it does not come back when the engine stops for another reason
    server.state.engine = engine({ state: "stopped", reason: "Out of memory." });
    await page.shows("Out of memory.");
  });
}

test("a refusal while the engine stays stopped is read and stays", async () => {
  start({ engine: stopped(), refuse: { "POST /api/engine/restart": { status: 409, detail: REFUSED } } });
  await page.press("Start the engine again");
  await until(() => announced().includes(REFUSED), "the announcement");
  await Bun.sleep(200);
  expect(notice()).toContain(REFUSED);
});

const waiting = () => page.target.querySelector(".later");

test("a restart refused in Settings says so beside its button until the next press", async () => {
  start({ settings: settings({ port: 8430 }), refuse: { "POST /api/engine/restart": { status: 409, detail: REFUSED } } }, "#/settings");
  await page.press("Restart the engine");
  await until(() => waiting()?.querySelector('[role="alert"]')?.textContent === REFUSED, "the refusal");
  await Bun.sleep(200);
  expect(waiting()!.textContent).toContain(REFUSED);
  expect(notice()).not.toContain(REFUSED);
  server.state.slow["POST /api/engine/restart"] = 300;
  await page.press("Restart the engine");
  expect(waiting()!.textContent).not.toContain(REFUSED);
});

for (const [when, delay] of [["before", 700], ["after", 0]] as const) {
  test(`a restart seen to have happened ${when} its late answer leaves no error in Settings`, async () => {
    start({
      settings: settings({ port: 8430 }),
      slow: { "POST /api/engine/restart": delay },
      refuse: { "POST /api/engine/restart": { status: 409, detail: REFUSED } },
    }, "#/settings", 5000);
    await page.press("Restart the engine");
    if (!delay) await page.shows(REFUSED);
    server.state.active = server.state.settings;
    await until(() => !waiting(), "the restart to be seen");
    await Bun.sleep(1000);
    server.state.settings = settings({ port: 8500 });
    await until(waiting, "a new change that waits");
    expect(page.text()).not.toContain(REFUSED);
  });
}

const OTHER = "Out of memory.";
const beside = () => waiting()?.querySelector('[role="alert"]')?.textContent ?? "";
const waitingRestart = () => settings({ port: 8430 });
const refused = { "POST /api/engine/restart": { status: 409, detail: REFUSED } };

test("a refusal is given to Settings although the same answer shows the engine stopped", async () => {
  start({ settings: waitingRestart(), refuse: { ...refused } }, "#/settings", 5000);
  await until(() => page.button("Restart the engine"), "the button");
  server.state.engine = stopped();
  await page.press("Restart the engine");
  await page.shows("The engine is stopped. Gone.");
  await until(() => beside() === REFUSED, "the refusal beside the button");
});

for (const [when, delay] of [["before", 700], ["after", 0]] as const) {
  test(`a stop reason that arrives ${when} the refusal wins over it`, async () => {
    start({ engine: stopped(), slow: { "POST /api/engine/restart": delay }, refuse: { ...refused } }, "#/models", 5000);
    await page.press("Start the engine again");
    if (!delay) await page.shows(REFUSED);
    server.state.engine = engine({ state: "stopped", reason: OTHER });
    await page.shows(OTHER);
    await Bun.sleep(1000);
    expect(notice()).toContain(OTHER);
    expect(notice()).not.toContain(REFUSED);
  });
}

test("a refusal in Settings with the engine stopped is said once, beside the button", async () => {
  start({ engine: stopped(), settings: waitingRestart(), refuse: { ...refused } }, "#/settings", 5000);
  await page.press("Restart the engine");
  await until(() => beside() === REFUSED, "the refusal");
  await Bun.sleep(200);
  expect(announced()).not.toContain(REFUSED);
  expect(page.text().split(REFUSED).length - 1).toBe(1);
  expect(notice()).toContain("The engine is stopped. Gone.");
});

test("a restart on its way from the notice cannot be pressed again in Settings", async () => {
  start({ engine: stopped(), settings: waitingRestart(), slow: { "POST /api/engine/restart": 700 } }, "#/settings", 5000);
  await until(() => page.button("Restart the engine"), "the button");
  await page.press("Start the engine again");
  expect(page.button("Restart the engine")!.disabled).toBe(true);
});

const LOST = "The connection to Serve was lost, so it is not known whether the engine is restarting.";

test("a lost connection does not stay as the notice's word once Serve answers", async () => {
  start({ engine: stopped(), drop: "POST /api/engine/restart" }, "#/models", 30_000);
  await page.press("Start the engine again");
  while (page.button("Start the engine again")!.disabled) await Bun.sleep(100);
  await Bun.sleep(200);
  expect(notice()).toContain("The engine is stopped. Gone.");
  expect(notice()).not.toContain("is not answering");
}, 20_000);

test("a lost connection is told beside the Settings button in words that stay true", async () => {
  start({ settings: waitingRestart(), drop: "POST /api/engine/restart" }, "#/settings", 30_000);
  await page.press("Restart the engine");
  while (page.button("Restart the engine")!.disabled) await Bun.sleep(100);
  await until(() => beside() === LOST, "what became of the call");
}, 20_000);
