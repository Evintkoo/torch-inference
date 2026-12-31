// Copyright (c) 2026 Torviello.
// T-DSN-1, in a DOM: the parts of the local app's frame. Run with the client
// compiler: SVELTE_COMPILE_MODE=client bun test tests/app-frame-interaction.test.ts
import { keepFocus } from "@torviello/design/src/lib/keep-focus";
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { expect, test } from "bun:test";

if (!("document" in globalThis)) GlobalRegistrator.register();

// @ts-expect-error - deep runtime entry without bundled declarations
import { flushSync, mount, unmount } from "../node_modules/svelte/src/index-client.js";
// @ts-expect-error - deep runtime entry without bundled declarations
import { proxy } from "../node_modules/svelte/src/internal/client/index.js";

import Button from "@torviello/design/src/ui/atoms/Button.svelte";
import ConfirmDialog from "@torviello/design/src/ui/molecules/ConfirmDialog.svelte";
import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
import LineChart from "@torviello/design/src/ui/molecules/LineChart.svelte";
import LogList from "@torviello/design/src/ui/molecules/LogList.svelte";
import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
import SwitchField from "@torviello/design/src/ui/molecules/SwitchField.svelte";
import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";
import ShareMeter from "@torviello/design/src/ui/molecules/ShareMeter.svelte";
import AppFrame from "@torviello/design/src/layout/AppFrame.svelte";
import MemoryBar from "@torviello/design/src/ui/molecules/MemoryBar.svelte";
import MenuButton from "@torviello/design/src/ui/molecules/MenuButton.svelte";
import RequestStrip from "@torviello/design/src/ui/molecules/RequestStrip.svelte";
import SearchDialog from "@torviello/design/src/ui/molecules/SearchDialog.svelte";

function show(component: unknown, props: Record<string, unknown>) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(component, { target, props });
  flushSync();
  const all = <E extends Element = HTMLElement>(selector: string) => [...target.querySelectorAll<E>(selector)];
  const words = (e: Element) => e.textContent!.replace(/\s+/g, " ").trim();
  const press = (on: EventTarget, key: string, init: KeyboardEventInit = {}) => {
    on.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init }));
    flushSync();
  };
  const click = (e: HTMLElement) => {
    e.click();
    flushSync();
  };
  const close = () => {
    unmount(app);
    target.remove();
  };
  return { target, all, words, press, click, close };
}

const screens = (n: number) => ["playground", "models", "activity", "logs", "api", "settings"].slice(0, n)
  .map((id, i) => ({ id, label: id[0]!.toUpperCase() + id.slice(1), href: `#/${id}`, current: i === 0 }));

test("a removed text field hands the focus to its area, never to a button", async () => {
  const root = document.createElement("div");
  root.innerHTML = '<div data-region tabindex="-1"><input type="text"><span data-next><button>Add</button></span></div>';
  document.body.appendChild(root);
  const keeper = keepFocus(root);
  root.querySelector("input")!.focus();
  root.querySelector("input")!.remove();
  await Bun.sleep(10);
  expect(document.activeElement).toBe(root.firstElementChild);
  // and it stays there when the page changes again
  root.firstElementChild!.appendChild(document.createElement("p"));
  await Bun.sleep(10);
  expect(document.activeElement).toBe(root.firstElementChild);
  keeper.destroy();
  root.remove();
});

async function keeping(html: string, body: (root: HTMLElement, one: (selector: string) => HTMLElement) => Promise<void>) {
  const root = document.createElement("div");
  root.innerHTML = html;
  document.body.appendChild(root);
  const keeper = keepFocus(root);
  await body(root, (selector) => root.querySelector<HTMLElement>(selector)!);
  keeper.destroy();
  root.remove();
}

test("a control that goes away hands the focus to what says what happened, never to an action", async () => {
  await keeping(
    '<div data-region tabindex="-1"><h2>Model</h2><button id="load">Load</button><button data-next>Delete</button><a href="#x">away</a></div>',
    async (_, one) => {
      one("#load").focus();
      one("#load").remove();
      await Bun.sleep(10);
      expect(document.activeElement).toBe(one("h2"));
    },
  );
  await keeping(
    '<div data-region tabindex="-1"><h2>Model</h2><button id="get">Download</button><p data-next tabindex="-1" hidden>Downloading</p><button>Cancel</button></div>',
    async (_, one) => {
      one("#get").focus();
      one("p").hidden = false;
      one("#get").remove();
      await Bun.sleep(10);
      expect(document.activeElement).toBe(one("p"));
    },
  );
  await keeping('<div data-region tabindex="-1"><button id="go">Go</button><input type="text"></div>', async (_, one) => {
    one("#go").focus();
    one("#go").remove();
    await Bun.sleep(10);
    expect(document.activeElement).toBe(one("[data-region]"));
  });
});

