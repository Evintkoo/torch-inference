// Copyright (c) 2026 Torviello.
// Builds small ONNX files byte by byte (protobuf wire format), as an exporter
// would write them, weights and all.

export function varint(value: number): number[] {
  const out: number[] = [];
  let left = BigInt.asUintN(64, BigInt(value));
  do {
    out.push(Number(left & 127n) | (left > 127n ? 128 : 0));
    left >>= 7n;
  } while (left > 0n);
  return out;
}

export const number = (field: number, value: number): number[] => [...varint(field << 3), ...varint(value)];

export const bytes = (field: number, body: readonly number[] | string): number[] => {
  const data = typeof body === "string" ? [...new TextEncoder().encode(body)] : body;
  const out = [...varint((field << 3) | 2), ...varint(data.length)];
  for (const byte of data) out.push(byte);
  return out;
};

/** A ValueInfo: its name and a float tensor shape; null is a dimension with a name. */
const value = (name: string, shape: readonly (number | null)[]) => {
  const dims = shape.flatMap((d) => bytes(1, d === null ? bytes(2, "batch") : number(1, d)));
  return [...bytes(1, name), ...bytes(2, bytes(1, [...number(1, 1), ...bytes(2, dims)]))];
};

export interface Described {
  inputs: Record<string, (number | null)[]>;
  outputs: Record<string, (number | null)[]>;
  meta?: Record<string, string>;
  /** Size of one weight tensor in the graph. */
  weights?: number;
}

export function onnx({ inputs, outputs, meta = {}, weights = 100_000 }: Described): Uint8Array<ArrayBuffer> {
  const tensor = [...number(1, weights), ...bytes(8, "conv.weight"), ...bytes(9, new Array(weights).fill(7))];
  const graph = [
    ...bytes(1, [...bytes(1, "x"), ...bytes(4, "Conv")]),
    ...bytes(5, tensor),
    // older exporters list the weights among the inputs too
    ...bytes(11, value("conv.weight", [weights])),
    ...Object.entries(inputs).flatMap(([name, shape]) => bytes(11, value(name, shape))),
    ...Object.entries(outputs).flatMap(([name, shape]) => bytes(12, value(name, shape))),
  ];
  const model = [
    ...number(1, 8),
    ...bytes(7, graph),
    ...Object.entries(meta).flatMap(([key, text]) => bytes(14, [...bytes(1, key), ...bytes(2, text)])),
  ];
  return new Uint8Array(model);
}

export const CLASSIFIER: Described = { inputs: { pixel_values: [null, 3, 224, 224] }, outputs: { logits: [null, 3] } };
export const DETR: Described = {
  inputs: { pixel_values: [null, 3, null, null] },
  outputs: { logits: [null, 300, 80], pred_boxes: [null, 300, 4] },
};
export const YOLO8: Described = { inputs: { images: [1, 3, 640, 640] }, outputs: { output0: [1, 84, 8400] } };
