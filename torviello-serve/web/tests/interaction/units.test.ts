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
