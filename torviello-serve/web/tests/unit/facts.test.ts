// Copyright (c) 2026 Torviello.
// T-ADD-3: what is taken from the file, what from its config files, and what
// is a guess.
import { expect, test } from "bun:test";
import { join } from "node:path";

import { describeModel, guesses, modelName, type Facts, type Json } from "../../src/facts";
import type { OnnxInfo } from "../../src/onnx";
import { CLASSIFIER, DETR, YOLO8, type Described } from "../onnx-bytes";

const info = (d: Described): OnnxInfo => ({
  inputs: Object.entries(d.inputs).map(([name, shape]) => ({ name, shape })),
  outputs: Object.entries(d.outputs).map(([name, shape]) => ({ name, shape })),
  meta: d.meta ?? {},
});
const facts = (d: Described, config: Json = null, pre: Json = null, changed = {}) => {
  const got = describeModel(info(d), config, pre, changed);
  if ("refused" in got) throw new Error(got.refused);
  return got as Facts;
};
const IMAGENET = { image_mean: [0.485, 0.456, 0.406], image_std: [0.229, 0.224, 0.225] };
const id2label = (...names: string[]) => ({ id2label: Object.fromEntries(names.map((n, i) => [String(i), n])) });

test("the file alone: what it says is read, the rest is guessed and counted", () => {
  const got = facts(CLASSIFIER);
  expect([got.task, got.size]).toEqual([{ v: "classification", from: "file" }, { v: 224, from: "file" }]);
  expect(got.prep).toEqual({ v: { resize_shorter: 256, resize_filter: "bicubic", ...IMAGENET, detector_output: null }, fit: "guess", colour: "guess" });
  expect([got.names, got.classes]).toEqual([null, 3]);
  expect(guesses(got)).toBe(2);
});

test("a detector with boxes and logits is detr, stretched and unscaled when guessed", () => {
  const got = facts(DETR);
  expect([got.task.v, got.size, got.classes]).toEqual(["detection", { v: 640, from: "guess" }, 80]);
  expect(got.prep.v).toEqual({ resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: "detr" });
});

test("do_normalize false leaves the listed mean and deviation out (D-FINE)", () => {
  const pre = { do_normalize: false, do_resize: true, size: { height: 640, width: 640 }, resample: 2, ...IMAGENET };
  const got = facts(DETR, null, pre);
  expect(got.size).toEqual({ v: 640, from: "config" });
  expect(got.prep).toEqual({ v: { resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: "detr" }, fit: "config", colour: "config" });
});

const OPEN: Described = { inputs: { i: [null, 3, null, null] }, outputs: { logits: [null, 3] } };
const CROP = { do_center_crop: true, crop_size: { height: 224, width: 224 }, size: { shortest_edge: 256 }, resample: 3, do_normalize: true, ...IMAGENET };

test("the config files give the preparation in each of their shapes", () => {
  const got = facts(OPEN, null, CROP);
  expect([got.size, got.prep.v.resize_shorter, got.prep.v.resize_filter]).toEqual([{ v: 224, from: "config" }, 256, "bicubic"]);
  expect(facts(OPEN, null, { crop_pct: 0.875, size: 224 }).prep.v.resize_shorter).toBe(256);
  // ConvNeXT: a short side under 384 is resized larger and cropped; from 384 it is stretched
  const next = facts(OPEN, null, { crop_pct: 0.875, size: { shortest_edge: 224 }, do_resize: true });
  expect([next.prep.v.resize_shorter, next.prep.fit]).toEqual([256, "config"]);
  expect(facts(OPEN, null, { crop_pct: 0.875, size: { shortest_edge: 384 } }).prep.v.resize_shorter).toBe(0);
  // no crop without its switch, and none at all without resizing
  for (const pre of [{ ...CROP, do_center_crop: false }, { ...CROP, do_resize: false }]) {
    const stretched = facts(OPEN, null, pre);
    expect([stretched.prep.v.resize_shorter, stretched.prep.fit]).toEqual([0, "config"]);
  }
  expect(facts(OPEN, null, { size: 320 }).size).toEqual({ v: 320, from: "config" });
  // the file's own shape comes first
  expect(facts(CLASSIFIER, null, { size: 320 }).size).toEqual({ v: 224, from: "file" });
});

