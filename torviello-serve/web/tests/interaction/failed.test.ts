// Copyright (c) 2026 Torviello.
// What can be done with a model that failed depends on what failed: a download
// is made again, a load is tried again, a damaged file is replaced. A person's
// own model has nowhere to be downloaded from.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { model, serve, type State, type TestServer } from "../server";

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

const WHY = "Sentence of Serve.";
const failed = (failure: "download" | "load" | "file", source: "catalog" | "user" = "catalog") =>
  model({ state: "failed", error: WHY, failure, source });
const details = () => page.target.querySelector<HTMLElement>('[aria-label="Models"].tv-screen .tv-screen__details')!;
const button = (name: string) => [...(details()?.querySelectorAll("button") ?? [])].find((b) => b.textContent!.trim() === name);
const offered = () => ["Load", "Delete", "Download again"].filter((name) => button(name));

for (const [kind, source, buttons] of [
  ["download", "catalog", ["Download again"]],
  ["load", "catalog", ["Load", "Delete"]],
  ["load", "user", ["Load", "Delete"]],
  ["file", "catalog", ["Delete", "Download again"]],
  ["file", "user", ["Delete"]],
] as const) {
  test(`a ${source} model with a failed ${kind} offers ${buttons.join(" and ")}`, async () => {
    start({ models: [failed(kind, source)] }, "#/models/mobilenet");
    await page.shows(WHY);
    expect(offered()).toEqual([...buttons]);
  });
}

test("a damaged file is deleted before it is downloaded again, or nothing would be fetched", async () => {
  start({ models: [failed("file")] }, "#/models/mobilenet");
  await page.shows(WHY);
  button("Download again")!.click();
  await until(() => server.sent("POST /engine/models/mobilenet/download").length === 1, "the download");
  const calls = server.requests.map((r) => `${r.method} ${r.path}`).filter((c) => c.startsWith("DELETE") || c.endsWith("/download"));
  expect(calls).toEqual(["DELETE /engine/api/v1/models/mobilenet", "POST /engine/models/mobilenet/download"]);
});

test("a model that failed to load is on this computer: the Playground lists it and loads it", async () => {
  start({ models: [failed("load")] }, "#/playground");
  await page.shows("Not loaded");
  expect(page.text()).not.toContain("Try your first model");
  page.press("Load", page.target.querySelector('[aria-label="Playground"]')!);
  await until(() => server.sent("POST /engine/models/mobilenet/load").length === 1, "the load");
});

test("at the loaded limit the page says what to do, never the engine's words", async () => {
  start({ models: [model({ state: "ready" })] }, "#/models/mobilenet");
  await until(() => !!button("Load"), "the button");
  server.state.refuse["POST /engine/models/mobilenet/load"] = {
    status: 409, detail: "model capacity exceeded",
    body: JSON.stringify({ title: "Conflict", status: 409, code: "model.capacity_exceeded", detail: "model capacity exceeded" }),
  };
  button("Load")!.click();
  await page.shows("as many models as the limit allows are loaded already. Unload one, then load it.");
  expect(page.text()).not.toContain("capacity exceeded");
});

test("a model of one's own says how large its file is, not what to download", async () => {
  start({ models: [model({ state: "ready", source: "user" })] }, "#/models/mobilenet");
  await until(() => !!button("Load"), "the details");
  const names = [...details().querySelectorAll("dt")].map((d) => d.textContent);
  expect(names).toContain("File size");
  expect(names).not.toContain("Download");
});

test("the Playground says why the model could not be loaded, and does not offer to download what is here", async () => {
  start({ models: [failed("load")] }, "#/playground");
  await page.shows(WHY);
  page.target.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]')!.click();
  await until(() => page.target.querySelector('[role="menuitemradio"]'), "the menu");
  const item = page.target.querySelector('[role="menuitemradio"]')!.textContent!;
  expect(item).toContain("Failed to load");
  expect(item).not.toContain("to download");
});

for (const [code, words, sentence] of [
  ["model.backend_unavailable", "model backend unavailable", "The engine could not run this model."],
  ["model.digest_mismatch", "model digest mismatch", "its file has changed since it was saved."],
  ["model.not_ready", "model asset is not ready", "its file is missing or not whole."],
] as const) {
  test(`a load refused with "${words}" is said in a sentence`, async () => {
    start({ models: [model({ state: "ready" })] }, "#/models/mobilenet");
    await until(() => !!button("Load"), "the button");
    server.state.refuse["POST /engine/models/mobilenet/load"] = { status: 503, detail: words, body: JSON.stringify({ title: "x", status: 503, code, detail: words }) };
    button("Load")!.click();
    await page.shows(sentence);
    expect(page.text()).not.toContain(words);
  });
}

test("a person's own model with a damaged file is not said to be downloadable", async () => {
  const own = model({ id: "own", name: "Own cups", state: "failed", error: WHY, failure: "file", source: "user" });
  start({ models: [model({ state: "loaded" }), own] }, "#/playground");
  const menu = await until(() => page.target.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]'), "the model menu");
  menu.click();
  await until(() => page.target.querySelector('[role="menuitemradio"]'), "the menu");
  const item = [...page.target.querySelectorAll('[role="menuitemradio"]')].find((b) => b.textContent!.includes("Own cups"))!.textContent!;
  expect(item).toContain("File missing or damaged");
  expect(item).not.toContain("to download");
});
