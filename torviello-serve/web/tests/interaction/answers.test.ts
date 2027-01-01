// Copyright (c) 2026 Torviello.
// Answers that fail or come late, and a Serve that was started again.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}) => {
  server = serve({ models: [model({ state: "loaded" })], ...state });
  page = open(server.url);
};
afterEach(() => {
  page.close();
  server.stop();
});

const calls = () => server.sent("POST /engine/classify").length;
const bars = () => [...page.target.querySelectorAll('.tv-strip [role="option"]')].map((b) => b.getAttribute("aria-label")!);
const busy = () => {
  server.state.refuse["POST /engine/classify"] = { status: 503, detail: "Busy." };
};

test("a failed answer can be tried again", async () => {
  start();
  busy();
  await page.choose(jpeg());
  await page.shows("Busy.");
  await page.press("Try again");
  await page.shows("tabby cat");
  expect(calls()).toBe(2);
});

test("a failed answer is asked again after the model is loaded again", async () => {
  start();
  busy();
  await page.choose(jpeg());
  await page.shows("Busy.");
  server.set("mobilenet", { state: "ready" });
  await page.press("Load");
  await until(() => server.sent("POST /engine/models/mobilenet/load").length, "the load");
  server.set("mobilenet", { state: "loaded" });
  await page.shows("tabby cat");
  expect(calls()).toBe(2);
});

test("a failed answer is asked again after the engine comes back", async () => {
  start();
  busy();
  await page.choose(jpeg());
  await page.shows("Busy.");
  server.state.engine = engine({ state: "restarting" });
  await page.shows("starting again");
  server.state.engine = engine();
  await page.shows("tabby cat");
  expect(calls()).toBe(2);
});

test("an answer that comes after the next photo is kept under its own photo", async () => {
  start({ slow: { "POST /engine/classify": 800 } });
  await page.choose(jpeg("first.jpg"));
  await until(() => calls() === 1, "the first call");
  server.state.slow = {};
  await page.choose(jpeg("second.jpg"));
  await until(() => calls() === 2 && page.results().length, "the second answer");
  await until(() => bars().filter((b) => b.includes("from this page")).length === 2, "both bars");
  const list = page.target.querySelector<HTMLElement>(".tv-strip__bars")!;
  const press = (key: string) => list.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
  await Bun.sleep(900);
  // the second answered first, so the first is the newest bar
  press("End");
  press("Enter");
  await until(() => page.target.querySelector("img")?.alt === "first.jpg", "the first photo again");
  expect(page.text()).not.toContain("cannot be opened");
});

test("a Serve that was started again is noticed, however many requests it has had", async () => {
  server = serve({ models: [model({ state: "loaded" })] });
  server.note("mobilenet", "classification", { ms: 11 });
  server.note("mobilenet", "classification", { ms: 12 });
  page = open(server.url);
  await until(() => bars().length === 2, "two bars");
  server.state.requests = [];
  server.state.startedAt += 60_000;
  for (const ms of [21, 22, 23]) server.note("mobilenet", "classification", { ms });
  await until(() => bars().some((b) => b.includes("23 ms")), "the new requests");
  await until(() => bars().length === 3, "only the new ones");
  expect(bars().map((b) => b.split(", ")[1])).toEqual(["21 ms", "22 ms", "23 ms"]);
});
