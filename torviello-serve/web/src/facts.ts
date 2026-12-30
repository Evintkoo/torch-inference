// Copyright (c) 2026 Torviello.
// What Serve needs to know about a person's model, and where each answer came
// from. The order of trust: the file, then its config files, then the usual
// values for that kind of model; what the person changes replaces all three.
import type { Task } from "./api";
import { preparation, type Preset } from "./models";
import type { OnnxInfo } from "./onnx";

export type From = "file" | "config" | "guess" | "you";
export interface Told<T> {
  v: T;
  from: From;
}

export type Prep = ReturnType<typeof preparation>;
/** A parsed JSON file, of which nothing is taken for granted. */
export type Json = unknown;

export interface Facts {
  task: Told<Task>;
  size: Told<number>;
  prep: Told<Prep>;
  /** Null when the model's answers have no names. */
  names: Told<string[]> | null;
  /** How many kinds of answer the model gives; null when the file does not say. */
  classes: number | null;
  /** Why names that were found are not used. */
  problem: string;
}

export interface Changes {
  task?: Task;
  size?: number;
  preset?: Preset;
  names?: string[];
}

const LARGEST = 4096;
const MOST_NAMES = 100_000;

const record = (value: Json): Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};

const side = (value: unknown): number | null =>
  typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= LARGEST ? value : null;

/** A side from any of the shapes a preprocessor config writes a size in. */
function sideOf(value: Json): number | null {
  const size = record(value);
  if (typeof value === "number") return side(value);
  if (size.height !== undefined && size.width !== undefined) return side(Math.min(Number(size.height), Number(size.width)));
  return side(size.shortest_edge);
}

const three = (value: unknown, above: number): value is number[] =>
  Array.isArray(value) && value.length === 3 && value.every((v) => typeof v === "number" && Number.isFinite(v) && v > above);

