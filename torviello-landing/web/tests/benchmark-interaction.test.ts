// Copyright (c) 2026 Torviello.
// LP-17 interaction: the view tabs switch panels by mouse and keyboard and keep
// ARIA state in step. Run with SVELTE_COMPILE_MODE=client (test:interaction).
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { expect, test } from "bun:test";

if (!("document" in globalThis)) GlobalRegistrator.register();

// @ts-expect-error - deep runtime entry without bundled declarations
import { flushSync, mount, unmount } from "../node_modules/svelte/src/index-client.js";

import BenchmarkPage from "../src/pages/BenchmarkPage.svelte";
import { parseReport } from "../src/content/benchmark-report";
import fixture from "./fixtures/benchmark-results.fixture.json";

function open() {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(BenchmarkPage, { target, props: { report: parseReport(structuredClone(fixture)), sha256: "00" } });
  return { target, app };
}

const tab = (id: string) => document.getElementById(`view-tab-${id}`) as HTMLButtonElement;
const panel = (id: string) => document.getElementById(`view-panel-${id}`) as HTMLElement;

test("clicking Technical shows the technical panel and updates ARIA", () => {
  const { target, app } = open();
  expect(panel("technical").hidden).toBe(true);
  tab("technical").click();
  flushSync();
  expect(panel("plain").hidden).toBe(true);
  expect(panel("technical").hidden).toBe(false);
  expect(tab("technical").getAttribute("aria-selected")).toBe("true");
  expect(tab("plain").getAttribute("tabindex")).toBe("-1");
  unmount(app);
  target.remove();
});

test("arrow keys move between tabs and focus follows", () => {
  const { target, app } = open();
  tab("plain").dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
  flushSync();
  expect(tab("technical").getAttribute("aria-selected")).toBe("true");
  expect(document.activeElement).toBe(tab("technical"));
  tab("technical").dispatchEvent(new KeyboardEvent("keydown", { key: "Home", bubbles: true }));
  flushSync();
  expect(tab("plain").getAttribute("aria-selected")).toBe("true");
  unmount(app);
  target.remove();
});

// LP-17 story deck mechanics.
const count = () => document.querySelector(".tv-deck-nav__count")!.textContent;
const key = (k: string, init: KeyboardEventInit = {}) =>
  document.querySelector(".tv-deck")!.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true, ...init }));

test("the deck starts at 1 / 12 and arrow keys move slide to slide with focus on the heading", () => {
  const { target, app } = open();
  expect(count()).toBe("1 / 12");
  key("ArrowRight");
  flushSync();
  expect(count()).toBe("2 / 12");
  expect(document.activeElement?.id).toBe("slide-race-title");
  key("ArrowDown");
  flushSync();
  expect(count()).toBe("3 / 12");
  key("PageUp");
  flushSync();
  expect(count()).toBe("2 / 12");
  key("ArrowLeft");
  flushSync();
  expect(count()).toBe("1 / 12");
  unmount(app);
  target.remove();
});

test("Home and End jump to the ends and the ends do not hijack the key", () => {
  const { target, app } = open();
  key("End");
  flushSync();
  expect(count()).toBe("12 / 12");
  const beyond = new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true });
  document.querySelector(".tv-deck")!.dispatchEvent(beyond);
  expect(beyond.defaultPrevented).toBe(false);
  key("Home");
  flushSync();
  expect(count()).toBe("1 / 12");
  const before = new KeyboardEvent("keydown", { key: "ArrowLeft", bubbles: true, cancelable: true });
  document.querySelector(".tv-deck")!.dispatchEvent(before);
  expect(before.defaultPrevented).toBe(false);
  unmount(app);
  target.remove();
});

test("modified keys and unrelated keys are left alone", () => {
  const { target, app } = open();
  const alt = new KeyboardEvent("keydown", { key: "ArrowRight", altKey: true, bubbles: true, cancelable: true });
  document.querySelector(".tv-deck")!.dispatchEvent(alt);
  const other = new KeyboardEvent("keydown", { key: "a", bubbles: true, cancelable: true });
  document.querySelector(".tv-deck")!.dispatchEvent(other);
  flushSync();
  expect(alt.defaultPrevented).toBe(false);
  expect(other.defaultPrevented).toBe(false);
  expect(count()).toBe("1 / 12");
  unmount(app);
  target.remove();
});

test("the Next button and a dot navigate and mark the current step", () => {
  const { target, app } = open();
  (document.querySelectorAll(".tv-deck-nav__btn")[1] as HTMLElement).click();
  flushSync();
  expect(count()).toBe("2 / 12");
  (document.querySelectorAll(".tv-deck-nav__dot")[4] as HTMLElement).click();
  flushSync();
  expect(count()).toBe("5 / 12");
  expect(document.querySelectorAll('.tv-deck-nav__dot[aria-current="step"]')).toHaveLength(1);
  expect(document.querySelector(".tv-deck-nav__live")!.textContent).toContain("Slide 5 of 12");
  unmount(app);
  target.remove();
});

test("'See the proof' switches to the technical view", () => {
  const { target, app } = open();
  (document.querySelector("#slide-proof button") as HTMLElement).click();
  flushSync();
  expect(panel("technical").hidden).toBe(false);
  expect(panel("plain").hidden).toBe(true);
  expect(tab("technical").getAttribute("aria-selected")).toBe("true");
  unmount(app);
  target.remove();
});
