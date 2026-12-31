// Copyright (c) 2026 Torviello.
// Memory is written in 1,024-based amounts, as the computer is sold; what is
// downloaded or kept on disk stays decimal; a device is named in plain words.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { engine, model, points, serve, type State, type TestServer } from "../server";

const SOLD = 25_769_803_776;
let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State>, hash: string) => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

const foot = (label: string) =>
  [...page.target.querySelectorAll("dt")].find((t) => t.textContent === label)?.nextElementSibling?.textContent;

test("the computer's and the engine's memory read as the computer is sold, a file's size does not", async () => {
  start({ computerMemory: SOLD, engine: engine({ memory_bytes: SOLD }), models: [model({ state: "ready", size_bytes: SOLD, memory_bytes: SOLD })] }, "#/models");
  await page.shows("of 24 GB");
  expect(foot("Memory")).toBe("24 GB");
  expect(page.text()).toContain("Memory when loaded24 GB");
  expect(page.text()).toContain("Download26 GB");
});

test("a warning compares memory in the same amounts", async () => {
  start({ computerMemory: SOLD, availableMemory: SOLD / 4, models: [model({ state: "ready", memory_bytes: SOLD / 2 })] }, "#/models");
  await page.shows("This model needs 12 GB of memory and about 6 GB is left.");
});

test("the memory chart is in the same amounts", async () => {
  start({ models: [model({ state: "loaded" })], points: points([1, 2]).map((p) => ({ ...p, memory_bytes: SOLD })) }, "#/activity");
  await until(() => page.text().includes("24,576 MB"), "the chart's readings");
});

for (const [given, words] of [["cpu", "Processor"], ["coreml", "Neural Engine"], ["metal", "Graphics processor"], ["vulkan", "Graphics processor"], ["npu9", "npu9"]] as const) {
  test(`the device ${given} is named "${words}"`, async () => {
    start({ engine: engine({ device: given }) }, "#/models");
    await until(() => foot("Runs on"), "the footer");
    expect(foot("Runs on")).toBe(words);
  });
}

const MB = 1024 ** 2;
const bar = () => page.target.querySelector(".tv-memory")!;
const barWords = () => bar().textContent!.replace(/\s+/g, " ");
const drawn = () => [...bar().querySelectorAll<HTMLElement>("[data-part]")].map((p) => [p.dataset.part!, parseFloat(p.style.flexBasis)] as const);
const two = () => [
  model({ id: "a", name: "Alpha", state: "loaded", memory_bytes: 57 * MB }),
  model({ id: "b", name: "Beta", state: "loaded", memory_bytes: 216 * MB }),
];

test("models measured larger than the engine uses now are drawn inside its one total", async () => {
  start({ computerMemory: SOLD, models: two(), engine: engine({ memory_bytes: 252 * MB }) }, "#/models");
  await page.shows("252 MB of 24 GB used by Torviello");
  expect(foot("Memory")).toBe("252 MB");
  expect(barWords()).toContain("Alpha 57 MB when loaded");
  expect(barWords()).toContain("Beta 216 MB when loaded");
  expect(barWords()).not.toContain("Engine");
  expect(barWords()).not.toContain("not known");
  const parts = drawn();
  expect(parts.map(([name]) => name)).toEqual(["Alpha", "Beta"]);
  expect(parts[0]![1] / parts[1]![1]).toBeCloseTo(57 / 216, 3);
  // the bar stands for a stated share of the computer's memory
  const shown = Number(barWords().match(/The bar shows ([\d.]+) MB/)![1]);
  expect((parts[0]![1] + parts[1]![1]) / 100 * shown).toBeCloseTo(252, -1);
});

test("where the engine uses more than its models, the rest is its own", async () => {
  start({ computerMemory: SOLD, models: two(), engine: engine({ memory_bytes: 400 * MB }) }, "#/models");
  await page.shows("400 MB of 24 GB used by Torviello");
  expect(barWords()).toContain("Engine 127 MB");
  expect(barWords()).toContain("Alpha 57 MB when loaded");
});

test("a total that is not known is said once", async () => {
  start({ computerMemory: SOLD, models: two(), engine: engine({ memory_bytes: null }) }, "#/models");
  await page.shows("Alpha 57 MB when loaded");
  expect(barWords().split("not known").length - 1).toBe(1);
  expect(barWords()).toContain("What Torviello uses is not known. This computer has 24 GB.");
  expect(bar().querySelector("[role=img]")!.getAttribute("aria-label")).not.toContain("..");
});

test("a model whose size was never measured shares the rest with the engine", async () => {
  const own = model({ id: "c", name: "Mine", source: "user", state: "loaded", memory_bytes: null });
  start({ computerMemory: SOLD, models: [...two(), own], engine: engine({ memory_bytes: 400 * MB }) }, "#/models");
  await page.shows("400 MB of 24 GB used by Torviello");
  expect(barWords()).toContain("Engine and the rest 127 MB");
  expect(barWords()).toContain("Mine not measured");
});