test("closing a panel returns the focus to the control that opened it", async () => {
  await keeping('<div data-region tabindex="-1"><button>Load</button><span data-opens="add"><button id="open">Add your own</button></span><div id="side"></div></div>', async (_, one) => {
    one("#open").focus();
    one("#side").innerHTML = '<section data-panel data-region tabindex="-1"><h2>Add</h2><span data-close="add"><button>Close</button></span></section>';
    await Bun.sleep(10);
    one("[data-close=add] button").focus();
    one("#side").innerHTML = "<h2>Model</h2><button>Load</button>";
    await Bun.sleep(10);
    expect(document.activeElement).toBe(one("#open"));
  });
});

test("UI-9: up to five screens are links; more leave four and put the rest under More", () => {
  const two = show(AppFrame, { name: "Serve", screens: screens(2) });
  expect(two.all("nav a").map(two.words)).toEqual(["Playground", "Models"]);
  expect(two.all("nav [aria-current='page']").map(two.words)).toEqual(["Playground"]);
  expect(two.all("nav button")).toHaveLength(0);
  two.close();

  const six = show(AppFrame, { name: "Serve", screens: screens(6) });
  // the rail lists all six; the narrow bar hides the last two behind More
  expect(six.all("nav a")).toHaveLength(6);
  expect(six.all("nav [data-extra]").map(six.words)).toEqual(["Api", "Settings"]);
  const more = six.all("nav button").find((b) => six.words(b) === "More")!;
  expect(more.getAttribute("aria-expanded")).toBe("false");
  six.click(more);
  expect(more.getAttribute("aria-expanded")).toBe("true");
  six.close();
});

test("a menu button opens a menu, moves with arrows, picks, and closes with Escape", () => {
  const got: string[] = [];
  const items = [{ id: "a", label: "Alpha", checked: true }, { id: "b", label: "Beta", note: "15 MB" }];
  const menu = show(MenuButton, { name: "Model", text: "Alpha", items, onpick: (id: string) => got.push(id) });
  const button = menu.all("button")[0]!;
  expect([button.getAttribute("aria-haspopup"), button.getAttribute("aria-expanded")]).toEqual(["menu", "false"]);
  expect(menu.all("[role='menu']")).toHaveLength(0);
  menu.click(button);
  const rows = menu.all("[role='menuitemradio']");
  expect(rows.map((r) => r.getAttribute("aria-checked"))).toEqual(["true", "false"]);
  expect(document.activeElement).toBe(rows[0]!);
  menu.press(rows[0]!, "ArrowDown");
  expect(document.activeElement).toBe(rows[1]!);
  menu.press(rows[1]!, "Escape");
  expect(menu.all("[role='menu']")).toHaveLength(0);
  expect(document.activeElement).toBe(button);
  menu.click(button);
  menu.click(menu.all("[role='menuitemradio']")[1]!);
  expect(got).toEqual(["b"]);
  menu.close();
});

const items = (ran: string[]) => [
  { id: "p", label: "Playground", group: "Screens", run: () => ran.push("p") },
  { id: "m", label: "MobileNetV4", group: "Models", keywords: "classify", run: () => ran.push("m") },
  { id: "a", label: "Add a photo", group: "Actions", keywords: "upload image", run: () => ran.push("a") },
];

test("UI-24, UI-25: the search is a combobox that keeps focus, groups, and finds other names", () => {
  const ran: string[] = [];
  const search = show(SearchDialog, { open: true, items: items(ran) });
  const field = search.all<HTMLInputElement>("[role='combobox']")[0]!;
  const options = () => search.all("[role='option']");
  const active = () => document.getElementById(field.getAttribute("aria-activedescendant")!)!;
  expect(search.all("[role='group']").map((g) => search.words(document.getElementById(g.getAttribute("aria-labelledby")!)!)))
    .toEqual(["Screens", "Models", "Actions"]);
  expect(search.words(active())).toContain("Playground");
  search.press(field, "ArrowDown");
  expect(search.words(active())).toContain("MobileNetV4");
  search.press(field, "ArrowUp");
  search.press(field, "ArrowUp");
  expect(search.words(active())).toContain("Add a photo");

  const type = (value: string) => {
    field.value = value;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
  };
  type("upload");
  expect(options().map(search.words)).toEqual(["Add a photo"]);
  type("zzz");
  expect(options()).toHaveLength(0);
  expect(search.words(search.target)).toContain("Nothing matches");
  type("classify");
  search.press(field, "Enter");
  expect(ran).toEqual(["m"]);
  search.close();
});

