// Copyright (c) 2026 Torviello.
// What each model runs on, in its details and in the footer, and why a loaded
// one is not on the Neural Engine although that is switched on.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import type { Model } from "../../src/api";
import { detector, engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State>, hash = "#/models") => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const loaded = (over: Partial<Model> = {}) => model({ state: "loaded", ...over });
const details = (screen = "Models") => page.target.querySelector<HTMLElement>(`[aria-label="${screen}"].tv-screen .tv-screen__details`);
/** The figure beside a name in a list of them, or undefined where there is none. */
const row = (within: Element | null | undefined, name: string) =>
  [...(within?.querySelectorAll("dl div") ?? [])].find((r) => r.querySelector("dt")!.textContent === name)?.querySelector("dd")!.textContent!.trim();
const foot = () => row(page.target.querySelector(".engine"), "Runs on");

const DIFFERED = "The Neural Engine is on, but this model runs on the processor: its answers there differed too much, or it cannot run there.";
const DETECTORS = "The Neural Engine is used only by models that name what is in a photo.";

for (const [screen, hash] of [["Models", "#/models/mobilenet"], ["Playground", "#/playground"]] as const) {
  test(`${screen}: the details of a loaded model say what it runs on`, async () => {
    start({ models: [loaded({ runs_on: "coreml" })] }, hash);
    await until(() => row(details(screen), "Runs on") === "Neural Engine", "the model's device");
    expect(page.text()).not.toContain(DIFFERED);

    server.set("mobilenet", { runs_on: "cpu" });
    await until(() => row(details(screen), "Runs on") === "Processor", "the processor");
    await until(() => details(screen)!.textContent!.includes(DIFFERED), "why not the Neural Engine");

    server.set("mobilenet", { state: "ready", runs_on: null });
    await until(() => row(details(screen), "Runs on") === undefined, "no device for a model that is not loaded");
    expect(page.text()).not.toContain(DIFFERED);
  });

  test(`${screen}: a detector's details say which models use the Neural Engine`, async () => {
    start({ models: [detector({ state: "loaded", runs_on: "cpu" })] }, hash.replace("mobilenet", "dfine"));
    await until(() => details(screen)?.textContent!.includes(DETECTORS), "the detector's sentence");
    expect(row(details(screen), "Runs on")).toBe("Processor");
    expect(page.text()).not.toContain(DIFFERED);
  });
}

test("with the Neural Engine off nothing explains the processor", async () => {
  start({ engine: engine({ device: "cpu" }), models: [loaded({ runs_on: "cpu" })] });
  await until(() => row(details(), "Runs on") === "Processor", "the model's device");
  expect(page.text()).not.toContain("The Neural Engine");
});

test("the footer is made from what the loaded models run on", async () => {
  start({ engine: engine({ device: "coreml" }), models: [loaded({ runs_on: "cpu" }), detector({ state: "ready", runs_on: null })] });
  await until(() => foot() === "Processor", "one kind");
  server.set("dfine", { state: "loaded", runs_on: "coreml" });
  await until(() => foot() === "Neural Engine and processor", "both kinds");
  server.set("mobilenet", { runs_on: "coreml" });
  await until(() => foot() === "Neural Engine", "one kind again");
  server.set("mobilenet", { state: "ready", runs_on: null });
  server.set("dfine", { state: "ready", runs_on: null });
  server.state.engine = engine({ device: "cpu" });
  await until(() => foot() === "Processor", "what a new model would run on");
});

test("an answer without the field is read as not known", async () => {
  const older = loaded();
  delete older.runs_on;
  start({ engine: engine({ device: "coreml" }), models: [older] });
  await until(() => details()?.querySelector("h2")?.textContent === older.name, "the model");
  expect(row(details(), "Runs on")).toBeUndefined();
  expect(foot()).toBe("Neural Engine");
  expect(page.text()).not.toContain("The Neural Engine is");
});

test("a catalog speed is said to be the processor's", async () => {
  start({ models: [loaded({ runs_on: "coreml" })] });
  await until(() => row(details(), "Speed on the processor") === "4 ms", "the speed");
  expect(row(details(), "Speed")).toBeUndefined();
});

test("the setting says that a model may stay on the processor", async () => {
  start({}, "#/settings");
  await page.shows("A model may still stay on the processor.");
});
