// Copyright (c) 2026 Torviello.
// T-WEB-3 and what only a real browser shows: turning, pixels, the policy,
// widths and the keyboard.
import { afterAll, beforeAll, expect } from "bun:test";
import type { Browser, Page } from "playwright-core";

import { jpegWith } from "../exif";
import { detector, model, serve, settings } from "../server";
import { addPhoto, build, launch, picture, sideways, watched, test } from "./built";

const SLOW = 120_000;
let built: Awaited<ReturnType<typeof build>>;
let browser: Browser;

beforeAll(async () => {
  built = await build();
  browser = await launch();
}, SLOW);

afterAll(async () => {
  await browser.close();
  built.remove();
}, SLOW);

/** Size and two pixels of a picture's stored pixels, with no turning. */
const look = (page: Page, source: number[] | null) =>
  page.evaluate(async (bytes) => {
    // given bytes, their stored pixels; otherwise the preview as it is drawn
    const bitmap = bytes ? await createImageBitmap(new Blob([new Uint8Array(bytes)]), { imageOrientation: "none" })
      : document.querySelector("img")!;
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = "naturalWidth" in bitmap ? [bitmap.naturalWidth, bitmap.naturalHeight] : [bitmap.width, bitmap.height];
    const draw = canvas.getContext("2d")!;
    draw.drawImage(bitmap, 0, 0);
    const colour = (x: number, y: number) => {
      const [r, , b] = draw.getImageData(x, y, 1, 1).data;
      return r! > 180 && b! < 80 ? "red" : b! > 180 && r! < 80 ? "blue" : "other";
    };
    return { width: canvas.width, height: canvas.height, top: colour(canvas.width / 2, 2), bottom: colour(canvas.width / 2, canvas.height - 3) };
  }, source);

