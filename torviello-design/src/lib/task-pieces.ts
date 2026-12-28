// Copyright (c) 2026 Torviello.
// The numbers behind the four task pictures, and which part of the input
// becomes which part of the output when the picture morphs.
import { roundRect, type Paint, type Piece, type Point, type Shape } from "./morph";

export type Task = "classify" | "detect" | "stt" | "tts";

/** Where the output starts, and the height of the arrow between the two. */
export const OUT = 234;
export const MIDDLE = 48;

export const wave = Array.from({ length: 19 }, (_, i) => Math.round(8 + 64 * Math.abs(Math.sin((i + 2) * 0.55) * Math.cos(i * 0.21))));
export const ranks = [168, 92, 54, 30];
export const lines = [156, 132, 168, 96];
export const boxes = [
  { x: 254, y: 19, width: 28, height: 28 },
  { x: 296, y: 34, width: 54, height: 50 },
];

const soft: Paint = { accent: 0, fill: 0.35, stroke: 0, width: 0 };
const accent: Paint = { accent: 1, fill: 1, stroke: 0, width: 0 };
const frame: Paint = { accent: 0, fill: 0, stroke: 0.35, width: 1.5 };
const box: Paint = { accent: 1, fill: 0, stroke: 1, width: 2.5 };

const shape = (outline: Point[], paint: Paint): Shape => ({ outline, paint });

/** The parts of the photo drawn at `x`: its frame, the sun and the two peaks. */
function photo(x: number) {
  const at = (points: Point[]): Point[] => points.map(([px, py]) => [px + x, py + 8]);
  return {
    frame: shape(roundRect(x, 8, 132, 80, 6), frame),
    sun: shape(roundRect(x + 25, 23, 18, 18, 9), soft),
    left: shape(at([[10, 70], [46, 38], [68, 58], [68, 70]]), soft),
    right: shape(at([[68, 70], [68, 58], [90, 30], [122, 70]]), soft),
  };
}

const waveAt = (x: number): Shape[] => wave.map((h, i) => shape(roundRect(x + i * 9, MIDDLE - h / 2, 5, h, 2), accent));

/** The text lines cut into one block per wave bar, in reading order. */
function wordsAt(x: number): Shape[] {
  const perLine = Math.ceil(wave.length / lines.length);
  return wave.map((_, i) => {
    const line = Math.floor(i / perLine);
    const width = lines[line]! / Math.min(perLine, wave.length - line * perLine);
    return shape(roundRect(x + (i % perLine) * width, 16 + line * 19, width, 7, 1), soft);
  });
}

const pair = (from: Shape[], to: Shape[]): Piece[] => from.map((one, i) => ({ from: one, to: to[i]! }));

export function piecesOf(task: Task): Piece[] {
  if (task === "stt") return pair(waveAt(0), wordsAt(OUT));
  if (task === "tts") return pair(wordsAt(0), waveAt(OUT));
  const from = photo(0);
  if (task === "classify") {
    const bars = ranks.map((w, i) => shape(roundRect(OUT, 16 + i * 19, w, 9, 4.5), i === 0 ? accent : soft));
    return pair([from.frame, from.right, from.left, from.sun], bars);
  }
  const to = photo(OUT);
  const found = boxes.map((b) => shape(roundRect(b.x, b.y, b.width, b.height, 3), box));
  return pair([from.frame, from.sun, from.left, from.right, from.sun, from.right], [to.frame, to.sun, to.left, to.right, ...found]);
}
