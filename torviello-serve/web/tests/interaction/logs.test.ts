// Copyright (c) 2026 Torviello.
// T-WEB-6 and the Logs screen: every line is only ever text, the filters, the
// limit of 5,000 lines and copying.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { line, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}) => {
  server = serve(state);
  page = open(server.url, "#/logs");
};
afterEach(() => {
  page.close();
  server.stop();
});

const rows = () => [...page.target.querySelectorAll<HTMLElement>('.tv-log [role="option"]')];
const copied: string[] = [];
Object.defineProperty(navigator, "clipboard", { value: { writeText: async (text: string) => void copied.push(text) }, configurable: true });
const choose = (id: string, value: string) => {
  const select = page.target.querySelector<HTMLSelectElement>(`#${id}`)!;
  for (const option of select.options) option.selected = option.value === value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
};

test("T-WEB-6: markup, escape codes, turned text and a very long line are only text", async () => {
  const long = "x".repeat(100_000);
  start({
    logs: [
      line(1, { text: '<script>window.hacked = 1</script><img src=x onerror="window.hacked = 1">', event: "<b>event</b>" }),
      line(2, { level: "error", text: "\u001b[2J\u001b[31mgone\r\n2026 info faked" }),
      line(3, { level: "warn", text: "file \u202egpj.exe", model: "<i>m</i>" }),
      line(4, { text: long }),
    ],
  });
  await until(() => rows().length === 4, "the lines");
  expect(page.target.querySelectorAll(".tv-log script, .tv-log img, .tv-log b, .tv-log i")).toHaveLength(0);
  expect((window as unknown as { hacked?: number }).hacked).toBeUndefined();
  expect(rows()[0]!.textContent).toContain('<script>window.hacked = 1</script><img src=x onerror="window.hacked = 1">');
  expect(rows()[0]!.textContent).toContain("<b>event</b>");
  expect(rows()[1]!.textContent).toContain("␛[2J␛[31mgone␍␊2026 info faked");
  expect(rows()[1]!.textContent).toContain("error");
  expect(rows()[2]!.textContent).toContain("file [U+202E]gpj.exe");
  expect(rows()[2]!.textContent).toContain("warning");
  expect(rows()[3]!.textContent!.length).toBeLessThan(2200);
  expect(rows()[3]!.textContent).toContain("98,000 more characters");

  rows()[3]!.click();
  await page.press("Copy line");
  await until(() => copied.length, "a copy");
  expect(copied.at(-1)).toEndWith(` info model_loaded mobilenet ${long}`);
  rows()[2]!.click();
  await page.press("Copy line");
  await until(() => copied.length === 2, "another copy");
  expect(copied.at(-1)).toBe("2026-12-30T02:26:43.000Z warning model_loaded <i>m</i> file [U+202E]gpj.exe".replace("2026-12-30T02:26:43.000Z", new Date(line(3).at).toISOString()));
  await page.press("Copy all shown");
  await until(() => page.text().includes("Copied 4 lines."), "all");
  expect(copied.at(-1)!.split("\n")).toHaveLength(4);
});

test("level and model filter what is asked, and new lines are added at the end", async () => {
  start({ models: [model({ state: "loaded" })], logs: [line(1, { level: "debug" }), line(2), line(3, { level: "error", model: null })] });
  await until(() => rows().length === 2, "info and worse");
  server.state.logs.push(line(4));
  await until(() => rows().length === 3 && rows()[2]!.textContent!.includes("line 4"), "the new line");
  expect(server.sent("GET /api/logs").at(-1)!.query).toContain("after=");
  choose("log-level", "debug");
  await until(() => rows().length === 4, "everything");
  choose("log-model", "mobilenet");
  await until(() => rows().length === 3, "one model");
  choose("log-level", "error");
  await page.shows("No line matches.");
});

test("the page holds the newest 5,000 lines", async () => {
  start({ logs: Array.from({ length: 6000 }, (_, i) => line(i + 1)) });
  await until(() => rows().length === 5000, "5,000 lines");
  expect(rows()[0]!.textContent).toContain("line 1001");
  server.state.logs.push(line(6001));
  await until(() => rows().at(-1)!.textContent!.includes("line 6001"), "the newest");
  expect(rows()).toHaveLength(5000);
}, 30_000);

test("no line yet says so, and an answer that cannot be read is said", async () => {
  server = serve();
  server.state.garbled["GET /api/logs"] = "<html>";
  page = open(server.url, "#/logs");
  await page.shows("Serve sent an answer this page cannot read.");
  delete server.state.garbled["GET /api/logs"];
  await page.shows("No line matches.");
});

test("a scroll that arrives after its list was replaced breaks nothing", async () => {
  start({ logs: [line(1), line(2)] });
  const thrown: string[] = [];
  const heard = (event: Event) => void thrown.push((event as ErrorEvent).message);
  window.addEventListener("error", heard);
  try {
    const old = await until(() => page.target.querySelector(".tv-log__lines"), "the list");
    server.state.logs = [];
    server.state.startedAt++;
    await until(() => !old.isConnected, "the list to go");
    old.dispatchEvent(new Event("scroll"));
    await Bun.sleep(20);
    expect(thrown).toEqual([]);
  } finally {
    window.removeEventListener("error", heard);
  }
});
