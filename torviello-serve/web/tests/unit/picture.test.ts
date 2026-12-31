// Copyright (c) 2026 Torviello.
// T-WEB-3, the reading half: which files carry a rotation. The turning itself
// needs a real browser (tests/browser).
import { expect, test } from "bun:test";

import { kindOf, orientation } from "../../src/picture";
import { jpegWith, pngWith } from "../exif";

const PLAIN_JPEG = new Uint8Array([0xff, 0xd8, 0xff, 0xda, 0, 2, 0xff, 0xd9]);
const PLAIN_PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0, 0, 0, 0]);

test("tells the formats the engine reads from the others, by their first bytes", () => {
  expect([kindOf(PLAIN_JPEG), kindOf(PLAIN_PNG), kindOf(new TextEncoder().encode("GIF89a")), kindOf(new Uint8Array())])
    .toEqual(["jpeg", "png", "other", "other"]);
});

test("reads the orientation tag in both byte orders, from JPEG and PNG", () => {
  for (const little of [true, false]) {
    expect(orientation(jpegWith(PLAIN_JPEG, 6, little))).toBe(6);
    expect(orientation(pngWith(PLAIN_PNG, 8, little))).toBe(8);
  }
});

test("no tag, or a damaged one, means upright", () => {
  expect(orientation(PLAIN_JPEG)).toBe(1);
  expect(orientation(PLAIN_PNG)).toBe(1);
  expect(orientation(jpegWith(PLAIN_JPEG, 6).slice(0, 16))).toBe(1);
  expect(orientation(jpegWith(PLAIN_JPEG, 99))).toBe(1);
  expect(orientation(new Uint8Array([0xff, 0xd8, 0xff, 0xe1, 0, 0]))).toBe(1);
});
