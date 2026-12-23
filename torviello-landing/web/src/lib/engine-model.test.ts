// Copyright (c) 2026 Torviello.
// LP3-02: the exploded engine is data, tested without a canvas.
import { expect, test } from "bun:test";

import { buildEngine, partCentre, PART_COUNT } from "./engine-model";

test("there are four parts, one per request stage, plus the shared shaft", () => {
  expect(PART_COUNT).toBe(4);
  const parts = new Set(buildEngine(1).map((face) => face.part));
  expect([...parts].sort()).toEqual([-1, 0, 1, 2, 3]);
});

test("the same spread always gives the same faces", () => {
  expect(buildEngine(0.4)).toEqual(buildEngine(0.4));
});

test("separating moves the parts apart in request order, symmetric about the middle", () => {
  for (const spread of [0, 0.5, 1]) {
    const centres = [0, 1, 2, 3].map((index) => partCentre(index, spread));
    for (let i = 1; i < 4; i += 1) expect(centres[i]!).toBeGreaterThan(centres[i - 1]!);
    expect(centres[0]! + centres[3]!).toBeCloseTo(0);
  }
  expect(partCentre(3, 1) - partCentre(0, 1)).toBeGreaterThan((partCentre(3, 0) - partCentre(0, 0)) * 1.5);
});

test("every face is a polygon with a unit normal and a token material", () => {
  for (const face of buildEngine(1)) {
    expect(face.points.length).toBeGreaterThanOrEqual(3);
    expect(Math.hypot(face.normal.x, face.normal.y, face.normal.z)).toBeCloseTo(1);
    expect(["graphite", "steel", "copper"]).toContain(face.material);
  }
});
