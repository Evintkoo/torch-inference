// Copyright (c) 2026 Torviello.
// LP3-02, LP3-04: projection, hit testing and painting on a 2D context.
import { expect, test } from "bun:test";

import { DEFAULT_YAW, paint, partAt, partScreenCentre, project, type View } from "./engine-draw";

const palette = { graphite: "#39445a", steel: "#b7c1d3", copper: "#ff8a5b" };
const view: View = { width: 1200, height: 360, yaw: DEFAULT_YAW, spread: 1, selected: 2 };

test("separated parts sit above the four stage columns in a wide box", () => {
  for (let part = 0; part < 4; part += 1) {
    const centre = partScreenCentre(part, view);
    expect(centre.x).toBeCloseTo((part + 0.5) * 300, 0);
    expect(centre.y).toBeCloseTo(180, 0);
  }
});

test("a tall box runs the engine top to bottom in the same order", () => {
  const tall = { ...view, width: 360, height: 520 };
  const ys = [0, 1, 2, 3].map((part) => partScreenCentre(part, tall).y);
  for (let i = 1; i < 4; i += 1) expect(ys[i]!).toBeGreaterThan(ys[i - 1]!);
  expect(partScreenCentre(0, tall).x).toBeCloseTo(180, 0);
});

test("a point selects the nearest part", () => {
  expect(partAt(10, 180, view)).toBe(0);
  expect(partAt(1190, 180, view)).toBe(3);
  expect(partAt(470, 180, view)).toBe(1);
});

test("only the visible faces are drawn, inside the box, lit from the token colours", () => {
  const polygons = project(view, palette);
  expect(polygons.length).toBeGreaterThan(200);
  for (const polygon of polygons) {
    expect(polygon.fill).toMatch(/^rgb\(\d+ \d+ \d+\)$/);
    for (const [x, y] of polygon.points) {
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(view.width);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(view.height);
    }
  }
});

test("selecting a part changes what is painted", () => {
  expect(project({ ...view, selected: 0 }, palette)).not.toEqual(project(view, palette));
});

test("painting clears the box and fills each polygon once", () => {
  const calls: string[] = [];
  const context = new Proxy({} as Record<string, unknown>, {
    get: (target, key: string) => (key in target ? target[key] : () => calls.push(key)),
    set: (target, key: string, value) => ((target[key] = value), true),
  });
  const polygons = project(view, palette);
  paint(context as unknown as CanvasRenderingContext2D, polygons, view.width, view.height);
  expect(calls[0]).toBe("clearRect");
  expect(calls.filter((call) => call === "fill")).toHaveLength(polygons.length);
});
