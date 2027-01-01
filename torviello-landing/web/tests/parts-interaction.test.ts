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

import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";
import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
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
  const line = () => target.querySelector('[role="status"] > *');
  const input = () => target.querySelector("input")!;
  const pick = (...files: File[]) => {
    const input = target.querySelector("input")!;
    Object.defineProperty(input, "files", { value: files, configurable: true });
    input.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
  };
  return { got, zone, said, send, pick, line, input, close };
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

test("a state change rewrites the same element", () => {
  const props = proxy({ state: "busy", label: "Loading" });
  const { target, close } = show(StatusPill, props);
  const pill = target.querySelector("[data-state]")!;
  props.state = "ok";
  props.label = "Ready";
  flushSync();
  expect(target.querySelector("[data-state]")).toBe(pill);
  expect(pill.textContent!.trim()).toBe("Ready");
  expect(pill.getAttribute("data-state")).toBe("ok");
  close();
});

test("after a pick the input is emptied, so the same file can be picked again", () => {
  const drop = dropZone();
  const input = drop.input();
  const written: string[] = [];
  // a test cannot give a file input a real value, so watch what the part writes
  Object.defineProperty(input, "value", { get: () => "C:\\fakepath\\cat.png", set: (v: string) => written.push(v) });
  drop.pick(png());
  expect(written).toEqual([""]);
  drop.close();
});

test("the same refusal a second time is put into the live region anew", () => {
  const drop = dropZone();
  drop.pick(gif());
  const first = drop.line();
  drop.pick(gif());
  expect(drop.said()).toBe("cat.gif was not added. This file type is not accepted.");
  expect(drop.line()).not.toBe(first);
  drop.close();
});

test("of several dropped files the first is taken and the part says so", () => {
  const drop = dropZone();
  drop.send("drop", png(), gif());
  expect(drop.got).toEqual(["cat.png"]);
  expect(drop.said()).toBe("Only the first file, cat.png, is used.");
  drop.send("drop", gif(), png());
  expect(drop.got).toEqual(["cat.png"]);
  expect(drop.said()).toBe("cat.gif was not added. This file type is not accepted. Only the first file is used.");
  drop.send("drop", png());
  expect(drop.said()).toBe("");
  drop.close();
});

test("two text fields on one page keep their own labels and hints", () => {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const apps = ["First", "Second"].map((label) => mount(TextField, { target, props: { label, value: "", hint: `${label} hint` } }));
  flushSync();
  const inputs = [...target.querySelectorAll("input")];
  expect(new Set(inputs.map((input) => input.id)).size).toBe(2);
  for (const [i, input] of inputs.entries()) {
    const label = ["First", "Second"][i]!;
    expect(target.querySelector(`label[for="${input.id}"]`)!.textContent).toBe(label);
    expect(document.getElementById(input.getAttribute("aria-describedby")!)!.textContent).toBe(`${label} hint`);
  }
  apps.forEach((app) => unmount(app));
  target.remove();
});

test("rows with a repeated or missing key are all shown, also after an update", () => {
  const columns = [{ key: "name", label: "Model" }];
  const rows = [{ id: "a", name: "one" }, { id: "a", name: "two" }, { name: "three" }, { name: "four" }];
  const props = proxy({ caption: "Models", columns, rows, rowKey: "id", empty: "None" });
  const { target, close } = show(DataTable, props);
  const names = () => [...target.querySelectorAll("tbody .tv-table__value")].map((cell) => cell.textContent);
  expect(names()).toEqual(["one", "two", "three", "four"]);
  props.rows = [{ name: "five" }, ...rows];
  flushSync();
  expect(names()).toEqual(["five", "one", "two", "three", "four"]);
  close();
});

test("choosing in a select gives the value of the choice", () => {
  const chosen: string[] = [];
  const options = [{ value: "a", label: "First" }, { value: "b", label: "Second" }];
  const { target, close } = show(SelectField, { id: "s", label: "Model", options, value: "a", onchange: (v: string) => chosen.push(v) });
  const select = target.querySelector("select")!;
  select.options[1]!.selected = true;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  flushSync();
  expect(chosen).toEqual(["b"]);
  close();
});

test("boxes are placed in shares of the picture, whatever size it is shown at", () => {
  const boxes = [{ x: 100, y: 50, width: 200, height: 100, label: "<i>dog</i> 90%" }];
  const props = proxy({ src: "blob:one", alt: "photo", boxes });
  const { target, close } = show(PictureBoxes, props);
  const image = target.querySelector("img")!;
  expect(target.querySelector(".tv-picture__box")).toBeNull();
  Object.defineProperty(image, "naturalWidth", { value: 800, configurable: true });
  Object.defineProperty(image, "naturalHeight", { value: 400, configurable: true });
  image.dispatchEvent(new Event("load"));
  flushSync();
  const box = target.querySelector<HTMLElement>(".tv-picture__box")!;
  expect([box.style.left, box.style.top, box.style.width, box.style.height]).toEqual(["12.5%", "12.5%", "25%", "25%"]);
  const label = target.querySelector<HTMLElement>(".tv-picture__label")!;
  expect(label.textContent).toBe("<i>dog</i> 90%");
  expect(label.querySelector("i")).toBeNull();
  // another picture: the old boxes wait for the new size
  props.src = "blob:two";
  flushSync();
  expect(target.querySelector(".tv-picture__box")).toBeNull();
  close();
});
