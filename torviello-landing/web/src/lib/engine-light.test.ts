// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { lightPower, pointAlong, TRACES } from "./engine-light";

test("the light is dim while the layers are apart and full once assembled", () => {
  expect(lightPower(1)).toBeCloseTo(0.16);
  expect(lightPower(0)).toBeCloseTo(1);
  expect(lightPower(0.5)).toBeGreaterThan(lightPower(1));
});

test("a pulse travels its trace from the plate to the end", () => {
  const path = [[0, 0], [10, 0], [10, 30]] as const;
  expect(pointAlong(path, 0)).toEqual([0, 0]);
  expect(pointAlong(path, 0.5)).toEqual([10, 10]);
  expect(pointAlong(path, 1)).toEqual([10, 30]);
  for (const trace of TRACES) expect(pointAlong(trace, 1)[1]).toBeCloseTo(640);
});