test("only what a config supplies is said to come from it, line by line", () => {
  const silent = facts(OPEN, null, { hello: 1 });
  expect([silent.size.from, silent.prep.fit, silent.prep.colour, guesses(silent)]).toEqual(["guess", "guess", "guess", 3]);
  const colours = facts(OPEN, null, { image_mean: [0.5, 0.5, 0.5], image_std: [0.5, 0.5, 0.5] });
  expect([colours.prep.fit, colours.prep.colour]).toEqual(["guess", "config"]);
  const fit = facts(OPEN, null, { do_center_crop: false, size: 224 });
  expect([fit.prep.fit, fit.prep.colour]).toEqual(["config", "guess"]);
  // a crop without its size says nothing that can be done
  expect(facts(OPEN, null, { do_center_crop: true, size: { shortest_edge: 256 } }).prep.fit).toBe("guess");
});

test("config values that cannot be used are not trusted", () => {
  const usual = { image_mean: IMAGENET.image_mean, image_std: IMAGENET.image_std };
  for (const pre of [{ image_mean: ["a", 1, 2], image_std: [1, 1, 1] }, { image_mean: [0, 0, 0], image_std: [0, 1, 1] }, [], "x", 7]) {
    const got = facts(CLASSIFIER, null, pre as Json);
    expect([got.prep.colour, got.prep.v.image_mean, got.prep.v.image_std]).toEqual(["guess", usual.image_mean, usual.image_std]);
  }
  expect(facts(DETR, null, { size: 1e12 }).size).toEqual({ v: 640, from: "guess" });
});

test("another colour scale is said as the mean and deviation that give the same numbers", () => {
  const scaled = (pre: Record<string, unknown>) => {
    const got = facts(CLASSIFIER, null, pre);
    return [got.prep.colour, got.prep.v.image_mean, got.prep.v.image_std];
  };
  const half = [0.5, 0.5, 0.5];
  // EfficientNet: pixel / 127.5 - 1
  expect(scaled({ do_rescale: true, rescale_factor: 1 / 127.5, rescale_offset: true, do_normalize: false })).toEqual(["config", half, half]);
  // colours from 0 to 255, with mean and deviation in those
  expect(scaled({ do_rescale: false, image_mean: [127.5, 127.5, 127.5], image_std: [51, 51, 51] })).toEqual(["config", half, [0.2, 0.2, 0.2]]);
  expect(scaled({ rescale_factor: 1 / 255, image_mean: half, image_std: half })).toEqual(["config", half, half]);
  const odd = facts(CLASSIFIER, null, { rescale_factor: -1, do_normalize: false });
  expect(odd.prep.colour).toBe("guess");
  expect(odd.problem).toContain("colour scale");
});

test("a picture Serve cannot prepare is refused with the true reason", () => {
  const why = (i: (number | null)[], config: Json = null, pre: Json = null) =>
    (describeModel(info({ inputs: { x: i }, outputs: { o: [1, 2] } }), config, pre) as { refused?: string }).refused ?? "";
  expect(why([1, 224, 224, 3])).toContain("colours last");
  expect(why([null, null, null, 3])).toContain("colours last");
  expect(why([1, 1, 28, 28])).toContain("1 colour channel");
  expect(why([1, 4, 28, 28])).toContain("4 colour channels");
  expect(why([1, 3, null, null], null, { size: { height: 224, width: 320 } })).toContain("square");
  expect(why([1, 3, null, null], null, { crop_size: { height: 320, width: 224 }, do_center_crop: true })).toContain("square");
  expect(why([1, 3, 224, 224], null, { size: { height: 224, width: 320 } })).toBe("");
});

test("more answers than the engine takes are refused, and endless repeats cost nothing", () => {
  const many = { inputs: { x: [1, 3, 224, 224] }, outputs: { o: [1, 1025] } };
  expect((describeModel(info(many), null, null) as { refused: string }).refused).toContain("at most 1,024");
  const repeated = (n: number) => ({ id2label: Object.fromEntries(Array.from({ length: n }, (_, i) => [i, "a"])) });
  const start = performance.now();
  const got = facts({ inputs: { x: [1, 3, 224, 224] }, outputs: { o: [1, null] } }, repeated(20_000));
  const full = facts({ inputs: { x: [1, 3, 224, 224] }, outputs: { o: [1, 1024] } }, repeated(1024));
  expect(performance.now() - start).toBeLessThan(1000);
  expect([got.names, got.classes]).toEqual([null, null]);
  expect(got.problem).toContain("1,024");
  expect([full.names!.v.at(-1), new Set(full.names!.v).size]).toEqual(["a (1024)", 1024]);
});

