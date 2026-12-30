// Copyright (c) 2026 Torviello.
// T-WEB-1, T-WEB-2: first start, classify and detect.
import { jpeg, open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { detector, engine, model, serve, type State, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
const start = (state: Partial<State> = {}, hash?: string) => {
  server = serve(state);
  page = open(server.url, hash);
};
afterEach(() => {
  page.close();
  server.stop();
});

test("T-WEB-1: with no model on disk, one model is offered with its size and licence", async () => {
  start({ models: [model(), detector()] });
  await page.shows("MobileNetV4 small");
  expect(page.text()).toContain("15 MB");
  expect(page.text()).toContain("Trained on ImageNet.");
  const link = page.target.querySelector<HTMLAnchorElement>('a[href^="https://www.apache.org"]')!;
  expect([link.textContent!.trim(), link.target, link.rel]).toEqual(["Apache-2.0", "_blank", "noopener noreferrer"]);
  expect(page.text()).not.toContain("D-FINE");
  expect(page.target.querySelectorAll('input[type="file"]')).toHaveLength(0);
});

test("first start: download, progress, cancel, download, then it loads and the Playground opens", async () => {
  start();
  await page.press("Download");
  await until(() => page.target.querySelector("progress"), "progress");
  server.set("mobilenet", { downloaded_bytes: 7_500_000 });
  await page.shows("7.5 MB of 15 MB");
  expect(page.target.querySelector("progress")!.value).toBe(7_500_000);
  await page.press("Cancel");
  await until(() => page.button("Download") && !page.target.querySelector("progress"), "the offer again");
  await page.press("Download");
  await until(() => page.target.querySelector("progress"), "progress");
  server.set("mobilenet", { state: "ready", downloaded_bytes: null });
  await until(() => server.sent("POST /engine/models/mobilenet/load").length, "a load");
  server.set("mobilenet", { state: "loaded" });
  await until(() => page.target.querySelector('input[type="file"]:not(:disabled)'), "the Playground");
  expect(location.hash).toStartWith("#/playground");
});

test("first start: a failed download says why and can be tried again", async () => {
  start({ models: [model({ state: "failed", error: "The file did not match." })] });
  await page.shows("The file did not match.");
  await page.press("Download again");
  await until(() => server.sent("POST /engine/models/mobilenet/download").length, "a download");
});

test("T-WEB-2: a chosen photo is sent byte for byte and shows labels, shares and time", async () => {
  start({ models: [model({ state: "loaded" })] });
  await page.choose(jpeg());
  await page.shows("tabby cat");
  expect(page.text()).toContain("82%");
  expect(page.text()).toContain("11.4%");
  expect(page.text()).toContain("9 ms");
  const [sent] = server.sent("POST /engine/classify");
  expect(sent!.form.images).toEqual({ name: "cat.jpg", bytes: new Uint8Array([0xff, 0xd8, 0xff, 0xd9]) });
  expect(page.target.querySelector("img")!.src).toStartWith("blob:");
  expect(page.text()).toContain(`curl -F 'images=@"cat.jpg"' -F model_id=mobilenet ${server.url}/engine/classify`);
});

test("a pasted photo is used like a chosen one", async () => {
  start({ models: [model({ state: "loaded" })] });
  await until(() => page.target.querySelector('input[type="file"]'), "the Playground");
  const event = new Event("paste", { bubbles: true, cancelable: true });
  Object.defineProperty(event, "clipboardData", { value: { files: [jpeg("image.png")] } });
  window.dispatchEvent(event);
  await page.shows("tabby cat");
  expect(page.text()).toContain("Save the sent picture");
});

test("a detection model draws boxes and lists what it found", async () => {
  start({ models: [detector({ state: "loaded" })] });
  await page.choose(jpeg());
  await page.shows("dog");
  expect(page.text()).toContain("91%");
  const image = page.target.querySelector("img")!;
  Object.defineProperty(image, "naturalWidth", { value: 20 });
  Object.defineProperty(image, "naturalHeight", { value: 20 });
  image.dispatchEvent(new Event("load"));
  const box = await until(() => page.target.querySelector<HTMLElement>(".tv-picture__box"), "a box");
  expect([box.style.left, box.style.width]).toEqual(["10%", "40%"]);
  server.state.detections = [];
  await page.choose(jpeg("empty.jpg"));
  await page.shows("Nothing was found");
});

test("choosing a model that is not loaded loads it and then reads the photo again", async () => {
  start({ models: [model({ state: "loaded" }), detector({ state: "ready" })] });
  await page.choose(jpeg());
  await page.shows("tabby cat");
  const select = page.target.querySelector("select")!;
  expect([...select.options].map((o) => o.textContent)).toEqual(["MobileNetV4 small (classify)", "D-FINE small (detect)"]);
  select.options[1]!.selected = true;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  await until(() => server.sent("POST /engine/models/dfine/load").length, "a load");
  await page.shows("Loading");
  server.set("dfine", { state: "loaded" });
  await page.shows("dog");
  expect(location.hash).toBe("#/playground/dfine");
});

test("a task with no model on disk offers the recommended one", async () => {
  start({ models: [model({ state: "loaded" }), detector()] });
  await page.shows("Find objects in a photo");
  expect(page.text()).toContain("D-FINE small");
  await page.press("Download");
  await until(() => server.sent("POST /engine/models/dfine/download").length, "a download");
});

test("the engine's refusal is shown as it came, and labels are text", async () => {
  start({ models: [model({ state: "loaded" })], predictions: [{ label: "<img src=x onerror=alert(1)>", score: 0.5 }] });
  server.state.refuse["POST /engine/classify"] = { status: 400, detail: "The picture could not be read." };
  await page.choose(jpeg());
  await page.shows("The picture could not be read.");
  await page.choose(jpeg("again.jpg"));
  await page.shows("<img src=x onerror=alert(1)>");
  expect(page.target.querySelectorAll("img")).toHaveLength(1);
});

test("a file that is no picture is refused plainly and nothing is sent", async () => {
  start({ models: [model({ state: "loaded" })] });
  await page.choose(new File(["ftypheic"], "a.heic", { type: "image/heic" }));
  await page.shows("This file is not a picture the app can read. Use a JPEG or PNG.");
  expect(server.sent("POST /engine/classify")).toHaveLength(0);
});

test("a stopped engine is said, what is shown stays, and it can be started again", async () => {
  start({ models: [model({ state: "loaded" })] });
  await page.choose(jpeg());
  await page.shows("tabby cat");
  server.state.engine = engine({ state: "stopped", reason: "It crashed twice.", device: null, memory_bytes: null });
  await page.shows("The engine is stopped. It crashed twice.");
  expect(page.text()).toContain("tabby cat");
  expect(page.target.querySelector<HTMLInputElement>('input[type="file"]')!.disabled).toBe(true);
  await page.press("Start the engine again");
  await page.shows("The engine is starting.");
});

test("a server that stops answering is said, and the page keeps what it has", async () => {
  start({ models: [model({ state: "loaded" })] });
  await page.choose(jpeg());
  await page.shows("tabby cat");
  server.stop();
  await page.shows("Torviello Serve is not answering.");
  expect(page.text()).toContain("tabby cat");
});
