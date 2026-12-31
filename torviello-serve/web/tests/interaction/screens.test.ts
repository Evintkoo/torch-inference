// Copyright (c) 2026 Torviello.
// What the four later screens share: the search finds them, the phone bar has
// them under More, and they say what they cannot show.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { engine, serve, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
afterEach(() => {
  page.close();
  server.stop();
});

test("the search finds the screens by their other names", async () => {
  server = serve();
  page = open(server.url);
  await page.shows("Try your first model");
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, cancelable: true }));
  const field = await until(() => document.querySelector<HTMLInputElement>('[role="combobox"]'), "the search");
  for (const [word, screen] of [["preferences", "Settings"], ["metrics", "Activity"], ["console", "Logs"], ["curl", "API"]]) {
    field.value = word!;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    await until(() => [...document.querySelectorAll('[role="option"]')].map((o) => o.textContent!.trim()).join() === screen, word!);
  }
});

test("the rail has six screens, and the phone bar puts API and Settings under More", async () => {
  server = serve();
  page = open(server.url);
  const links = [...page.target.querySelectorAll("nav a")].map((a) => a.textContent!.trim());
  expect(links).toEqual(["Playground", "Models", "Activity", "Logs", "API", "Settings"]);
  expect([...page.target.querySelectorAll("nav [data-extra]")].map((a) => a.textContent!.trim())).toEqual(["API", "Settings"]);
});

for (const [hash, label] of [["#/activity", "Activity"], ["#/logs", "Logs"], ["#/api", "API"], ["#/settings", "Settings"]] as const) {
  test(`${label}: an engine that is stopped gives its reason and a restart; Serve gone is said`, async () => {
    server = serve({ engine: engine({ state: "stopped", reason: "It crashed twice." }) });
    page = open(server.url, hash);
    await page.shows("The engine is stopped. It crashed twice.");
    expect(page.button("Start the engine again")).toBeDefined();
    expect(page.target.querySelector(`section[aria-label="${label}"]`)).not.toBeNull();
    server.stop();
    await page.shows("Torviello Serve is not answering.");
  });
}
