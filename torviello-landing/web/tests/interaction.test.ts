// Copyright (c) 2026 Torviello.
// Interaction QA category — mounts the real app in a happy-dom DOM and
// exercises behavior the server-render suite cannot reach (F-01, F-08).
// Prerequisite: run with the client compiler via
//   SVELTE_COMPILE_MODE=client bun test tests/interaction.test.ts
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { expect, test } from "bun:test";

GlobalRegistrator.register();

// The bare "svelte" specifier resolves to the server runtime under Bun's
// default export conditions, so the client API comes in by file path.
// @ts-expect-error - deep runtime entry without bundled declarations
import { flushSync, mount, unmount } from "../node_modules/svelte/src/index-client.js";

import App from "../src/App.svelte";

test("the composed app mounts with landmarks and anchors in place", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  expect(document.querySelector('nav[aria-label="Main"]')).toBeTruthy();
  expect(document.querySelectorAll("h1")).toHaveLength(1);
  expect(document.getElementById("product")).toBeTruthy();
  expect(document.getElementById("license")).toBeTruthy();
  expect(document.getElementById("community")).toBeTruthy();

  unmount(app);
  target.remove();
});

test("choosing a request stage selects it, and arrow, Home and End keys move the choice (LP3-03)", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const buttons = [...document.querySelectorAll<HTMLButtonElement>(".tv-path__select")];
  const pressed = () => buttons.map((b) => b.getAttribute("aria-pressed"));
  expect(pressed()).toEqual(["true", "false", "false", "false"]);
  buttons[2]!.click();
  flushSync();
  expect(pressed()).toEqual(["false", "false", "true", "false"]);
  const key = (k: string, at: number) => {
    buttons[at]!.dispatchEvent(new KeyboardEvent("keydown", { key: k, bubbles: true, cancelable: true }));
    flushSync();
  };
  key("ArrowRight", 2);
  expect(pressed()[3]).toBe("true");
  expect(document.activeElement).toBe(buttons[3]!);
  key("Home", 3);
  expect(pressed()[0]).toBe("true");
  key("End", 0);
  expect(pressed()[3]).toBe("true");

  unmount(app);
  target.remove();
});

test("the install tabs show one platform at a time (LP3-11)", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const hidden = () => ["macos", "linux", "windows"].map((id) => document.getElementById(`view-panel-${id}`)!.hidden);
  expect(hidden()).toEqual([false, true, true]);
  document.getElementById("view-tab-linux")!.click();
  flushSync();
  expect(hidden()).toEqual([true, false, true]);

  unmount(app);
  target.remove();
});

test("the engine drawing loads after mount with its controls, without a 2D context (LP3-04, LP3-05)", async () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  for (let i = 0; i < 100 && !document.querySelector(".tv-engine canvas"); i += 1) {
    await new Promise((resolve) => setTimeout(resolve, 10));
    flushSync();
  }
  const toggle = document.querySelector<HTMLButtonElement>(".tv-engine__toggle")!;
  expect(document.querySelector('.tv-engine input[type="range"]')).toBeTruthy();
  const before = toggle.textContent?.trim();
  toggle.click();
  flushSync();
  expect(toggle.textContent?.trim()).not.toBe(before);

  unmount(app);
  target.remove();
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

test("the redesigned page mounts the sticky nav, hero, proof, and bands in place", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  // LP-01: one nav at template level in a sticky wrapper; no nested hero nav.
  const navs = document.querySelectorAll('nav[aria-label="Main"]');
  expect(navs).toHaveLength(1);
  expect(navs[0]!.closest(".tv-topnav")).toBeTruthy();
  expect(document.querySelector(".tv-hero")?.querySelector('nav[aria-label="Main"]')).toBeNull();

  // LP3-01: the sections all mount.
  expect(document.querySelector(".tv-hero")).toBeTruthy();
  expect(document.querySelector(".tv-ledger")).toBeTruthy();
  expect(document.querySelector(".tv-proof")).toBeTruthy();
  expect(document.querySelector(".tv-terminal-band")).toBeTruthy();
  expect(document.querySelector(".tv-license")).toBeTruthy();
  expect(document.querySelector('aside[aria-label="Brand identity"]')).toBeNull();
  expect(document.querySelectorAll("h1")).toHaveLength(1);

  unmount(app);
  target.remove();
});

test("the hero renders the request path and the pending proof band", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const hero = document.querySelector(".tv-hero")!;
  expect(hero.querySelector(".tv-path__signal")?.getAttribute("aria-hidden")).toBe("true");
  expect(hero.querySelectorAll(".tv-path__stage")).toHaveLength(4);
  expect(hero.textContent).not.toContain("Documented engine session");

  // The verified transcript lives in the session band.
  const session = document.querySelector(".tv-session")!;
  expect(session.textContent).toContain("Documented engine session");
  expect(session.textContent).toContain('"event":"startup"');

  const slots = document.querySelectorAll(".tv-proof__value[data-pending]");
  expect(slots).toHaveLength(3);
  for (const slot of slots) expect(slot.textContent).not.toMatch(/\d/);
  expect(document.querySelector(".tv-proof")?.textContent).toContain(
    "No performance number is claimed until the first benchmark run publishes",
  );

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

test("the footer has no ghost wordmark and the copy chip is present", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  expect(document.querySelector(".tv-footer__mega")).toBeNull();
  expect(document.querySelector('button[aria-label="Copy install command"]')).toBeTruthy();

  unmount(app);
  target.remove();
});

test("the download band keeps its real macOS session and copy chip", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target });

  const band = document.querySelector(".tv-terminal-band")!;
  expect(band.querySelector("h2")?.textContent).toContain("Download. Unpack. Serve.");
  expect(band.textContent).toContain("macOS, Apple silicon");
  expect(band.textContent).not.toContain("pip install");

  unmount(app);
  target.remove();
});
