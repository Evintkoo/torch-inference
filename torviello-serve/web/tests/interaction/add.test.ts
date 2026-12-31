// Copyright (c) 2026 Torviello.
// T-ADD-4 and T-ADD-5: what "Add model" sends is what is shown, and a refused
// file leaves nothing behind.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import { CLASSIFIER, DETR, onnx, YOLO8, type Described } from "../onnx-bytes";
import { model, serve, type TestServer } from "../server";

let server: TestServer;
let page: ReturnType<typeof open>;
afterEach(() => {
  page.close();
  server.stop();
});

async function start() {
  server = serve({ models: [model({ state: "loaded" })] });
  page = open(server.url, "#/models");
  await page.press("Add your own");
}

const panel = () => page.target.querySelector<HTMLElement>(".add")!;
const said = () => panel().textContent!.replace(/\s+/g, " ");
const file = (name: string, d: Described) => new File([onnx({ weights: 10, ...d })], name);
const json = (name: string, data: unknown) => new File([JSON.stringify(data)], name);
const give = async (...files: File[]) => {
  const input = await until(() => panel()?.querySelector<HTMLInputElement>("input[data-files]:not(:disabled)"), "the file input");
  Object.defineProperty(input, "files", { value: files, configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
};
/** The lines shown, each with where it came from. */
const lines = () => [...panel().querySelectorAll(".fact")].map((f) => [...f.children].map((c) => c.textContent!.trim()));
const sent = () => server.sent("POST /api/models/import").at(-1)!.form;
const set = (label: string, value: string) => {
  const found = [...panel().querySelectorAll("label")].find((l) => l.textContent!.trim() === label)!;
  const field = panel().querySelector<HTMLInputElement | HTMLSelectElement>(`[id="${found.htmlFor}"]`)!;
  if (field instanceof HTMLSelectElement) for (const o of field.options) o.selected = o.value === value;
  else field.value = value;
  field.dispatchEvent(new Event("input", { bubbles: true }));
  field.dispatchEvent(new Event("change", { bubbles: true }));
};
const GUESS = "Our guess, the usual for this kind of model";

test("T-ADD-4: a file alone is described, its guesses counted, and sent as shown", async () => {
  await start();
  await give(file("flower_net.onnx", CLASSIFIER));
  await until(() => lines().length, "the description");
  expect(panel().querySelector("h2")!.textContent).toBe("flower net");
  expect(lines()).toEqual([
    ["Names what is in a photo", "Read from the file"],
    ["Reads 224 × 224 pixels", "Read from the file"],
    ["Shorter side to 256, then the middle 224", GUESS],
    ["ImageNet colour scaling", GUESS],
    ["3 answers without names", "They will show as Class 1, Class 2 and so on."],
  ]);
  expect(said()).toContain("2 answers are guesses.");
  expect(said()).toContain("a wrong guess can still give wrong answers");
  // from here on, only the new model may ever be shown as selected
  const others: string[] = [];
  const watch = new MutationObserver(() => {
    for (const row of page.target.querySelectorAll('tbody tr[aria-selected="true"]')) {
      const name = row.querySelector("a")!.textContent!;
      if (name !== "flower net") others.push(name);
    }
  });
  watch.observe(page.target, { subtree: true, childList: true, attributes: true });
  await page.press("Add model");
  await until(() => server.sent("POST /api/models/import").length, "an import");
  const { file: uploaded, preparation, ...fields } = sent();
  expect(fields).toEqual({ name: "flower net", task: "classification", size: "224", labels: "Class 1\nClass 2\nClass 3" });
  expect((uploaded as { name: string }).name).toBe("flower_net.onnx");
  expect(JSON.parse(preparation as string)).toEqual({
    resize_shorter: 256, resize_filter: "bicubic", image_mean: [0.485, 0.456, 0.406], image_std: [0.229, 0.224, 0.225], detector_output: null,
  });
  // the new model is selected and offered for a try
  await until(() => page.target.querySelector('tbody tr[aria-selected="true"]')?.textContent!.includes("flower net"), "the new model selected");
  expect(location.hash).toBe("#/models/mine");
  expect(others).toEqual([]);
  watch.disconnect();
  await page.press("Try it");
  await until(() => location.hash === "#/playground/mine", "the Playground");
});

test("T-ADD-4: config files are obeyed, also when added later, and a change is sent and said", async () => {
  await start();
  await give(file("model.onnx", DETR));
  await until(() => lines().length, "the description");
  // 80 answers: the usual names are offered as a guess
  await until(() => said().includes("80 names: person, bicycle, car"), "the guessed names");
  expect(said()).toContain("4 answers are guesses.");
  expect(panel().querySelectorAll(".fact small[data-guess]")).toHaveLength(4);
  expect(panel().querySelector("h2")!.textContent).toBe("My model");

  await give(
    json("config.json", { model_type: "d_fine" }),
    json("preprocessor_config.json", { do_normalize: false, size: { height: 640, width: 640 }, resample: 2, image_mean: [0.5, 0.5, 0.5], image_std: [1, 1, 1] }),
  );
  await until(() => said().includes("Read from its config files"), "the config");
  expect(panel().querySelector("h2")!.textContent).toBe("d fine");
  expect(said()).toContain("Colours from 0 to 1");
  expect(said()).toContain("1 answer is a guess.");

  await page.press("Change something");
  set("Name", "My detector");
  set("Side of the picture it reads, in pixels", "480");
  await until(() => said().includes("Reads 480 × 480 pixels"), "the change");
  expect(lines()[1]).toEqual(["Reads 480 × 480 pixels", "Changed by you"]);
  await page.press("Add model");
  await until(() => server.sent("POST /api/models/import").length, "an import");
  expect([sent().name, sent().task, sent().size]).toEqual(["My detector", "detection", "480"]);
  expect(JSON.parse(sent().preparation as string)).toEqual({
    resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: "detr",
  });
  expect((sent().labels as string).split("\n")).toHaveLength(80);
});

test("T-ADD-5: a refused file says why and leaves no name or value for the next one", async () => {
  await start();
  await give(json("config.json", { id2label: { 0: "cat", 1: "dog", 2: "cow" } }), file("first.onnx", CLASSIFIER));
  await until(() => said().includes("3 names: cat, dog, cow"), "the names");
  await page.press("Change something");
  set("Name", "Kept by mistake");
  const before = lines();
  await give(file("yolo.onnx", YOLO8));
  await until(() => said().includes("yolo.onnx is not used. This detector answers in the YOLOv8 layout"), "the refusal");
  // the refused choice leaves the earlier one as it was
  expect(lines()).toEqual(before);
  expect(panel().querySelector("h2")!.textContent).toBe("Kept by mistake");
  await give(new File(["not a model"], "text.onnx"));
  await until(() => said().includes("This is not a complete ONNX file."), "the refusal");
  await give(file("second.onnx", CLASSIFIER));
  await until(() => panel().querySelector("h2")!.textContent === "second", "the next model, afresh");
  expect(said()).not.toContain("cat, dog");
  expect(said()).not.toContain("YOLOv8");
  expect(server.sent("POST /api/models/import")).toHaveLength(0);
});

test("config files first, then the model; a refusal by the server keeps the answers", async () => {
  await start();
  await give(json("config.json", { id2label: { 0: "cat", 1: "dog" } }));
  await until(() => said().includes("Now add the .onnx file itself."), "the request");
  await give(file("pets.onnx", CLASSIFIER));
  await until(() => said().includes("The config file gives 2 names, but the model answers with 3."), "the mismatch");
  server.state.refuse["POST /api/models/import"] = { status: 422, detail: "The model could not be loaded." };
  await page.press("Add model");
  await page.shows("The model could not be loaded.");
  expect(panel().querySelector("h2")!.textContent).toBe("pets");
});

test("names are typed key by key: words and new lines stay, and the count is said", async () => {
  await start();
  await give(file("pets.onnx", CLASSIFIER));
  await until(() => lines().length, "the description");
  await page.press("Change something");
  const area = () => panel().querySelector("textarea")!;
  let typed = "";
  for (const key of "tabby cat\nred fox \nowl\n") {
    area().value += key;
    typed += key;
    area().dispatchEvent(new Event("input", { bubbles: true }));
    await Bun.sleep(1);
    expect(area().value).toBe(typed);
    if (typed === "tabby ") expect(said()).toContain("You gave 1 names, but the model answers with 3.");
  }
  await until(() => said().includes("3 names: tabby cat, red fox, owl"), "the names");
  await page.press("Add model");
  await until(() => server.sent("POST /api/models/import").length, "an import");
  expect(sent().labels).toBe("tabby cat\nred fox\nowl");
});

test("a size that cannot be used is said, and nothing else is sent in its place", async () => {
  await start();
  await give(file("pets.onnx", CLASSIFIER));
  await until(() => lines().length, "the description");
  await page.press("Change something");
  set("Side of the picture it reads, in pixels", "5000");
  await until(() => said().includes("Enter a whole number from 1 to 4096."), "the reason");
  const add = [...panel().querySelectorAll("button")].find((b) => b.textContent!.trim() === "Add model")!;
  expect(add.disabled).toBe(true);
});

test("a config that makes the model unusable is refused with its reason", async () => {
  await start();
  await give(file("wide.onnx", DETR));
  await until(() => lines().length, "the description");
  await give(json("preprocessor_config.json", { size: { height: 480, width: 640 } }));
  await until(() => said().includes("square"), "the reason");
  expect(lines()).toEqual([]);
});

test("the next model is checked without the earlier one's config files", async () => {
  await start();
  await give(file("first.onnx", CLASSIFIER), json("preprocessor_config.json", { size: { height: 480, width: 640 } }));
  await until(() => lines().length, "the first");
  await give(file("second.onnx", DETR));
  await until(() => panel().querySelector("h2")!.textContent === "second", "the second");
  expect(said()).not.toContain("square");
});

test("the reason Add model is off stays visible with the details hidden", async () => {
  await start();
  await give(file("pets.onnx", CLASSIFIER));
  await until(() => lines().length, "the description");
  await page.press("Change something");
  set("Side of the picture it reads, in pixels", "5000");
  await page.press("Hide the details");
  await until(() => !panel().querySelector(".fields"), "the hidden fields");
  expect(said()).toContain("Enter a whole number from 1 to 4096.");
  expect((page.button("Add model") as HTMLButtonElement).disabled).toBe(true);
});

test("usual names that failed to load are asked for again with the next files", async () => {
  await start();
  server.state.refuse["GET /labels/coco-80.txt"] = { status: 503, detail: "Away." };
  await give(file("model.onnx", DETR));
  await until(() => said().includes("The usual names could not be loaded."), "the reason");
  await give(json("config.json", { model_type: "d_fine" }));
  await until(() => said().includes("80 names: person, bicycle, car"), "the names");
  expect(said()).not.toContain("could not be loaded");
});

test("every model of unknown answer count opens its fields, also after another one", async () => {
  const unknown: Described = { ...CLASSIFIER, outputs: { logits: [null, null] } };
  await start();
  for (const name of ["first.onnx", "second.onnx", "third.onnx"]) {
    await give(file(name, unknown));
    await until(() => panel().querySelector("h2")!.textContent === name.slice(0, -5), name);
    await until(() => said().includes("Add the names below") || said().includes("Add the names, one per line"), "the request for names");
    await until(() => panel().querySelector("textarea"), `the names field for ${name}`);
  }
});