const bar = (id: string, over: Record<string, unknown> = {}) =>
  ({ id, name: `Model ${id}`, ms: 10, error: null, own: false, openable: false, ...over });

test("UI-7: the strip is one Tab stop; arrows move, Enter opens only what can be opened", () => {
  const opened: string[] = [];
  const requests = [bar("1", { own: true, openable: true }), bar("2", { error: "Not a picture.", ms: 3 }), bar("3", { ms: null })];
  const strip = show(RequestStrip, { requests, onopen: (id: string) => opened.push(id) });
  const list = strip.all("[role='listbox']")[0]!;
  const bars = strip.all("[role='option']");
  expect(bars).toHaveLength(3);
  expect(list.getAttribute("tabindex")).toBe("0");
  expect(strip.all("[role='option'][tabindex]")).toHaveLength(0);
  expect(bars.map((b) => b.getAttribute("aria-label"))).toEqual([
    "Model 1, 10 ms, from this page", "Model 2, failed: Not a picture.", "Model 3, time not known",
  ]);
  expect(bars.map((b) => [b.hasAttribute("data-own"), b.hasAttribute("data-failed")]))
    .toEqual([[true, false], [false, true], [false, false]]);
  const active = () => document.getElementById(list.getAttribute("aria-activedescendant")!)!;
  list.focus();
  flushSync();
  expect(active()).toBe(bars[2]!);
  strip.press(list, "Enter");
  expect(opened).toEqual([]);
  expect(strip.words(strip.target)).toContain("another program");
  strip.press(list, "ArrowLeft");
  strip.press(list, "ArrowLeft");
  expect(active()).toBe(bars[0]!);
  strip.press(list, "Enter");
  expect(opened).toEqual(["1"]);
  // UI-8: the box about a request closes with Escape
  expect(strip.all("[data-tip]")).toHaveLength(1);
  strip.press(list, "Escape");
  expect(strip.all("[data-tip]")).toHaveLength(0);
  strip.close();
});

test("UI-16: a paused strip keeps what it shows; continuing jumps to now", () => {
  const requests = proxy([bar("1")]);
  const strip = show(RequestStrip, { get requests() { return requests; }, onopen: () => {} });
  const button = () => strip.all("button").find((b) => /Pause|Continue/.test(b.textContent!))!;
  strip.click(button());
  requests.push(bar("2"));
  flushSync();
  expect(strip.all("[role='option']")).toHaveLength(1);
  expect(strip.words(button())).toBe("Continue");
  strip.click(button());
  expect(strip.all("[role='option']")).toHaveLength(2);
  strip.close();
});

test("an empty strip says what will be there", () => {
  const strip = show(RequestStrip, { requests: [], onopen: () => {} });
  expect(strip.words(strip.target)).toContain("No requests yet");
  strip.close();
});

const memory = (bytes: number | null, parts: Record<string, unknown>[]) =>
  show(MemoryBar, { total: bytes, parts, format: (n: number) => `${n / 1e6} MB` });
const part = (id: string, bytes: number | null, kind = "loaded") => ({ id, name: id, bytes, kind });
const widths = (bar: ReturnType<typeof memory>) => bar.all("[data-part]").map((p) => [p.dataset.part, p.style.flexBasis, p.dataset.kind]);

test("T-APP-6: the memory bar's parts are shares of its stated length", () => {
  const near = memory(1e9, [part("Engine", 200e6, "engine"), part("A", 300e6), part("B", 100e6, "add")]);
  expect(widths(near)).toEqual([["Engine", "20%", "engine"], ["A", "30%", "loaded"], ["B", "10%", "add"]]);
  expect(near.words(near.target)).toContain("B would add 100 MB");
  expect(near.words(near.target)).not.toContain("The bar shows");
  near.close();

  // 600 MB of 16,000 MB would not be readable, so the bar is a stated share
  const far = memory(16_000e6, [part("Engine", 500e6, "engine"), part("A", 100e6)]);
  expect(widths(far)).toEqual([["Engine", "50%", "engine"], ["A", "10%", "loaded"]]);
  expect(far.words(far.target)).toContain("The bar shows 1000 MB of your 16000 MB.");
  far.close();
});

