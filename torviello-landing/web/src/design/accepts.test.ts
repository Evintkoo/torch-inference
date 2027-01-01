// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { accepts } from "@torviello/design/src/lib/accepts";

const file = (name: string, type = "") => new File(["x"], name, { type });

test("matches extensions, exact types and type families like a file input does", () => {
  expect(accepts(".onnx", file("Net.ONNX"))).toBe(true);
  expect(accepts(".onnx", file("net.onnx.txt"))).toBe(false);
  expect(accepts("image/png, image/jpeg", file("a.png", "image/png"))).toBe(true);
  expect(accepts("image/png", file("a.gif", "image/gif"))).toBe(false);
  expect(accepts("image/*", file("a.webp", "image/webp"))).toBe(true);
  expect(accepts("image/*", file("a.wav", "audio/wav"))).toBe(false);
  expect(accepts("image/*", file("unknown"))).toBe(false);
  expect(accepts("", file("anything"))).toBe(true);
});
