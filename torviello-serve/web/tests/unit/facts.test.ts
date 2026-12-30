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
  expect(got.prep).toEqual({ v: { resize_shorter: 256, resize_filter: "bicubic", ...IMAGENET, detector_output: null }, from: "guess" });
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
  expect(got.prep).toEqual({ v: { resize_shorter: 0, resize_filter: "triangle", image_mean: [], image_std: [], detector_output: "detr" }, from: "config" });
});

test("the config files give the preparation in each of their shapes", () => {
  const open: Described = { inputs: { i: [null, 3, null, null] }, outputs: { logits: [null, 3] } };
  const crop = { do_center_crop: true, crop_size: { height: 224, width: 224 }, size: { shortest_edge: 256 }, resample: 3, do_normalize: true, ...IMAGENET };
  expect([facts(open, null, crop).size, facts(open, null, crop).prep.v.resize_shorter, facts(open, null, crop).prep.v.resize_filter])
    .toEqual([{ v: 224, from: "config" }, 256, "bicubic"]);
  expect(facts(open, null, { crop_pct: 0.875, size: 224 }).prep.v.resize_shorter).toBe(256);
  // no crop without its switch, and none at all without resizing
  expect(facts(open, null, { ...crop, do_center_crop: false }).prep.v.resize_shorter).toBe(0);
  expect(facts(open, null, { ...crop, do_resize: false }).prep.v.resize_shorter).toBe(0);
  expect(facts(open, null, { size: 320 }).size).toEqual({ v: 320, from: "config" });
  // the file's own shape comes first
  expect(facts(CLASSIFIER, null, { size: 320 }).size).toEqual({ v: 224, from: "file" });
});

test("config values that cannot be used are not trusted", () => {
  for (const pre of [{ image_mean: ["a", 1, 2], image_std: [1, 1, 1] }, { image_mean: [0, 0, 0], image_std: [0, 1, 1] }, [], "x", 7]) {
    const got = facts(CLASSIFIER, null, pre as Json);
    expect(got.prep.v.image_mean.every(Number.isFinite) && got.prep.v.image_std.every((v) => v > 0)).toBe(true);
  }
  expect(facts(DETR, null, { size: 1e12 }).size).toEqual({ v: 640, from: "guess" });
});

test("a config for colours from 0 to 255 is not taken: the engine scales to 0 to 1", () => {
  const got = facts(CLASSIFIER, null, { do_rescale: false, image_mean: [123, 116, 103], image_std: [58, 57, 57] });
  expect([got.prep.from, got.prep.v.image_mean]).toEqual(["guess", IMAGENET.image_mean]);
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
  expect([got.size, got.prep.v.resize_shorter, got.prep.from]).toEqual([{ v: 320, from: "you" }, 366, "guess"]);
  const set = facts(CLASSIFIER, null, null, { preset: "none" as const, task: "detection" as const });
  expect([set.task.from, set.prep.from, set.prep.v.image_mean, set.prep.v.detector_output]).toEqual(["you", "you", [], null]);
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