async function send(files: { name: string; mimeType: string; make: (page: Page) => Promise<Uint8Array> }) {
  const server = serve({ models: [model({ state: "loaded" })] }, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  await page.goto(server.url);
  const bytes = await files.make(page);
  await addPhoto(page, files.name, bytes, files.mimeType);
  await page.locator(".tv-share__row").first().waitFor();
  const sent = server.sent("POST /engine/classify")[0]!.form.images as { name: string; bytes: Uint8Array };
  const done = async () => {
    await page.close();
    server.stop();
  };
  return { page, bytes, sent, wrong, done };
}

test("T-WEB-3: a turned photo is sent upright, and the preview shows the pixels sent", async () => {
  // stored 64x32 with "turn 90 degrees clockwise": upright it is 32x64, red on top
  const { page, sent, wrong, done } = await send({
    name: "phone.jpg", mimeType: "image/jpeg", make: async (page) => jpegWith(await picture(page, "image/jpeg"), 6),
  });
  const upright = { width: 32, height: 64, top: "red", bottom: "blue" };
  expect(await look(page, [...sent.bytes])).toEqual(upright);
  expect(await look(page, null)).toEqual(upright);
  expect(sent.name).toBe("phone-upright.jpg");
  const shown = await page.$eval("img", (img) => ({ width: img.naturalWidth, height: img.naturalHeight, turn: getComputedStyle(img).imageOrientation }));
  expect(shown).toEqual({ width: 32, height: 64, turn: "none" });
  await page.getByText("turned upright").waitFor();
  expect(wrong).toEqual([]);
  await done();
}, SLOW);

test("T-WEB-3: an upright photo is sent byte for byte", async () => {
  const { page, bytes, sent, wrong, done } = await send({
    name: "flat.jpg", mimeType: "image/jpeg", make: (page) => picture(page, "image/jpeg"),
  });
  expect(Buffer.from(sent.bytes).equals(Buffer.from(bytes))).toBe(true);
  expect(sent.name).toBe("flat.jpg");
  expect(await page.getByText("converted").count()).toBe(0);
  expect(wrong).toEqual([]);
  await done();
}, SLOW);

test("a format the engine cannot read is converted to PNG and said", async () => {
  const { page, sent, wrong, done } = await send({
    name: "web.webp", mimeType: "image/webp", make: (page) => picture(page, "image/webp"),
  });
  expect([...sent.bytes.subarray(0, 4)]).toEqual([0x89, 0x50, 0x4e, 0x47]);
  expect(sent.name).toBe("web-converted.png");
  await page.getByText("converted before sending").waitFor();
  expect(wrong).toEqual([]);
  await done();
}, SLOW);

test("no screen scrolls sideways, long names and a tall photo included", async () => {
  const long = "a-model-with-a-very-long-name-".repeat(5);
  const server = serve({
    models: [model({ state: "loaded", name: long }), detector({ state: "downloading", downloaded_bytes: 1, name: long + "2", error: long })],
    predictions: [{ label: long, score: 0.6 }],
  }, built.folder);
  for (const width of [1440, 1024, 390]) {
    const { page, wrong } = await watched(browser, server.url, width);
    const overflow = () => sideways(page);
    await page.goto(server.url);
    await addPhoto(page, `${long}.jpg`, await picture(page, "image/jpeg", 100, 1000));
    await page.locator(".tv-share__row").first().waitFor();
    expect({ width, overflow: await overflow() }).toEqual({ width, overflow: 0 });
    await page.goto(`${server.url}/#/models`);
    await page.getByRole("table").waitFor();
    await page.locator("tbody tr").nth(1).waitFor();
    expect({ width, overflow: await overflow() }).toEqual({ width, overflow: 0 });
    expect(wrong).toEqual([]);
    await page.close();
  }
  server.stop();
}, SLOW);

test("boxes stay on a tall photo at the size it is shown", async () => {
  const server = serve({
    models: [detector({ state: "loaded" })],
    detections: [{ class_id: 0, label: "dog", confidence: 0.9, box: { x: 25, y: 500, width: 50, height: 250 } }],
  }, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  await page.goto(server.url);
  await addPhoto(page, "tall.jpg", await picture(page, "image/jpeg", 100, 1000));
  await page.locator(".tv-picture__box").waitFor();
  const [image, box] = await Promise.all([page.locator("img").boundingBox(), page.locator(".tv-picture__box").boundingBox()]);
  // as large as the space allows, its proportions kept
  const stage = (await page.locator(".stage__picture").boundingBox())!;
  expect(image!.height).toBeCloseTo(stage.height, 0);
  expect(image!.width / image!.height).toBeCloseTo(0.1, 2);
  expect((box!.x - image!.x) / image!.width).toBeCloseTo(0.25, 1);
  expect((box!.y - image!.y) / image!.height).toBeCloseTo(0.5, 2);
  expect(box!.height / image!.height).toBeCloseTo(0.25, 2);
  expect(wrong).toEqual([]);
  await page.close();
  server.stop();
}, SLOW);

test("first start to an answer by keyboard alone", async () => {
  const server = serve({}, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  // listening from the start: switched on at the first wait, a fast Enter beats it
  page.on("filechooser", () => {});
  await page.goto(server.url);
  const tabTo = async (name: string) => {
    for (let i = 0; i < 30; i++) {
      await page.keyboard.press("Tab");
      const focused = await page.evaluate(() => {
        const e = document.activeElement as HTMLInputElement;
        const named = e.getAttribute("aria-labelledby");
        return (named ? document.getElementById(named)!.textContent : e.textContent)!.trim();
      });
      if (focused === name) return;
    }
    throw new Error(`Tab never reached ${name}`);
  };
  await page.getByRole("button", { name: "Download" }).waitFor();
  await tabTo("Download");
  await page.keyboard.press("Enter");
  await page.locator("progress").waitFor();
  server.set("mobilenet", { state: "ready", downloaded_bytes: null });
  while (server.sent("POST /engine/models/mobilenet/load").length === 0) await Bun.sleep(50);
  server.set("mobilenet", { state: "loaded" });
  await page.locator("input[data-add]:not([disabled])").waitFor({ state: "attached" });
  await tabTo("Add a photo");
  const chooser = page.waitForEvent("filechooser");
  await page.keyboard.press("Enter");
  await (await chooser).setFiles({ name: "cat.jpg", mimeType: "image/jpeg", buffer: Buffer.from(await picture(page, "image/jpeg")) });
  await page.locator(".tv-share__row").first().waitFor();
  expect(wrong).toEqual([]);
  await page.close();
  server.stop();
}, SLOW);

/** A picture of `width` by `height`, one grey. */
const wide = (page: Page, width: number, height: number, type: string) =>
  page.evaluate(async ([width, height, type]) => {
    const canvas = new OffscreenCanvas(width as number, height as number);
    const draw = canvas.getContext("2d")!;
    draw.fillStyle = "grey";
    draw.fillRect(0, 0, canvas.width, canvas.height);
    return [...new Uint8Array(await (await canvas.convertToBlob({ type: type as string })).arrayBuffer())];
  }, [width, height, type] as const).then((bytes) => new Uint8Array(bytes));

const sizeOf = (page: Page, bytes: Uint8Array) =>
  page.evaluate(async (given) => {
    const { width, height } = await createImageBitmap(new Blob([new Uint8Array(given)]));
    return [width, height];
  }, [...bytes]);

for (const type of ["image/jpeg", "image/png"]) {
  test(`a ${type} side over 8192 pixels is made smaller before sending, and the page says so`, async () => {
    const { page, sent, wrong, done } = await send({ name: "panorama", mimeType: type, make: (page) => wide(page, 9000, 300, type) });
    expect(await sizeOf(page, sent.bytes)).toEqual([8192, 273]);
    await page.getByText("made smaller before sending").waitFor();
    expect(wrong).toEqual([]);
    await done();
  }, SLOW);
}

test("a side of 8192 pixels is sent as it is", async () => {
  const { bytes, sent, done } = await send({ name: "edge.png", mimeType: "image/png", make: (page) => wide(page, 8192, 10, "image/png") });
  expect(Buffer.from(sent.bytes).equals(Buffer.from(bytes))).toBe(true);
  await done();
}, SLOW);

// Noise does not compress: as PNG this is past the 1 MB the settings allow here.
const noisy = (page: Page) =>
  page.evaluate(async () => {
    const canvas = new OffscreenCanvas(900, 900);
    const draw = canvas.getContext("2d")!;
    const image = draw.createImageData(900, 900);
    for (let i = 0; i < image.data.length; i += 4) image.data.set([(i * 7919) % 251, (i * 104729) % 241, (i * 1299709) % 239, 255], i);
    for (let i = 0; i < image.data.length; i += 4) image.data[i] = Math.floor(Math.random() * 256);
    for (let i = 1; i < image.data.length; i += 4) image.data[i] = Math.floor(Math.random() * 256);
    draw.putImageData(image, 0, 0);
    return [...new Uint8Array(await (await canvas.convertToBlob({ type: "image/png" })).arrayBuffer())];
  }).then((bytes) => new Uint8Array(bytes));

test("a PNG that stays over the request limit is sent as JPEG, and the page says so", async () => {
  const limits = settings({ max_upload_mb: 1 });
  const server = serve({ models: [model({ state: "loaded" })], settings: limits, active: limits }, built.folder);
  const { page, wrong } = await watched(browser, server.url);
  await page.goto(server.url);
  const bytes = await noisy(page);
  expect(bytes.length).toBeGreaterThan(1 << 20);
  await addPhoto(page, "noise.png", bytes, "image/png");
  await page.locator(".tv-share__row").first().waitFor();
  const sent = server.sent("POST /engine/classify")[0]!.form.images as { name: string; bytes: Uint8Array };
  expect([sent.name, sent.bytes[0], sent.bytes[1]]).toEqual(["noise-smaller.jpg", 0xff, 0xd8]);
  expect(sent.bytes.length).toBeLessThan(1 << 20);
  await page.getByText("so it was sent as JPEG").waitFor();
  expect(wrong).toEqual([]);
  await page.close();
  server.stop();
}, SLOW);
