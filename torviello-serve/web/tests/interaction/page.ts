// Copyright (c) 2026 Torviello.
// Mounts the whole app in a DOM, talking to a real HTTP server.
import { GlobalRegistrator } from "@happy-dom/global-registrator";

// The DOM stands in for the page; the network and the file classes stay Bun's,
// so requests really leave and arrive.
const real = { fetch, FormData, File, Blob, Response, Request, Headers, AbortController, URL };
if (!("document" in globalThis)) {
  GlobalRegistrator.register();
  Object.assign(globalThis, real);
}

// @ts-expect-error - deep runtime entry without bundled declarations
const { flushSync, mount, unmount } = await import("../../node_modules/svelte/src/index-client.js");
const { default: App } = await import("../../src/App.svelte");

export async function until<T>(found: () => T, what = "the page"): Promise<NonNullable<T>> {
  for (let i = 0; i < 200; i++) {
    flushSync();
    const value = found();
    if (value) return value as NonNullable<T>;
    await Bun.sleep(10);
  }
  throw new Error(`timed out waiting for ${what}: ${document.body.textContent?.replace(/\s+/g, " ")}`);
}

/** `patience` is how long the page waits for an answer before it says so. */
export function open(base: string, hash = "#/playground", sample = "", patience?: number) {
  location.hash = hash;
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(App, { target, props: { base, sample, labels: { imagenet: `${base}/labels/imagenet-1k.txt`, coco: `${base}/labels/coco-80.txt` }, pace: { busy: 15, idle: 30 }, patience } });
  flushSync();

  const text = () => target.textContent!.replace(/\s+/g, " ");
  const shows = (words: string) => until(() => text().includes(words), JSON.stringify(words));
  const buttons = (within: Element = target) => [...within.querySelectorAll("button")];
  const button = (label: string, within: Element = target) => buttons(within).find((b) => b.textContent!.trim() === label || b.getAttribute("aria-label") === label);
  const press = async (label: string, within?: Element) => {
    const found = await until(() => {
      const b = button(label, within ?? target);
      return b && !b.disabled ? b : null;
    }, `button ${label}`);
    found.click();
    flushSync();
  };
  /** Puts files into the file input, as choosing them does. */
  const choose = async (file: File, input = () => target.querySelector<HTMLInputElement>("input[data-add]")) => {
    const found = await until(() => (input()?.disabled === false ? input() : null), "a file input");
    Object.defineProperty(found, "files", { value: [file], configurable: true });
    found.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
  };
  const go = (to: string) => {
    location.hash = to;
    window.dispatchEvent(new Event("hashchange"));
    flushSync();
  };
  const close = () => {
    unmount(app);
    target.remove();
  };
    /** The answer's rows, as name and figure. */
  const results = () => [...target.querySelectorAll(".tv-share__row")].map((r) => r.textContent!.replace(/\s+/g, " ").trim());
  const code = () => target.querySelector("pre")!.textContent!;
  /** Picks a model in the menu of the top bar. */
  const pick = async (name: string) => {
    (await until(() => target.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]'), "the model menu")).click();
    flushSync();
    [...target.querySelectorAll<HTMLButtonElement>('[role="menuitemradio"]')].find((b) => b.textContent!.includes(name))!.click();
    flushSync();
  };
  return { target, results, code, pick, text, shows, button, press, choose, go, close };
}

export const jpeg = (name = "cat.jpg") => new File([new Uint8Array([0xff, 0xd8, 0xff, 0xd9])], name, { type: "image/jpeg" });
