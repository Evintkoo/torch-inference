// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { coverFit, distanceFor } from "./hero-fit";

test("a stage narrower than the image is covered by height, a wider one by width", () => {
  const narrow = coverFit(2.6, 1.5, 0);
  expect(narrow.visibleHeight).toBeCloseTo(2, 6);
  const wide = coverFit(2.6, 4, 0);
  expect(wide.visibleHeight).toBeCloseTo((2 * 2.6) / 4, 6);
});

test("the margin keeps part of the image outside the frame for the parallax", () => {
  expect(coverFit(2.6, 2.6, 0.1).visibleHeight).toBeCloseTo(1.8, 6);
  expect(coverFit(2.6, 2.6, 5).visibleHeight).toBeCloseTo(1, 6);
  expect(coverFit(2.6, 2.6, -1).visibleHeight).toBeCloseTo(2, 6);
});

test("the plane keeps the image proportions", () => {
  const fit = coverFit(1600 / 617, 2.67, 0.1);
  expect(fit.width / fit.height).toBeCloseTo(1600 / 617, 6);
});

test("the camera stands farther for a taller visible area and for a narrower field of view", () => {
  expect(distanceFor(2, 30)).toBeGreaterThan(distanceFor(1, 30));
  expect(distanceFor(2, 20)).toBeGreaterThan(distanceFor(2, 40));
  expect(distanceFor(2, 90)).toBeCloseTo(1, 6);
});

test("non-positive aspect ratios are refused", () => {
  expect(() => coverFit(0, 2, 0.1)).toThrow(RangeError);
  expect(() => coverFit(2, Number.NaN, 0.1)).toThrow(RangeError);
});
