// Copyright (c) 2026 Torviello.
// The morph starts exactly on the input and ends exactly on the output.
import { expect, test } from "bun:test";

import { morphAt, resample, roundRect } from "@torviello/design/src/lib/morph";
import { MIDDLE, piecesOf } from "@torviello/design/src/lib/task-pieces";

const path = (points: readonly (readonly [number, number])[]): string =>
  `M${points.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L")}Z`;

test("resampling keeps the outline: equal steps, all on the shape", () => {
  expect(resample(roundRect(0, 0, 10, 10), 8)).toEqual([[0, 0], [5, 0], [10, 0], [10, 5], [10, 10], [5, 10], [0, 10], [0, 5]]);
});

test("every piece of every task goes from its input shape to its output shape", () => {
  for (const task of ["classify", "detect", "stt", "tts"] as const) {
    const pieces = piecesOf(task);
    for (const [i, piece] of pieces.entries()) {
      const first = morphAt(piece, 0, i, pieces.length, MIDDLE);
      const last = morphAt(piece, 1, i, pieces.length, MIDDLE);
      expect(first.d).toBe(path(resample(piece.from.outline)));
      expect(last.d).toBe(path(resample(piece.to.outline)));
      expect([first.opacity, last.opacity]).toEqual([0, 1]);
      expect(last.paint).toEqual(piece.to.paint);
    }
  }
});

test("the photo becomes four ranks, the wave becomes as many words as it has bars", () => {
  expect(piecesOf("classify").map((p) => p.to.paint.accent)).toEqual([1, 0, 0, 0]);
  expect(piecesOf("stt")).toHaveLength(19);
  expect(piecesOf("tts")).toHaveLength(19);
});
