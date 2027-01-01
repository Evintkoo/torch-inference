// Copyright (c) 2026 Torviello.
// T-WEB-5 and the Activity screen: charts from a known series, the tables, one
// model or all, Pause, and what it says when there is nothing to show.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { detector, model, points, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}, hash = "#/activity") => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const charts = () => [...page.target.querySelectorAll(".tv-chart")];
const chart = (title: string) => charts().find((c) => c.querySelector("figcaption")!.textContent === title)!;
const summary = (title: string) => chart(title).querySelector(".tv-chart__summary")!.textContent!;
const table = (caption: string) => [...page.target.querySelectorAll("table")].find((t) => t.querySelector("caption")!.textContent === caption)!;
// the line that says a table is empty has no values
// a table that is still being fetched is not there yet
const rows = (caption: string) =>
  [...(table(caption)?.querySelectorAll("tbody tr") ?? [])]
    .map((r) => [...r.querySelectorAll(".tv-table__value")].map((c) => c.textContent!.trim()))
    .filter((values) => values.length);
const two = () => ({
  models: [model({ state: "loaded" }), detector({ state: "loaded" })],
  points: points([0, 4, null, 2]),
  perModel: [
    { id: "mobilenet", requests: 6, errors: 1, p50_ms: 12, p99_ms: 48 },
    { id: "dfine", requests: 0, errors: 0, p50_ms: null, p99_ms: null },
  ],
});

test("T-WEB-5: a known series is drawn from zero, with a gap and the same facts in words", async () => {
  start(two());
  await until(() => charts().length === 6, "the charts");
  expect(summary("Requests per second")).toContain("Lowest 0 req/s, highest 4 req/s, latest 2 req/s. Some readings are missing.");
  // 0 at the floor, 4 at the top, a gap, then 2 half way up
  expect(chart("Requests per second").querySelector(".tv-chart__line")!.getAttribute("d")).toBe("M0 100L33.33 0M100 50h0");
  expect(summary("Memory used by the engine")).toContain("latest 1,200 MB");
  // the page's own clock, and no "1 errors"
  expect([...chart("Errors").querySelectorAll(".tv-chart__times span")].map((s) => s.textContent)).toEqual([expect.stringMatching(/^\d\d:\d\d$/), expect.stringMatching(/^\d\d:\d\d$/)]);
  expect(summary("Errors")).not.toContain("errors,");
  expect(summary("Slowest 1% latency: 99 in 100 were faster")).toContain("highest 48 ms");
});

test("the table per model says what is not known, and a request shows its reason", async () => {
  start(two());
  server.note("mobilenet", "classification", { ms: null, error: "Not a picture." });
  server.note("dfine", "detection", { ms: 40 });
  await until(() => table("Latest requests") && rows("Latest requests").length === 2 && charts().length === 6, "the requests");
  expect(rows("Each model, in this hour")).toEqual([
    ["MobileNetV4 small", "6", "1", "12 ms", "48 ms"],
    ["D-FINE small", "0", "0", "not known", "not known"],
  ]);
  // the newest first
  expect(rows("Latest requests").map((r) => r.slice(1))).toEqual([
    ["D-FINE small", "40 ms", "Answered", "Another program"],
    ["MobileNetV4 small", "not known", "Failed: Not a picture.", "Another program"],
  ]);
});

test("one model keeps its address, asks for it alone and lists only its requests", async () => {
  start(two(), "#/activity/dfine");
  server.note("mobilenet", "classification");
  server.note("dfine", "detection");
  await until(() => charts().length === 6 && rows("Latest requests").length === 1, "one model");
  expect(server.sent("GET /api/activity").at(-1)!.query).toBe("?minutes=60&model=dfine");
  const select = page.target.querySelector<HTMLSelectElement>("#activity-model")!;
  expect(select.value).toBe("dfine");
  select.value = "";
  select.dispatchEvent(new Event("change", { bubbles: true }));
  window.dispatchEvent(new Event("hashchange"));
  await until(() => location.hash === "#/activity" && rows("Latest requests").length === 2, "all models");
  await until(() => server.sent("GET /api/activity").at(-1)!.query === "?minutes=60&model=", "a question for all");
});

test("Pause holds the charts, the list and the strip; Continue jumps to now", async () => {
  start(two());
  server.note("mobilenet", "classification");
  await until(() => charts().length === 6 && rows("Latest requests").length === 1, "the screen");
  await page.press("Pause");
  const bars = () => page.target.querySelectorAll(".tv-strip [role=option]").length;
  // the screen's button is the only one while this screen is on view
  expect(page.target.querySelector(".tv-strip__pause")).toBeNull();
  server.note("mobilenet", "classification");
  server.state.points = points([9, 9, 9, 9]);
  await Bun.sleep(150);
  expect([rows("Latest requests").length, bars()]).toEqual([1, 1]);
  expect(summary("Requests per second")).toContain("highest 4 req/s");
  await page.press("Continue", page.target.querySelector(".tv-screen__bar:has(#activity-model)")!);
  await until(() => rows("Latest requests").length === 2 && bars() === 2 && summary("Requests per second").includes("latest 9"), "now");
});

test("an hour with no request says how to make one", async () => {
  start({ points: points([0, 0]) });
  await page.shows("No requests in this hour. Send one from the Playground, or with a call from the API screen.");
  await page.shows("No requests to list.");
});

test("an answer that cannot be read is said, and the next one is shown", async () => {
  server = serve(two());
  server.state.garbled["GET /api/activity"] = '{"points": 3}';
  page = open(server.url, "#/activity");
  await page.shows("Serve sent an answer this page cannot read.");
  delete server.state.garbled["GET /api/activity"];
  await until(() => charts().length === 6 && !page.text().includes("cannot read"), "the next answer");
});

test("an answer that was on its way when Pause was pressed changes nothing", async () => {
  start(two());
  await until(() => charts().length === 6, "the screen");
  const asked = () => server.sent("GET /api/activity").length;
  server.state.slow["GET /api/activity"] = 200;
  const before = asked();
  await until(() => asked() > before, "a question on its way");
  await page.press("Pause", page.target.querySelector(".tv-screen__bar:has(#activity-model)")!);
  server.state.points = points([9, 9, 9, 9]);
  await Bun.sleep(400);
  expect(summary("Requests per second")).toContain("highest 4 req/s");
});

// Serve sends null for both when a request was refused before the engine read
// it: a picture over the limit, or a call that names no model.
test("a refused request without a model or an id is listed, in both lists", async () => {
  start(two());
  server.note("mobilenet", "classification");
  server.note("mobilenet", "classification", { request_id: null, model: null, error: "Payload Too Large" });
  // and a program may send one id twice
  server.note("dfine", "detection", { request_id: "twice", model: null, error: "no model" });
  server.note("dfine", "detection", { request_id: "twice" });
  await until(() => table("Latest requests") && rows("Latest requests").length === 4, "the requests");
  expect(rows("Latest requests").map((r) => r.slice(1, 4))).toEqual([
    ["D-FINE small", "9 ms", "Answered"],
    ["Model not known", "9 ms", "Failed: no model"],
    ["Model not known", "9 ms", "Failed: Payload Too Large"],
    ["MobileNetV4 small", "9 ms", "Answered"],
  ]);
  expect(page.target.querySelectorAll('[role="option"]')).toHaveLength(4);
  expect(page.text()).not.toContain("cannot read");
});
