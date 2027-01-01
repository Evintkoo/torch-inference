// Copyright (c) 2026 Torviello.
// T-WEB-4: the Models screen, the own-model form and polling.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { detector, engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}, hash = "#/models") => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const states = ["absent", "downloading", "ready", "loading", "loaded", "failed"] as const;
const all = () => states.map((state) => model({
  id: state, name: `Model ${state}`, state, downloaded_bytes: state === "downloading" ? 1_000_000 : null,
  error: state === "failed" ? "No space left." : null, recommended: false,
}));
const row = (name: string) =>
  until(() => [...page.target.querySelectorAll("tbody tr")].find((tr) => tr.textContent!.includes(name)), name);
const labels = (within: Element) => [...within.querySelectorAll("button")].map((b) => b.textContent!.trim());

const details = () => page.target.querySelector<HTMLElement>('[aria-label="Models"].tv-screen .tv-screen__details')!;
const actions = () => labels(details().querySelector(".actions")!);
/** Selects a model, as its link does. */
const select = async (id: string, name: string) => {
  page.go(`#/models/${id}`);
  await until(() => details().querySelector("h2")?.textContent === name, `${name} selected`);
};

test("T-WEB-4: each model offers only what its state allows", async () => {
  start({ models: all() });
  await row("Model absent");
  const seen: Record<string, string[]> = {};
  for (const state of states) {
    await select(state, `Model ${state}`);
    seen[state] = actions();
  }
  expect(seen).toEqual({
    absent: ["Download 15 MB"], downloading: ["Cancel"], ready: ["Load", "Delete"], loading: [],
    loaded: ["Try it", "Unload"], failed: ["Download again"],
  });
  // progress shows in the row as well as beside the list
  expect((await row("Model downloading")).querySelector("progress")!.value).toBe(1_000_000);
  expect((await row("Model failed")).textContent).toContain("Failed");
  await select("failed", "Model failed");
  expect(details().textContent).toContain("No space left.");
  expect(details().textContent).not.toContain("Download it again");
  expect((await row("Model absent")).textContent).toContain("90 MB");
  expect(page.text()).toContain("20 GB free");
});

test("an unknown size or licence is said, and a user's model is marked", async () => {
  start({ models: [model({ source: "user", licence: null, memory_bytes: null, size_bytes: 5, state: "ready" })] });
  expect((await row("MobileNetV4")).textContent).toContain("Yours");
  const said = details().textContent!;
  expect(said).toContain("not known");
  expect(said).not.toContain("0 MB");
});

test("rows are links with their own addresses, and pressing a row selects it", async () => {
  start({ models: [model({ state: "loaded" }), detector()] });
  const tr = await row("D-FINE");
  expect(tr.querySelector("a")!.getAttribute("href")).toBe("#/models/dfine");
  expect(details().querySelector("h2")!.textContent).toBe("MobileNetV4 small");
  tr.querySelector("td")!.click();
  await until(() => details().querySelector("h2")!.textContent === "D-FINE small", "D-FINE selected");
  expect(tr.getAttribute("aria-selected")).toBe("true");
  expect(location.hash).toBe("#/models/dfine");
});

test("a model that needs more memory than is left is warned about before loading", async () => {
  // plenty of memory in the computer, little of it free
  start({ models: [model({ state: "ready", memory_bytes: 3 * 1024 ** 3 })], availableMemory: 2.8 * 1024 ** 3 });
  await page.shows("This model needs 3 GB of memory and about 2.8 GB is left.");
});

test("load, unload and Try it", async () => {
  start({ models: [model({ state: "ready" })] });
  await page.press("Load");
  await until(() => server.sent("POST /engine/models/mobilenet/load").length, "a load");
  server.set("mobilenet", { state: "loaded" });
  await page.press("Unload");
  await until(() => server.sent("POST /engine/models/mobilenet/unload").length, "an unload");
  server.set("mobilenet", { state: "loaded" });
  await page.press("Try it");
  await until(() => location.hash === "#/playground/mobilenet", "the Playground");
});

