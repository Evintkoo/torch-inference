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
  /** How the picture is fitted and how its colours are scaled, each from its own source. */
  prep: { v: Prep; fit: From; colour: From };
  /** Null when the model's answers have no names. */
  names: Told<string[]> | null;
  /** How many kinds of answer the model gives; null when the file does not say. */
  classes: number | null;
  /** What was found and is not used, and why. */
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
/** The engine's label limit (MAX_CLASSES). */
export const MOST_CLASSES = 1_024;

const record = (value: Json): Record<string, unknown> =>
  value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, unknown>) : {};

const side = (value: unknown): number | null =>
  typeof value === "number" && Number.isInteger(value) && value >= 1 && value <= LARGEST ? value : null;

/** Height and width of a size a preprocessor config writes with both. */
const rectangle = (value: Json): [unknown, unknown] | null => {
  const size = record(value);
  return size.height !== undefined && size.width !== undefined ? [size.height, size.width] : null;
};

/** A side from any of the shapes a preprocessor config writes a size in. */
function sideOf(value: Json): number | null {
  if (typeof value === "number") return side(value);
  const both = rectangle(value);
  if (both) return both[0] === both[1] ? side(both[0]) : null;
  return side(record(value).shortest_edge);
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
  const next = new Map<string, number>();
  return names.map((name, i) => {
    const plain = name.replace(/\s+/g, " ").trim() || `Class ${i + 1}`;
    let out = plain;
    let n = next.get(plain) ?? 2;
    while (taken.has(out)) out = `${plain} (${n++})`;
    next.set(plain, n);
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

interface Fit {
  resize_shorter: number;
  resize_filter: string | null;
}

/** How a config says the picture is fitted; null when it does not say it. */
function configFit(pre: Record<string, unknown>, task: Task, size: number): Fit | null {
  const filter = pre.resample === 3 ? "bicubic" : pre.resample === 2 ? "triangle" : null;
  const fit = (shorter: number): Fit | null =>
    // a detector's boxes allow no crop; the engine takes 0, or from the input side up to its largest
    shorter !== 0 && (task === "detection" || shorter < size || shorter > LARGEST) ? null
      : { resize_shorter: shorter, resize_filter: filter };
  if (pre.do_resize === false || pre.do_center_crop === false) return fit(0);
  if (pre.do_center_crop === true) {
    const shorter = sideOf(pre.size);
    return pre.crop_size !== undefined && sideOf(pre.crop_size) && shorter ? fit(shorter) : null;
  }
  const share = typeof pre.crop_pct === "number" && pre.crop_pct > 0 && pre.crop_pct <= 1 ? pre.crop_pct : null;
  const edge = record(pre.size).shortest_edge;
  if (typeof edge === "number" && share) return fit(edge < 384 ? Math.round(size / share) : 0);
  if (typeof pre.size === "number" && share) return fit(Math.round(size / share));
  const both = rectangle(pre.size);
  return both && side(both[0]) && both[0] === both[1] ? fit(0) : null;
}

interface Colour {
  image_mean: number[];
  image_std: number[];
}

/**
 * How a config says colours are scaled. The engine divides a pixel by 255, then
 * takes the mean away and divides by the deviation, so another scale or an offset
 * is written into those two, which gives the same numbers.
 */
function configColour(pre: Record<string, unknown>): { colour: Colour | null; problem: string } {
  const rescales = pre.do_rescale !== false;
  const factor = rescales ? pre.rescale_factor ?? 1 / 255 : 1;
  const offset = rescales && pre.rescale_offset === true ? 1 : 0;
  const times = typeof factor === "number" ? 255 * factor : NaN;
  const plain = Math.abs(times - 1) < 1e-6 && !offset;
  const listed = three(pre.image_mean, -Infinity) && three(pre.image_std, 0);
  const normalizes = pre.do_normalize !== false && listed;
  const stated = pre.do_normalize === false || normalizes;
  if (!(times > 0 && Number.isFinite(times)) || (!plain && !stated)) {
    const problem = "The config files have a colour scale of their own, which could not be used.";
    return { colour: null, problem: pre.rescale_factor !== undefined || offset || !rescales ? problem : "" };
  }
  if (!stated) return { colour: null, problem: "" };
  if (!normalizes && plain) return { colour: { image_mean: [], image_std: [] }, problem: "" };
  const mean = normalizes ? (pre.image_mean as number[]) : [0, 0, 0];
  const std = normalizes ? (pre.image_std as number[]) : [1, 1, 1];
  const exact = (value: number) => (plain ? value : Number(value.toFixed(10)));
  return {
    colour: { image_mean: mean.map((m) => exact((offset + m) / times)), image_std: std.map((s) => exact(s / times)) },
    problem: "",
  };
}

/** Why this picture input cannot be fed, or "". */
function inputRefusal([, channels, height, width]: (number | null)[]): string {
  if (channels !== 3 && channels !== 1 && channels !== 4 && (width === 1 || width === 3 || width === 4)) {
    return "This model reads pictures with the colours last (1 × side × side × channels), an order the engine does not read.";
  }
  if (channels !== null && channels !== 3) {
    return `This model reads pictures with ${channels} colour channel${channels === 1 ? "" : "s"}. Serve can only add models that read three.`;
  }
  return height && width && height !== width ? NOT_SQUARE : "";
}

const NOT_SQUARE = "This model does not read a square picture, which is the only kind Serve can prepare.";

export function describeModel(model: OnnxInfo, config: Json, pre: Json, changed: Changes = {}): Facts | { refused: string } {
  const picture = model.inputs.find((i) => i.shape.length === 4);
  if (!picture) return { refused: "This model does not read pictures." };
  const refused = inputRefusal(picture.shape);
  if (refused) return { refused };
  const height = picture.shape[2];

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
  if (classes && classes > MOST_CLASSES) {
    return { refused: `This model gives ${classes.toLocaleString("en-US")} kinds of answer; the engine takes at most 1,024.` };
  }
  if (changed.task) task = { v: changed.task, from: "you" };

  const settings = record(pre);
  const stated = Number(/\d+/.exec(meta.imgsz ?? "")?.[0]);
  const fixed: Told<number> | null = side(height) ? { v: height!, from: "file" } : side(stated) ? { v: stated, from: "file" } : null;
  // the config's size counts only where the file leaves it open
  const written = settings.crop_size ?? settings.size;
  const both = rectangle(written);
  if (!fixed && both && both[0] !== both[1]) return { refused: NOT_SQUARE };
  const configured = sideOf(settings.crop_size) ?? sideOf(settings.size);
  const detects = task.v === "detection";
  const size: Told<number> = changed.size ? { v: changed.size, from: "you" }
    : fixed ?? (configured ? { v: configured, from: "config" } : { v: detects ? 640 : 224, from: "guess" });

  const answers = output ?? (detects && first.length !== 3 ? "detr" : null);
  const assumed = changed.preset ? usual(changed.preset, task.v, size.v, output) : usual(detects ? "none" : "imagenet", task.v, size.v, answers);
  const fit = changed.preset ? null : configFit(settings, task.v, size.v);
  const scale = changed.preset ? { colour: null, problem: "" } : configColour(settings);
  const prep = {
    v: {
      ...assumed,
      ...(fit && { resize_shorter: fit.resize_shorter, resize_filter: fit.resize_filter ?? assumed.resize_filter }),
      ...scale.colour,
    } as Prep,
    fit: (changed.preset ? "you" : fit ? "config" : "guess") as From,
    colour: (changed.preset ? "you" : scale.colour ? "config" : "guess") as From,
  };

  const table = configNames(config);
  const found: Told<string[]> | null = changed.names ? { v: changed.names, from: "you" }
    : own.length ? { v: own, from: "file" }
    : table.length ? { v: table, from: "config" }
    : null;
  let names = found && found.v.length <= MOST_CLASSES ? { v: distinct(found.v), from: found.from } : null;
  classes = classes ?? names?.v.length ?? null;
  let problem = "";
  if (found && (found.v.length > MOST_CLASSES || (classes && found.v.length !== classes))) {
    const who = { file: "The file gives", config: "The config file gives", guess: "We have", you: "You gave" }[found.from];
    const count = found.v.length.toLocaleString("en-US");
    problem = found.v.length > MOST_CLASSES
      ? `${who} ${count} names, more than the 1,024 the engine takes. The names are not used.`
      : `${who} ${count} names, but the model answers with ${classes}. The names are not used.`;
    names = null;
  }
  return { task, size, prep, names, classes, problem: [problem, scale.problem].filter(Boolean).join(" ") };
}

/** The lines shown as a guess: task, size, how the picture is fitted, its colours, names. */
export const guesses = (f: Facts): number =>
  [f.task.from, f.size.from, f.prep.fit, f.prep.colour, f.names?.from].filter((from) => from === "guess").length;

export function modelName(file: string, config: Json): string {
  const c = record(config);
  const stem = /^model([_-]\w+)?\.onnx$/i.test(file)
    ? [c.architecture, c.model_type].find((v): v is string => typeof v === "string" && !!v.trim()) ?? "My model"
    : file.replace(/\.onnx$/i, "");
  return stem.replace(/[-_]+/g, " ").trim().slice(0, 80) || "My model";
}
