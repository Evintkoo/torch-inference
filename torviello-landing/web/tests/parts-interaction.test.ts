// Copyright (c) 2026 Torviello.
// T-DSN-1, in a DOM: what the app parts do when used. Run with the client
// compiler: SVELTE_COMPILE_MODE=client bun test tests/parts-interaction.test.ts
import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { expect, test } from "bun:test";

if (!("document" in globalThis)) GlobalRegistrator.register();

// @ts-expect-error - deep runtime entry without bundled declarations
import { flushSync, mount, unmount } from "../node_modules/svelte/src/index-client.js";
// @ts-expect-error - deep runtime entry without bundled declarations
import { proxy } from "../node_modules/svelte/src/internal/client/index.js";

import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";
import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

function show(component: unknown, props: Record<string, unknown>) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = mount(component, { target, props });
  flushSync();
  const close = () => {
    unmount(app);
    target.remove();
  };
  return { target, close };
}

const png = () => new File(["x"], "cat.png", { type: "image/png" });
const gif = () => new File(["x"], "cat.gif", { type: "image/gif" });

function dropZone(disabled = false) {
  const got: string[] = [];
  const props = { label: "Photo", hint: "PNG", accept: "image/png", disabled, onfile: (f: File) => got.push(f.name) };
  const { target, close } = show(FileDrop, props);
  const zone = target.querySelector<HTMLElement>(".tv-drop__zone")!;
  const said = () => target.querySelector('[role="status"]')!.textContent!.trim();
  const send = (type: string, ...files: File[]) => {
    const event = new Event(type, { bubbles: true, cancelable: true });
    const dataTransfer = { types: ["Files"], files, dropEffect: "" };
    Object.defineProperty(event, "dataTransfer", { value: dataTransfer });
    zone.dispatchEvent(event);
    flushSync();
    return { stopped: event.defaultPrevented, effect: dataTransfer.dropEffect };
  };
  const pick = (...files: File[]) => {
    const input = target.querySelector("input")!;
    Object.defineProperty(input, "files", { value: files, configurable: true });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
  };
  return { got, zone, said, send, pick, close };
}

test("a picked or dropped file of an accepted type is passed on", () => {
  const drop = dropZone();
  drop.pick(png());
  expect(drop.send("dragover", png())).toEqual({ stopped: true, effect: "copy" });
  expect(drop.zone.dataset.over).toBe("true");
  expect(drop.send("drop", png()).stopped).toBe(true);
  expect(drop.zone.dataset.over).toBe("false");
  expect(drop.got).toEqual(["cat.png", "cat.png"]);
  expect(drop.said()).toBe("");
  drop.close();
});

test("another type is not passed on and the part says so, until a good file arrives", () => {
  const drop = dropZone();
  drop.send("drop", gif());
  expect(drop.said()).toBe("cat.gif was not added. This file type is not accepted.");
  drop.pick(gif());
  expect(drop.got).toEqual([]);
  drop.pick(png());
  expect(drop.said()).toBe("");
  expect(drop.got).toEqual(["cat.png"]);
  drop.close();
});

test("a disabled zone takes nothing and does not let the browser open the file", () => {
  const drop = dropZone(true);
  expect(drop.send("dragover", png())).toEqual({ stopped: true, effect: "none" });
  expect(drop.send("drop", png()).stopped).toBe(true);
  drop.pick(png());
  expect(drop.got).toEqual([]);
  drop.close();
});

test("typing reaches the bound value: text as text, a number field as a number", () => {
  for (const [type, typed, expected] of [["text", "cat", "cat"], ["number", "42", 42], ["number", "", null]] as const) {
    const props = proxy({ label: "Field", type, value: type === "text" ? "" : 1 });
    const { target, close } = show(TextField, props);
    const input = target.querySelector("input")!;
    input.value = typed;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    flushSync();
    expect(props.value).toBe(expected);
    close();
  }
});

test("a state change rewrites the same announced element", () => {
  const props = proxy({ state: "busy", label: "Loading" });
  const { target, close } = show(StatusPill, props);
  const region = target.querySelector('[role="status"]')!;
  props.state = "ok";
  props.label = "Ready";
  flushSync();
  expect(target.querySelector('[role="status"]')).toBe(region);
  expect(region.textContent!.trim()).toBe("Ready");
  expect(region.getAttribute("data-state")).toBe("ok");
  close();
});
