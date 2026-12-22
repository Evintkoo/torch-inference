// Copyright (c) 2026 Torviello.
// LP3-06: one separation on load, none under reduced motion.
import { expect, test } from "bun:test";

import { initialSpread, spreadAt } from "./engine-motion";

test("reduced motion starts separated; otherwise the engine starts assembled", () => {
  expect(initialSpread(true)).toBe(1);
  expect(initialSpread(false)).toBe(0);
});

test("the tween starts, ends and stays inside its two values", () => {
  expect(spreadAt(0, 1, 0, 900)).toBe(0);
  expect(spreadAt(0, 1, 900, 900)).toBe(1);
  expect(spreadAt(0, 1, 5000, 900)).toBe(1);
  expect(spreadAt(1, 0, 450, 900)).toBeGreaterThan(0);
  expect(spreadAt(1, 0, 450, 900)).toBeLessThan(1);
});

test("a zero duration jumps to the target", () => {
  expect(spreadAt(0, 1, 0, 0)).toBe(1);
});