test("T-APP-6: unknown memory is said and never drawn as nothing", () => {
  const nothing = memory(null, [part("Engine", null, "engine"), part("A", 300e6)]);
  expect(nothing.words(nothing.target)).toContain("This computer's memory: not known");
  expect(nothing.words(nothing.target)).toContain("Engine not known");
  expect(nothing.all("[data-part]")).toHaveLength(0);
  nothing.close();
  const one = memory(1e9, [part("Engine", null, "engine"), part("A", 300e6)]);
  expect(widths(one)).toEqual([["A", "30%", "loaded"]]);
  one.close();
});

test("T-APP-2: result rows and boxes tell which one is pointed at or focused", () => {
  const told: (number | null)[] = [];
  const shares = [{ name: "person", percent: 95, tone: "rival" }, { name: "person", percent: 88, tone: "rival" }];
  const meter = show(ShareMeter, { title: "2 objects found", limit: "9 ms", shares, marked: 1, onmark: (i: number | null) => told.push(i) });
  const rows = meter.all<HTMLButtonElement>("button");
  expect(rows).toHaveLength(2);
  expect(rows.map((r) => r.hasAttribute("data-marked"))).toEqual([false, true]);
  rows[0]!.dispatchEvent(new Event("pointerenter"));
  rows[0]!.dispatchEvent(new Event("pointerleave"));
  rows[1]!.focus();
  rows[1]!.blur();
  expect(told).toEqual([0, null, 1, null]);
  meter.close();

  const boxes = [{ x: 0, y: 0, width: 10, height: 10, label: "big" }, { x: 1, y: 1, width: 2, height: 2, label: "small" }];
  told.length = 0;
  const picture = show(PictureBoxes, { src: "blob:x", alt: "a", boxes, marked: 0, fit: true, onmark: (i: number | null) => told.push(i) });
  const image = picture.all<HTMLImageElement>("img")[0]!;
  Object.defineProperty(image, "naturalWidth", { value: 20 });
  Object.defineProperty(image, "naturalHeight", { value: 10 });
  image.dispatchEvent(new Event("load"));
  flushSync();
  const drawn = picture.all<HTMLButtonElement>("button");
  expect(drawn.map((b) => b.getAttribute("aria-label"))).toEqual(["big", "small"]);
  expect(drawn.map((b) => b.hasAttribute("data-marked"))).toEqual([true, false]);
  // the smaller box lies on top, so it can be pointed at inside a larger one
  expect(Number(drawn[1]!.style.zIndex)).toBeGreaterThan(Number(drawn[0]!.style.zIndex));
  drawn[1]!.focus();
  expect(told).toEqual([1]);
  picture.close();
});

test("a compact button has no arrow variant, and a selected table row is said", () => {
  const button = show(Button, { label: "Load", variant: "quiet", size: "compact" });
  expect(button.all("button")[0]!.className).toContain("tv-button--compact");
  button.close();
  const picked: unknown[] = [];
  const columns = [{ key: "name", label: "Model" }, { key: "size", label: "Size", minor: true }];
  const rows = [{ name: "a", size: 1 }, { name: "b", size: 2 }];
  const table = show(DataTable, { caption: "Models", columns, rows, rowKey: "name", empty: "", compact: true, selected: "b", onrow: (r: { name: string }) => picked.push(r.name) });
  const lines = table.all<HTMLTableRowElement>("tbody tr");
  expect(lines.map((l) => l.getAttribute("aria-selected"))).toEqual(["false", "true"]);
  table.click(lines[0]!);
  expect(picked).toEqual(["a"]);
  expect(table.all("[data-minor]")).toHaveLength(3);
  table.close();
});