test("ultralytics metadata: task, size and names in Python's writing", () => {
  const got = facts({
    inputs: { images: [1, 3, null, null] },
    outputs: { output0: [1, 25200, 9] },
    meta: { task: "detect", imgsz: "[480, 480]", names: `{0: 'person', 1: "driver's seat", 10: 'dog', 2: 'it\\'s'}` },
  });
  expect([got.task, got.size]).toEqual([{ v: "detection", from: "file" }, { v: 480, from: "file" }]);
  expect(got.names).toEqual({ v: ["person", "driver's seat", "it's", "dog"], from: "file" });
  expect(got.prep.v.detector_output).toBeNull();
});

test("names from a config are cut at the comma, and repeats stay apart", () => {
  const got = facts(CLASSIFIER, id2label("crane, bird", "crane, machine", "tench, Tinca tinca"));
  expect(got.names).toEqual({ v: ["crane, bird", "crane, machine", "tench"], from: "config" });
  expect(facts(CLASSIFIER, id2label("a", "a", "a (2)")).names!.v).toEqual(["a", "a (2)", "a (2) (2)"]);
});

test("a count of names that does not match is said, and the names are not used", () => {
  const got = facts(CLASSIFIER, id2label("cat", "dog"));
  expect(got.names).toBeNull();
  expect(got.problem).toBe("The config file gives 2 names, but the model answers with 3. The names are not used.");
});

test("what Serve cannot run is refused with its reason", () => {
  const why = (d: Described) => (describeModel(info(d), null, null) as { refused: string }).refused;
  expect(why(YOLO8)).toContain("YOLOv8");
  expect(why({ ...YOLO8, outputs: { o: [1, 6, null] }, meta: { names: "{0: 'a', 1: 'b'}" } })).toContain("YOLOv8");
  expect(why({ inputs: { ids: [1, null] }, outputs: { o: [1, 2] } })).toContain("does not read pictures");
  expect(why({ inputs: { i: [1, 3, 224, 320] }, outputs: { o: [1, 2] } })).toContain("square");
  expect(why({ inputs: { i: [1, 3, 8, 8] }, outputs: { o: [1, 2, 8, 8] } })).toContain("cannot show");
});

test("what the person changes says so, and the guesses that hang on it follow", () => {
  const got = facts(CLASSIFIER, null, null, { size: 320 });
  expect([got.size, got.prep.v.resize_shorter, got.prep.fit]).toEqual([{ v: 320, from: "you" }, 366, "guess"]);
  const set = facts(CLASSIFIER, null, null, { preset: "none" as const, task: "detection" as const });
  expect([set.task.from, set.prep.fit, set.prep.colour, set.prep.v.image_mean, set.prep.v.detector_output]).toEqual(["you", "you", "you", [], null]);
});

test("a file name that says nothing gives way to the config's", () => {
  expect(modelName("my-flower_net.onnx", null)).toBe("my flower net");
  expect(modelName("model.onnx", { architecture: "mobilenetv4_conv_small" })).toBe("mobilenetv4 conv small");
  expect(modelName("model_quantized.onnx", { model_type: "resnet" })).toBe("resnet");
  expect(modelName("model.onnx", { architecture: 5 })).toBe("My model");
});

test("the label files hold 1,000 and 80 different names", async () => {
  for (const [file, count] of [["imagenet-1k", 1000], ["coco-80", 80]] as const) {
    const names = (await Bun.file(join(import.meta.dir, "../../../catalog/labels", `${file}.txt`)).text()).trim().split("\n");
    expect([names.length, new Set(names).size]).toEqual([count, count]);
  }
});

test("a config that only turns rescaling off has a scale that is not used, and says so", () => {
  const got = describeModel({ inputs: [{ name: "x", shape: [null, 3, 224, 224] }], outputs: [{ name: "logits", shape: [null, 3] }], meta: {} }, null, { do_rescale: false });
  if ("refused" in got) throw new Error(got.refused);
  expect(got.prep.colour).toBe("guess");
  expect(got.problem).toBe("The config files have a colour scale of their own, which could not be used.");
});
