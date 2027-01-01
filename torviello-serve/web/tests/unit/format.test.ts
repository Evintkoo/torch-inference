// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { bytes, device, memory, ms, percent, webAddress } from "../../src/format";
import { address, parse } from "../../src/route";

test("sizes are decimal, and unknown is said, never 0", () => {
  expect([bytes(15_086_122), bytes(1_200_000_000), bytes(2_400_000), bytes(900), bytes(null)])
    .toEqual(["15 MB", "1.2 GB", "2.4 MB", "1 KB", "not known"]);
});

test("memory is 1,024-based, as the computer is sold", () => {
  expect([memory(25_769_803_776), memory(8_582_299_648), memory(59_768_832), memory(900), memory(null)])
    .toEqual(["24 GB", "8 GB", "57 MB", "1 KB", "not known"]);
  expect(bytes(25_769_803_776)).toBe("26 GB");
});

test("a device is named in plain words, an unknown one as it is", () => {
  expect(["cpu", "coreml", "metal", "vulkan", "npu9", "constructor", null].map(device))
    .toEqual(["Processor", "Neural Engine", "Graphics processor", "Graphics processor", "npu9", "constructor", "not known"]);
});

test("shares and times", () => {
  expect([percent(0.82), percent(0.004), percent(1)]).toEqual(["82%", "under 1%", "100%"]);
  expect([ms(9), ms(0), ms(1234)]).toEqual(["9 ms", "under 1 ms", "1,234 ms"]);
});

test("only a web address becomes a link", () => {
  expect(webAddress("https://example.org/l")).toBe("https://example.org/l");
  expect(webAddress("javascript:alert(1)")).toBeNull();
  expect(webAddress("not an address")).toBeNull();
});

test("each place has its own address, and anything else is the Playground", () => {
  expect(parse("#/models")).toEqual({ tab: "models", model: "" });
  expect(parse("#/playground/a%20b")).toEqual({ tab: "playground", model: "a b" });
  expect(address("playground", "a b")).toBe("#/playground/a%20b");
  expect(parse("#/logs")).toEqual({ tab: "logs", model: "" });
  expect(parse("#/activity/dfine")).toEqual({ tab: "activity", model: "dfine" });
  for (const hash of ["", "#", "#/nowhere", "#/playground/%E0%A4"]) expect(parse(hash)).toEqual({ tab: "playground", model: "" });
});
