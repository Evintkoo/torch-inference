// Copyright (c) 2026 Torviello.
// Reads what a model file says about itself, in the page, before any upload:
// the graph's inputs and outputs and the metadata. It jumps over the weights.
// The file is not trusted: every length is checked against its surroundings, and
// names, lists and the walk itself are bounded.

export interface Tensor {
  name: string;
  /** A side that is not a fixed number is null. */
  shape: (number | null)[];
}

export interface OnnxInfo {
  inputs: Tensor[];
  outputs: Tensor[];
  meta: Record<string, string>;
}

const CHUNK = 65_536;
const LONGEST = 1_000_000;
const ENTRIES = 1_000;
const SIDES = 8;
// more than any real graph has; a file made of tiny fields stops here
const FIELDS = 500_000;

interface Field {
  field: number;
  /** A number's value. */
  value: number;
  /** A block's bounds. */
  from: number;
  to: number;
}

export async function readOnnx(file: Blob): Promise<OnnxInfo> {
  const text = new TextDecoder();
  let buffer = new Uint8Array();
  let start = 0;
  let seen = 0;

  const bad = () => new Error("This is not a complete ONNX file.");

  /** The bytes from `at`; read from the file only when the buffer has not got them. */
  async function need(at: number, length: number): Promise<number> {
    if (at + length > file.size) throw bad();
    if (at < start || at + length > start + buffer.length) {
      start = at;
      buffer = new Uint8Array(await file.slice(at, at + Math.max(length, CHUNK)).arrayBuffer());
    }
    return at - start;
  }

  async function varint(at: number): Promise<[number, number]> {
    let value = 0;
    for (let i = 0, place = 1; i < 10; i++, place *= 128) {
      if (at + i < start || at + i >= start + buffer.length) await need(at + i, 1);
      const byte = buffer[at + i - start]!;
      value += (byte & 127) * place;
      if (byte < 128) return [value, at + i + 1];
    }
    throw bad();
  }

  async function* fields(from: number, to: number): AsyncGenerator<Field> {
    for (let at = from; at < to; ) {
      if (++seen > FIELDS) throw bad();
      let key: number;
      [key, at] = await varint(at);
      const wire = key % 8;
      const field = Math.floor(key / 8);
      let value = 0;
      if (field === 0) throw bad();
      if (wire === 0) [value, at] = await varint(at);
      else if (wire === 2) [value, at] = await varint(at);
      else if (wire === 5) at += 4;
      else if (wire === 1) at += 8;
      else throw bad();
      const end = wire === 2 ? at + value : at;
      if (end > to) throw bad();
      yield { field, value, from: at, to: end };
      at = end;
    }
  }

  async function string({ from, to }: Field): Promise<string> {
    if (to - from > LONGEST) throw bad();
    const at = await need(from, to - from);
    return text.decode(buffer.subarray(at, at + (to - from)));
  }

  /** The blocks with this field number inside a block. */
  async function* inside(block: Field, number: number): AsyncGenerator<Field> {
    for await (const f of fields(block.from, block.to)) if (f.field === number) yield f;
  }

  async function tensor(block: Field): Promise<Tensor> {
    const out: Tensor = { name: "", shape: [] };
    for await (const part of fields(block.from, block.to)) {
      if (part.field === 1) out.name = await string(part);
      if (part.field !== 2) continue;
      // TypeProto, its tensor type, the shape, and each dimension
      for await (const type of inside(part, 1)) {
        for await (const shape of inside(type, 2)) {
          for await (const dimension of inside(shape, 1)) {
            if (out.shape.length >= SIDES) throw bad();
            let side: number | null = null;
            for await (const number of inside(dimension, 1)) {
              side = Number.isSafeInteger(number.value) && number.value >= 0 ? number.value : null;
            }
            out.shape.push(side);
          }
        }
      }
    }
    return out;
  }

  const out: OnnxInfo = { inputs: [], outputs: [], meta: {} };
  const weights = new Set<string>();
  let graph = false;
  let entries = 0;
  const add = () => {
    if (++entries > ENTRIES) throw bad();
  };

  for await (const top of fields(0, file.size)) {
    if (top.field === 7) {
      graph = true;
      for await (const part of fields(top.from, top.to)) {
        if (part.field === 11) {
          // older exporters list every weight as an input as well
          if (out.inputs.length >= FIELDS / 100) throw bad();
          out.inputs.push(await tensor(part));
        }
        if (part.field === 12) {
          add();
          out.outputs.push(await tensor(part));
        }
        if (part.field === 5) for await (const name of inside(part, 8)) weights.add(await string(name));
      }
    }
    if (top.field === 14) {
      add();
      let key = "";
      let value = "";
      for await (const part of fields(top.from, top.to)) {
        if (part.field === 1) key = await string(part);
        if (part.field === 2) value = await string(part);
      }
      Object.defineProperty(out.meta, key, { value, enumerable: true, configurable: true, writable: true });
    }
  }
  if (!graph) throw bad();
  out.inputs = out.inputs.filter((input) => !weights.has(input.name));
  return out;
}