/** Python's writing of {0: 'name', 1: "other"}, as ultralytics stores it. */
function pythonNames(text: string): string[] {
  const found = [...text.matchAll(/(\d{1,7}):\s*(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")/g)].slice(0, MOST_NAMES);
  return found.sort((a, b) => Number(a[1]) - Number(b[1])).map((m) => (m[2] ?? m[3]!).replace(/\\(.)/g, "$1"));
}

/** Names the engine accepts: none empty, no two alike. */
function distinct(names: string[]): string[] {
  const taken = new Set<string>();
  return names.map((name, i) => {
    const plain = name.replace(/\s+/g, " ").trim() || `Class ${i + 1}`;
    let out = plain;
    for (let n = 2; taken.has(out); n++) out = `${plain} (${n})`;
    taken.add(out);
    return out;
  });
}

function configNames(config: Json): string[] {
  const table = record(record(config).id2label);
  const ids = Object.keys(table).filter((k) => /^\d+$/.test(k)).sort((a, b) => Number(a) - Number(b)).slice(0, MOST_NAMES);
  const full = ids.map((id) => String(table[id]));
  const cut = full.map((name) => name.split(",")[0]!.trim());
  const times = new Map<string, number>();
  for (const name of cut) times.set(name, (times.get(name) ?? 0) + 1);
  // names that are alike once cut keep their full text
  return cut.map((name, i) => (times.get(name)! > 1 ? full[i]! : name));
}

/** The guessed or chosen preparation; a detector's boxes allow no crop. */
function usual(preset: Preset, task: Task, size: number, output: "detr" | null): Prep {
  const made = preparation(preset, size);
  return {
    ...made,
    resize_shorter: task === "detection" ? 0 : Math.min(made.resize_shorter, LARGEST),
    detector_output: task === "detection" ? output : null,
  };
}

function configPrep(pre: Record<string, unknown>, task: Task, size: number, output: "detr" | null): Prep | null {
  // colours from 0 to 255 cannot be said to the engine, which scales to 0 to 1
  if (!Object.keys(pre).length || pre.do_rescale === false) return null;
  const resizes = pre.do_resize !== false;
  let shorter = 0;
  if (task === "classification" && resizes) {
    const cropped = pre.do_center_crop === true && pre.crop_size !== undefined;
    if (cropped) shorter = sideOf(pre.size) ?? 0;
    else if (pre.do_center_crop === undefined && typeof pre.size === "number" && typeof pre.crop_pct === "number" && pre.crop_pct > 0) {
      shorter = Math.round(size / pre.crop_pct);
    }
  }
  const scaled = pre.do_normalize !== false && three(pre.image_mean, -Infinity) && three(pre.image_std, 0);
  return {
    // the engine takes 0, or from the input side up to its largest
    resize_shorter: shorter >= size && shorter <= LARGEST ? shorter : 0,
    resize_filter: pre.resample === 3 ? "bicubic" : "triangle",
    image_mean: scaled ? (pre.image_mean as number[]) : [],
    image_std: scaled ? (pre.image_std as number[]) : [],
    detector_output: task === "detection" ? output : null,
  };
}

export function describeModel(model: OnnxInfo, config: Json, pre: Json, changed: Changes = {}): Facts | { refused: string } {
  const picture = model.inputs.find((i) => i.shape.length === 4);
  if (!picture) return { refused: "This model does not read pictures." };
  const [, , height, width] = picture.shape;
  if (height && width && height !== width) {
    return { refused: "This model does not read a square picture, which is the only kind Serve can prepare." };
  }

  const meta = model.meta;
  const own = meta.names ? pythonNames(meta.names) : [];
  const find = (name: string) => model.outputs.find((o) => o.name === name);
  const boxes = find("pred_boxes");
  const logits = find("logits");
  const first = model.outputs[0]?.shape ?? [];
  let task: Told<Task>;
  let output: "detr" | null = null;
  let classes: number | null = null;
  if (boxes && logits) {
    task = { v: "detection", from: "file" };
    output = "detr";
    classes = logits.shape.at(-1) ?? null;
  } else if (first.length === 3) {
    const [, rows, width] = first;
    if ((rows && width && rows < width) || (rows && own.length && rows === 4 + own.length)) {
      return { refused: "This detector answers in the YOLOv8 layout, which the engine cannot read yet." };
    }
    task = { v: "detection", from: meta.task === "detect" ? "file" : "guess" };
    classes = width && width > 5 ? width - 5 : null;
  } else if (first.length === 2) {
    task = { v: "classification", from: "file" };
    classes = first[1] ?? null;
  } else return { refused: "This model gives an answer Serve cannot show." };
  if (changed.task) task = { v: changed.task, from: "you" };

  const settings = record(pre);
  const stated = Number(/\d+/.exec(meta.imgsz ?? "")?.[0]);
  const configured = sideOf(settings.crop_size) ?? sideOf(settings.size);
  const detects = task.v === "detection";
  const size: Told<number> = changed.size ? { v: changed.size, from: "you" }
    : side(height) ? { v: height!, from: "file" }
    : side(stated) ? { v: stated, from: "file" }
    : configured ? { v: configured, from: "config" }
    : { v: detects ? 640 : 224, from: "guess" };

  const read = configPrep(settings, task.v, size.v, output);
  const prep: Told<Prep> = changed.preset ? { v: usual(changed.preset, task.v, size.v, output), from: "you" }
    : read ? { v: read, from: "config" }
    : { v: usual(detects ? "none" : "imagenet", task.v, size.v, output ?? (detects && first.length !== 3 ? "detr" : null)), from: "guess" };

  const table = configNames(config);
  const found: Told<string[]> | null = changed.names ? { v: changed.names, from: "you" }
    : own.length ? { v: own, from: "file" }
    : table.length ? { v: table, from: "config" }
    : null;
  classes = classes ?? found?.v.length ?? null;
  let names = found && { v: distinct(found.v), from: found.from };
  let problem = "";
  if (names && classes && names.v.length !== classes) {
    const who = { file: "The file gives", config: "The config file gives", guess: "We have", you: "You gave" }[names.from];
    problem = `${who} ${names.v.length} names, but the model answers with ${classes}. The names are not used.`;
    names = null;
  }
  return { task, size, prep, names, classes, problem };
}

/** The lines shown as a guess: task, size, how the picture is fitted, its colours, names. */
export const guesses = (f: Facts): number =>
  [f.task, f.size, f.prep, f.prep, f.names].filter((told) => told?.from === "guess").length;

export function modelName(file: string, config: Json): string {
  const c = record(config);
  const stem = /^model([_-]\w+)?\.onnx$/i.test(file)
    ? [c.architecture, c.model_type].find((v): v is string => typeof v === "string" && !!v.trim()) ?? "My model"
    : file.replace(/\.onnx$/i, "");
  return stem.replace(/[-_]+/g, " ").trim().slice(0, 80) || "My model";
}
