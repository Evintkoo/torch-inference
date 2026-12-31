// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { anyPlace, overlaps, placeLabels, shorten } from "../../../../torviello-design/src/lib/labels";

const picture = { width: 400, height: 300 };
const box = (x: number, y: number, width = 100, height = 80) => ({ x, y, width, height });

test("a label moves to the other corner, inside the bottom, below, then above its box", () => {
  const same = Array.from({ length: 9 }, () => box(50, 100));
  const at = placeLabels(same, same.map(() => 40), 16, picture).map((p) => p && [p.x, p.y]);
  expect(at).toEqual([[50, 100], [110, 100], [50, 164], [110, 164], [50, 180], [110, 180], [50, 84], [110, 84], null]);
});

test("a place outside the picture is no place, and one asked for is moved inside", () => {
  const low = box(350, 290, 40, 10);
  expect(placeLabels([low], [80], 16, picture)).toEqual([{ x: 310, y: 284, width: 80, height: 16 }]);
  expect(placeLabels([low], [500], 16, picture)).toEqual([null]);
  expect(anyPlace(low, 500, 16, picture)).toMatchObject({ x: 0, y: 284 });
  expect(anyPlace(low, 80, 16, picture)).toEqual({ x: 310, y: 284, width: 80, height: 16 });
});

test("300 boxes are placed with no label over another, well within one frame's time", () => {
  const many = Array.from({ length: 300 }, (_, i) => box((i * 37) % 300, (i * 53) % 220, 60, 50));
  const widths = many.map(() => 70);
  const began = performance.now();
  const placed = placeLabels(many, widths, 16, picture).filter((p) => p !== null);
  expect(performance.now() - began).toBeLessThan(50);
  expect(placed.length).toBeGreaterThan(10);
  expect(placed.some((a, i) => placed.slice(i + 1).some((b) => overlaps(a, b)))).toBe(false);
});

test("a box that ends at the picture's edge keeps its label, whatever the rounding", () => {
  // as scaled from a picture 200 wide: the right side comes out a hair past 856
  const edge = box(180 * (856 / 200), 40 * 4.28, 20 * (856 / 200), 30 * 4.28);
  expect(edge.x + edge.width - 107 + 107).toBeGreaterThanOrEqual(856);
  expect(placeLabels([edge], [107], 20, { width: 856, height: 428 })[0]).not.toBeNull();
  const past = { width: 856, height: 428 };
  expect(placeLabels([{ x: 0.1 * 3 - 0.3, y: 0.3 - 0.1 * 3, width: 50, height: 40 }], [60], 20, past)[0]).not.toBeNull();
});

test("a label too long is cut in its name, never in what follows it", () => {
  const fits = (words: string) => Array.from(words).length <= 12;
  expect(shorten("cat 90%", "90%", fits)).toBe("cat 90%");
  expect(shorten("very long name of a class under 1%", "under 1%", fits)).toBe("ve… under 1%");
  expect(shorten("abcdefghijklmnop", "", fits)).toBe("abcdefghijk…");
  expect(shorten("🐈🐈🐈🐈🐈🐈🐈🐈🐈🐈 90%", "90%", fits)).toBe("🐈🐈🐈🐈🐈🐈🐈… 90%");
  expect(shorten("anything 90%", "90%", () => false)).toBe("… 90%");
});

test("a label too long for either corner slides along its box until it is inside", () => {
  expect(placeLabels([box(150, 100)], [380], 16, picture)).toEqual([{ x: 20, y: 100, width: 380, height: 16 }]);
  expect(placeLabels([box(250, 100)], [400], 16, picture)).toEqual([{ x: 0, y: 100, width: 400, height: 16 }]);
});
