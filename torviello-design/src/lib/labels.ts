// Copyright (c) 2026 Torviello.
// Where the labels of boxes on a picture go so that none covers another. All in
// the pixels the picture is shown at; nothing here reads the page.

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const overlaps = (a: Rect, b: Rect): boolean =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

/** The places beside `box`, best first: a top corner, the other one, inside the
    bottom, below, above. A box in the right half starts at its right corner, so
    that the label grows away from the picture's edge. Last, for a label too long
    for either corner, the same rows slid along until they are inside. */
function places(box: Rect, width: number, height: number, picture: number): Rect[] {
  const left = box.x;
  const right = box.x + box.width - width;
  const sides = box.x + box.width / 2 > picture / 2 ? [right, left] : [left, right];
  const rows = [box.y, box.y + box.height - height, box.y + box.height, box.y - height];
  const slid = Math.max(0, Math.min(sides[0]!, picture - width));
  return [...rows.flatMap((y) => sides.map((x) => ({ x, y, width, height }))), ...rows.map((y) => ({ x: slid, y, width, height }))];
}

/** Scaling can leave a box that ends at the picture's edge a hair outside it. */
const HAIR = 0.5;
const inside = (p: Rect, picture: { width: number; height: number }): boolean =>
  p.x >= -HAIR && p.y >= -HAIR && p.x + p.width <= picture.width + HAIR && p.y + p.height <= picture.height + HAIR;

/** One place per box, taken in the order given; null where none is free. */
export function placeLabels(
  boxes: readonly Rect[],
  widths: readonly number[],
  height: number,
  picture: { width: number; height: number },
): (Rect | null)[] {
  const taken: Rect[] = [];
  return boxes.map((box, i) => {
    const free = places(box, widths[i]!, height, picture.width).find(
      (p) => inside(p, picture) && !taken.some((t) => overlaps(p, t)),
    );
    if (free) taken.push(free);
    return free ?? null;
  });
}

/** Where a label that found no place is shown while it is asked for: its first
    place, moved inside the picture. */
export function anyPlace(box: Rect, width: number, height: number, picture: { width: number; height: number }): Rect {
  const first = places(box, width, height, picture.width)[0]!;
  const held = (at: number, size: number, whole: number) => Math.max(0, Math.min(at, whole - size));
  return { ...first, x: held(first.x, width, picture.width), y: held(first.y, height, picture.height) };
}

/** `label` cut down until it fits, keeping `tail`, its last part, whole. */
export function shorten(label: string, tail: string, fits: (words: string) => boolean): string {
  if (fits(label)) return label;
  const kept = tail && label.endsWith(tail) ? tail : "";
  // by code points, so that no character is cut in two
  const name = Array.from(label.slice(0, label.length - kept.length).trimEnd());
  const cut = (length: number) => `${name.slice(0, length).join("").trimEnd()}…${kept ? ` ${kept}` : ""}`;
  let [low, high] = [0, name.length];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (fits(cut(middle))) low = middle;
    else high = middle - 1;
  }
  return cut(low);
}
