// Copyright (c) 2026 Torviello.
// Interaction QA category — mounts the real app in a happy-dom DOM and
// exercises behavior the server-render suite cannot reach (F-01, F-08).
// Prerequisite: run with the client compiler via
//   SVELTE_COMPILE_MODE=client bun test tests/interaction.test.ts
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { expect, test } from "bun:test";

if (!("document" in globalThis)) GlobalRegistrator.register();

// The bare "svelte" specifier resolves to the server runtime under Bun's
// default export conditions, so the client API comes in by file path.
// @ts-expect-error - deep runtime entry without bundled declarations
import { flushSync, mount, unmount } from "../node_modules/svelte/src/index-client.js";

// @ts-expect-error - deep runtime entry without bundled declarations
import { proxy } from "../node_modules/svelte/src/internal/client/index.js";

import TaskVisual from "@torviello/design/src/ui/molecules/TaskVisual.svelte";
import App from "../src/App.svelte";
import { parseReleases } from "../src/content/releases";
import { serveCopy } from "../src/content/serve";
import LandingPage from "../src/pages/LandingPage.svelte";
import { withServeRelease } from "./fixtures/serve-release";

test("the composed app mounts with landmarks and anchors in place", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  expect(document.querySelector('nav[aria-label="Main"]')).toBeTruthy();
  expect(document.querySelectorAll("h1")).toHaveLength(1);
  expect(document.getElementById("product")).toBeTruthy();
  expect(document.getElementById("commercial")).toBeTruthy();
  expect(document.getElementById("community")).toBeTruthy();

  unmount(app);
  target.remove();
});

const open = () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });
  return () => {
    unmount(app);
    target.remove();
  };
};

test("each tab set shows one panel and moves with the arrow keys (TD-04)", () => {
  const close = open();
  const panel = (id: string) => document.getElementById(`view-panel-${id}`)!;
  expect(panel("classify").hidden).toBe(false);
  document.getElementById("view-tab-detect")!.click();
  flushSync();
  expect([panel("classify").hidden, panel("detect").hidden]).toEqual([true, false]);
  document.getElementById("view-tab-detect")!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true, cancelable: true }));
  flushSync();
  expect(panel("stt").hidden).toBe(false);
  document.getElementById("view-tab-torchscript")!.click();
  document.getElementById("view-tab-ready")!.click();
  flushSync();
  expect([panel("onnx").hidden, panel("torchscript").hidden]).toEqual([true, false]);
  expect(panel("ready").textContent).toContain("HTTP 503");
  close();
});

test("the engine drawing loads after mount and assembles, without a 2D context (TD-02)", async () => {
  const close = open();
  for (let i = 0; i < 100 && !document.querySelector(".tv-engine canvas"); i += 1) {
    await new Promise((resolve) => setTimeout(resolve, 10));
    flushSync();
  }
  const toggle = document.querySelector<HTMLButtonElement>(".tv-engine__toggle")!;
  expect(toggle.textContent?.trim()).toBe("Assemble");
  toggle.click();
  flushSync();
  expect(toggle.textContent?.trim()).toBe("Separate layers");
  expect(toggle.getAttribute("aria-pressed")).toBe("true");
  close();
});

test("the mobile menu button toggles aria-expanded and the list state", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const menu = document.querySelector<HTMLButtonElement>(".tv-navbar__menu")!;
  const nav = document.getElementById("tv-navbar-links")!;
  expect(menu.getAttribute("aria-expanded")).toBe("false");
  expect(menu.getAttribute("aria-controls")).toBe("tv-navbar-links");
  expect(nav.getAttribute("data-menu")).toBe("closed");

  menu.click();
  flushSync();
  expect(menu.getAttribute("aria-expanded")).toBe("true");
  expect(nav.getAttribute("data-menu")).toBe("open");

  menu.click();
  flushSync();
  expect(menu.getAttribute("aria-expanded")).toBe("false");
  expect(nav.getAttribute("data-menu")).toBe("closed");

  unmount(app);
  target.remove();
});

test("Escape closes the open mobile menu and returns focus to its button; a link click closes it too", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const menu = document.querySelector<HTMLButtonElement>(".tv-navbar__menu")!;
  const nav = document.getElementById("tv-navbar-links")!;
  menu.click();
  flushSync();
  expect(nav.getAttribute("data-menu")).toBe("open");
  nav.querySelector<HTMLAnchorElement>("a")!.focus();
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  flushSync();
  expect(nav.getAttribute("data-menu")).toBe("closed");
  expect(menu.getAttribute("aria-expanded")).toBe("false");
  expect(document.activeElement).toBe(menu);

  menu.click();
  flushSync();
  nav.querySelector<HTMLAnchorElement>("a")!.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  flushSync();
  expect(nav.getAttribute("data-menu")).toBe("closed");

  unmount(app);
  target.remove();
});

test("a picture waits for the reader, morphs once, and morphs again for another task (TD-09)", async () => {
  const real = { observer: globalThis.IntersectionObserver, media: globalThis.matchMedia };
  let see: () => void = () => {};
  globalThis.IntersectionObserver = class {
    constructor(callback: (entries: { isIntersecting: boolean }[]) => void) { see = () => callback([{ isIntersecting: true }]); }
    observe() {}
    disconnect() {}
  } as unknown as typeof IntersectionObserver;
  const reduced = { matches: false };
  globalThis.matchMedia = (() => reduced) as unknown as typeof matchMedia;
  const target = document.createElement("div");
  const props = proxy({ task: "classify" });
  const app = mount(TaskVisual, { target, props });
  flushSync();
  const part = (name: string) => target.querySelector(`[data-part="${name}"]`);
  const settled = async (name: string) => {
    for (let i = 0; i < 300 && !part(name); i += 1) await new Promise((resolve) => setTimeout(resolve, 10));
    flushSync();
  };
  expect(part("ranks")).toBeNull();
  see();
  flushSync();
  expect(target.querySelectorAll('[data-part="morph"] path')).toHaveLength(4);
  await settled("ranks");
  expect(part("morph")).toBeNull();
  props.task = "stt";
  flushSync();
  expect(target.querySelectorAll('[data-part="morph"] path')).toHaveLength(19);
  await settled("text");
  expect(part("morph")).toBeNull();
  reduced.matches = true;
  props.task = "detect";
  flushSync();
  expect(part("morph")).toBeNull();
  expect(part("boxes")).toBeTruthy();
  unmount(app);
  globalThis.IntersectionObserver = real.observer;
  globalThis.matchMedia = real.media;
});

test("the install command shown and copied is the one of the chosen system (TD-10)", async () => {
  const copied: string[] = [];
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text: string) => void copied.push(text) } });
  const target = document.createElement("div");
  document.body.appendChild(target);
  const page = mount(LandingPage, { target, props: { releases: parseReleases(withServeRelease()) } });
  const panel = (id: string) => document.getElementById(`view-panel-${id}`)!;
  document.getElementById("view-tab-windows")!.click();
  flushSync();
  expect([panel("macos").hidden, panel("windows").hidden]).toEqual([true, false]);
  document.querySelector<HTMLButtonElement>('[aria-label="Copy install command"]')!.click();
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(copied).toEqual([serveCopy.systems[2].command]);
  unmount(page);
  target.remove();
});
