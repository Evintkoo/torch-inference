// Copyright (c) 2026 Torviello.
// T-ADD-1 and T-ADD-2: what is read from a model file, and what a hostile one does.
import { describe, expect, test } from "bun:test";
import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

import { readOnnx } from "../../src/onnx";
import { bytes, CLASSIFIER, number, onnx, varint } from "../onnx-bytes";

test("T-ADD-1: inputs, outputs and metadata are read, and the weights are not", async () => {
  const file = onnx({ ...CLASSIFIER, meta: { task: "classify", names: "{0: 'a'}" }, weights: 3_000_000 });
  let read = 0;
  const blob = new Blob([file]);
  const slice = blob.slice.bind(blob);
  blob.slice = (from = 0, to = blob.size) => {
    read += Math.min(to, blob.size) - from;
    return slice(from, to);
  };
  expect(await readOnnx(blob)).toEqual({
    inputs: [{ name: "pixel_values", shape: [null, 3, 224, 224] }],
    outputs: [{ name: "logits", shape: [null, 3] }],
    meta: { task: "classify", names: "{0: 'a'}" },
  });
  expect(read).toBeLessThan(400_000);
});

const CATALOG = join(homedir(), ".cache", "torviello", "serve-catalog");
const REAL = [
  ["dfine-small", [null, 3, null, null], ["logits", "pred_boxes"]],
  ["mobilenetv4-small", [null, null, null, null], ["logits"]],
  ["resnet-50", [null, null, null, null], ["logits"]],
] as const;

describe("T-ADD-1: the catalog's model files", () => {
  for (const [id, shape, outputs] of REAL) {
    const path = join(CATALOG, id, "model.onnx");
    test.skipIf(!existsSync(path))(id, async () => {
      const got = await readOnnx(Bun.file(path));
      expect(got.inputs).toHaveLength(1);
      expect(got.inputs[0]!.shape).toEqual([...shape]);
      expect(got.outputs.map((o) => o.name)).toEqual([...outputs]);
    });
  }
});

describe("T-ADD-2: what is not a whole model is refused", () => {
  const whole = onnx(CLASSIFIER);
  const refused: [string, Uint8Array<ArrayBuffer>][] = [
    ["empty", new Uint8Array()],
    ["text", new TextEncoder().encode("hello, not a model")],
    ["a picture", new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3])],
    ["cut in the weights", whole.slice(0, 50_000)],
    ["cut by one byte", whole.slice(0, -1)],
    ["no graph", new Uint8Array(number(1, 8))],
    ["a length larger than the file", new Uint8Array([...varint((7 << 3) | 2), ...varint(2 ** 50), 1, 2])],
    ["an endless number", new Uint8Array(new Array(40).fill(0xff))],
    ["a name of 2 million bytes", new Uint8Array(bytes(7, bytes(12, bytes(1, "n".repeat(2_000_000)))))],
    ["a hundred thousand outputs", new Uint8Array(bytes(7, new Array(100_000).fill(bytes(12, bytes(1, "o"))).flat()))],
    ["a million metadata entries", new Uint8Array([...bytes(7, []), ...new Array(1_000_000).fill(bytes(14, [])).flat()])],
  ];
  for (const [what, data] of refused) {
    test(what, async () => {
      await expect(readOnnx(new Blob([data]))).rejects.toThrow();
    });
  }

  test("a shape of a thousand sides is refused, and a huge or negative side is unknown", async () => {
    const many = onnx({ inputs: { i: new Array(1000).fill(1) }, outputs: {} });
    await expect(readOnnx(new Blob([many]))).rejects.toThrow();
    const odd = onnx({ inputs: { i: [-1, 2 ** 60] }, outputs: {} });
    expect((await readOnnx(new Blob([odd]))).inputs[0]!.shape).toEqual([null, null]);
  });
});