test("UI-23: Delete asks once, names what is lost, and Keep it keeps", async () => {
  start({ models: [model({ state: "ready" })] });
  await page.press("Delete");
  await page.shows("Delete MobileNetV4 small? Its files (15 MB) are removed from this computer.");
  await until(() => document.activeElement!.textContent!.trim() === "Keep it", "focus on Keep it");
  await page.press("Keep it");
  await until(() => document.activeElement!.textContent!.trim() === "Delete", "focus back");
  expect(server.sent("DELETE /engine/api/v1/models/mobilenet")).toHaveLength(0);
  await page.press("Delete");
  await page.press("Delete MobileNetV4 small");
  await until(() => server.sent("DELETE /engine/api/v1/models/mobilenet").length, "a delete");
  await until(() => actions().includes("Download 15 MB"), "the model again");
});

test("a refused action says why beside the model", async () => {
  start({ models: [model({ state: "ready" })] });
  server.state.refuse["POST /engine/models/mobilenet/load"] = { status: 409, detail: "Unload another model first." };
  await page.press("Load");
  await until(() => details().querySelector('[role="alert"]')?.textContent!.includes("Unload another model first."), "why");
});

test("with the engine stopped nothing that needs it can be pressed", async () => {
  start({ engine: engine({ state: "stopped", reason: "Gone." }), models: all() });
  await page.shows("The engine is stopped. Gone.");
  await row("Model ready");
  for (const state of states.filter((s) => s !== "loading")) {
    await select(state, `Model ${state}`);
    const open = [...details().querySelectorAll<HTMLButtonElement>(".actions button")].filter((b) => !b.disabled);
    expect({ state, open: open.length }).toEqual({ state, open: 0 });
  }
});

test("the list is asked often while busy, and not at all while the page is hidden", async () => {
  start({ models: [model({ state: "downloading", downloaded_bytes: 0 })] });
  await until(() => server.sent("GET /api/models").length > 4, "quick polls");
  const hide = (hidden: boolean) => {
    Object.defineProperty(document, "hidden", { value: hidden, configurable: true });
    document.dispatchEvent(new Event("visibilitychange"));
  };
  hide(true);
  await Bun.sleep(50);
  const count = server.requests.length;
  await Bun.sleep(150);
  expect(server.requests.length).toBe(count);
  hide(false);
  await until(() => server.requests.length > count, "polls again");
});

test("the tabs are links with their own addresses", async () => {
  start({ models: [detector({ state: "loaded" })] });
  const links = () => [...page.target.querySelectorAll("nav a")].map((a) => [a.textContent!.trim(), a.getAttribute("href"), a.getAttribute("aria-current")]);
  await row("D-FINE");
  expect(links()).toEqual([
    ["Playground", "#/playground", null], ["Models", "#/models", "page"], ["Activity", "#/activity", null],
    ["Logs", "#/logs", null], ["API", "#/api", null], ["Settings", "#/settings", null],
  ]);
  page.go("#/playground");
  expect(links()[0]![2]).toBe("page");
});

test("a model named like the engine's own part does not break the memory bar", async () => {
  start({ models: [model({ id: "engine", name: "engine", state: "loaded" })] });
  await page.shows("1.2 GB of 16 GB used by Torviello");
  expect(page.target.querySelectorAll(".tv-memory__legend > span")).toHaveLength(2);
});

test("UI-13: nothing says it is waiting before 300 ms have passed", async () => {
  start({ slow: { "GET /api/status": 800, "GET /api/models": 800 } });
  await Bun.sleep(100);
  expect(page.text()).not.toContain("Connecting");
  expect(page.target.querySelector('[aria-label="Models"].tv-screen')!.textContent).not.toContain("Looking for models");
  await Bun.sleep(350);
  expect(page.text()).toContain("Connecting");
  expect(page.target.querySelector('[aria-label="Models"].tv-screen')!.textContent).toContain("Looking for models");
});