test("a drop zone that takes several files passes all it accepts", () => {
  const got: string[][] = [];
  const drop = show(FileDrop, { label: "Files", hint: "", accept: ".onnx,.json", multiple: true, onfiles: (f: File[]) => got.push(f.map((x) => x.name)) });
  const input = drop.all<HTMLInputElement>("input")[0]!;
  expect(input.multiple).toBe(true);
  const files = ["m.onnx", "config.json", "cat.png"].map((n) => new File(["x"], n));
  Object.defineProperty(input, "files", { value: files, configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
  flushSync();
  expect(got).toEqual([["m.onnx", "config.json"]]);
  expect(drop.words(drop.target)).toContain("cat.png was not added. This file type is not accepted.");
  drop.close();
});

test("a log follows until scrolled up, and Copy takes what is chosen", () => {
  const lines = proxy([{ seq: 1, at: 0, level: "warn", event: "a", model: null, text: "one" }]);
  const log = show(LogList, { label: "Log", get lines() { return lines; }, empty: "Nothing." });
  const list = log.all("[role='listbox']")[0]!;
  expect(log.words(log.all("[data-level='warn']")[0]!)).toContain("warning a one");
  expect(log.words(log.target)).toContain("Following the newest line.");
  // a box 100 high holding 500, moved up from the end
  Object.defineProperties(list, { scrollHeight: { value: 500 }, clientHeight: { value: 100 }, scrollTop: { value: 400, writable: true, configurable: true } });
  list.dispatchEvent(new Event("scroll"));
  list.scrollTop = 100;
  list.dispatchEvent(new Event("scroll"));
  flushSync();
  expect(log.words(log.target)).toContain("Follow is off because you scrolled up.");
  lines.push({ seq: 2, at: 0, level: "info", event: "b", model: null, text: "two" });
  flushSync();
  expect(log.words(log.target)).toContain("1 newer below.");
  expect(list.scrollTop).toBe(100);
  log.press(list, "Home");
  expect(log.all("[aria-selected='true']").map((r) => r.dataset.seq)).toEqual(["1"]);
  log.close();
  const none = show(LogList, { label: "Log", lines: [], empty: "Nothing." });
  expect(none.words(none.target)).toContain("Nothing.");
  expect(none.all("[role='listbox']")).toHaveLength(0);
  none.close();
});

test("a question puts the safe answer first, and Escape gives it", () => {
  const got: string[] = [];
  const ask = show(ConfirmDialog, { open: true, title: "Leave?", text: "It is lost.", stay: "Stay", leave: "Leave", onstay: () => got.push("stay"), onleave: () => got.push("leave") });
  const dialog = ask.all<HTMLDialogElement>("dialog")[0]!;
  expect([dialog.open, dialog.getAttribute("role"), ask.words(document.activeElement!)]).toEqual([true, "alertdialog", "Stay"]);
  dialog.dispatchEvent(new Event("cancel", { cancelable: true }));
  expect(got).toEqual(["stay"]);
  ask.close();
});

test("a switch says its state in words, and its error", () => {
  const got: boolean[] = [];
  const one = show(SwitchField, { label: "Engine", checked: true, error: "Not here.", onchange: (on: boolean) => got.push(on) });
  const button = one.all("[role='switch']")[0]!;
  expect([button.getAttribute("aria-checked"), one.words(button)]).toEqual(["true", "On"]);
  expect(one.words(one.target)).toContain("Not here.");
  one.click(button);
  expect(got).toEqual([false]);
  one.close();
});

test("a chart may start at zero, and a compact choice keeps its label", () => {
  const points = [{ at: 0, value: 2 }, { at: 1000, value: 4 }];
  const chart = show(LineChart, { title: "Requests", unit: "", points, zero: true });
  expect(chart.all(".tv-chart__line")[0]!.getAttribute("d")).toBe("M0 50L100 0");
  chart.close();
  const select = show(SelectField, { id: "s", label: "Model", compact: true, options: ["a"], value: "a" });
  expect(select.words(select.all("label[for='s']")[0]!)).toBe("Model");
  select.close();
});

test("a chart that starts at zero still says the readings it was given", () => {
  const gaps = [{ at: 0, value: null }, { at: 1000, value: 12 }, { at: 2000, value: null }];
  const one = show(LineChart, { title: "Requests", unit: "", points: gaps, zero: true });
  expect(one.words(one.all(".tv-chart__summary")[0]!)).toEndWith(": 12.");
  one.close();
  const steady = show(LineChart, { title: "Memory", unit: "MB", points: [{ at: 0, value: 1200 }, { at: 1000, value: 1200 }], zero: true });
  expect(steady.words(steady.all(".tv-chart__summary")[0]!)).toContain("Lowest 1,200 MB, highest 1,200 MB");
  // the axis still starts at zero
  expect(steady.words(steady.all(".tv-chart__values")[0]!)).toContain("0 MB");
  steady.close();
});
