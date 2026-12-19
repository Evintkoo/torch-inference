// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { poseFor, shouldRenderMark } from "./hero-motion";

const base = { webgl: true, reducedMotion: false, saveData: false };

test("the mark renders only with WebGL, normal motion and no data saving", () => {
  expect(shouldRenderMark(base)).toBe(true);
  expect(shouldRenderMark({ ...base, webgl: false })).toBe(false);
  expect(shouldRenderMark({ ...base, reducedMotion: true })).toBe(false);
  expect(shouldRenderMark({ ...base, saveData: true })).toBe(false);
});

test("the pointer tilts the mark and the sway keeps it alive at rest", () => {
  expect(poseFor(1, 0, 0).yaw).toBeGreaterThan(poseFor(-1, 0, 0).yaw);
  expect(poseFor(0, 1, 0).pitch).toBeGreaterThan(poseFor(0, -1, 0).pitch);
  expect(poseFor(0, 0, 0).yaw).not.toBe(poseFor(0, 0, 3).yaw);
});

test("the pose stays inside its limits for any pointer position", () => {
  for (const value of [-50, -1, 0, 1, 50]) {
    const pose = poseFor(value, value, 1.7);
    expect(Math.abs(pose.yaw)).toBeLessThan(0.8);
    expect(Math.abs(pose.pitch)).toBeLessThan(0.4);
  }
});
