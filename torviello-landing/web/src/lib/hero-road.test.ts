// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { fencePosts, lamps, lanes, ROAD_WIDTH, rng, roadPoints } from "./hero-road";

test("the generator is deterministic and stays in 0..1", () => {
  const a = rng(7);
  const b = rng(7);
  for (let i = 0; i < 50; i += 1) {
    const x = a();
    expect(x).toBe(b());
    expect(x).toBeGreaterThanOrEqual(0);
    expect(x).toBeLessThan(1);
  }
  expect(rng(1)()).not.toBe(rng(2)());
});

test("the road runs from the camera away into the distance", () => {
  const points = roadPoints();
  expect(points.length).toBeGreaterThanOrEqual(4);
  for (let i = 1; i < points.length; i += 1) expect(points[i]!.z).toBeLessThan(points[i - 1]!.z);
});

test("every lane lies on the road and has a visible, bounded light core", () => {
  const set = lanes(28, 11);
  expect(set).toHaveLength(28);
  for (const lane of set) {
    expect(Math.abs(lane.lateral)).toBeLessThanOrEqual(ROAD_WIDTH / 2);
    expect(lane.radius).toBeGreaterThan(0.005);
    expect(lane.radius).toBeLessThan(0.06);
    expect(lane.warmth).toBeGreaterThanOrEqual(0);
    expect(lane.warmth).toBeLessThanOrEqual(1);
  }
  expect(lanes(28, 11)).toEqual(set);
});

test("the lanes cluster toward the middle of the road", () => {
  const set = lanes(400, 3);
  const inner = set.filter((l) => Math.abs(l.lateral) < ROAD_WIDTH / 4).length;
  expect(inner).toBeGreaterThan(set.length / 2);
});

test("fence posts stand on the right, lamps on the left, both outside the road, in order along it", () => {
  const posts = fencePosts(60, 5);
  const poles = lamps(10, 9);
  expect(posts.every((p) => p.lateral > ROAD_WIDTH / 2)).toBe(true);
  expect(poles.every((p) => p.lateral < -ROAD_WIDTH / 2)).toBe(true);
  expect(posts.map((p) => p.along)).toEqual([...posts.map((p) => p.along)].sort((a, b) => a - b));
  for (const p of [...posts, ...poles]) {
    expect(p.along).toBeGreaterThan(0);
    expect(p.along).toBeLessThan(1);
  }
});
