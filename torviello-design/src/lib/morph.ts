// Copyright (c) 2026 Torviello.
// Shape morphing without a library: every outline is resampled to the same
// number of points, so any shape can turn into any other by moving points.
export type Point = readonly [number, number];

/** How a shape is painted; every field is a number so it can be mixed too. */
export interface Paint {
  /** 0 is the text colour, 1 the accent. */
  accent: number;
  fill: number;
  stroke: number;
  width: number;
}

export interface Shape {
  outline: readonly Point[];
  paint: Paint;
}

export interface Piece {
  from: Shape;
  to: Shape;
}

const POINTS = 96;

/** `count` points at equal distances along a closed outline, from its first point. */
export function resample(outline: readonly Point[], count = POINTS): Point[] {
  const ends = outline.map((_, i) => outline[(i + 1) % outline.length]!);
  const lengths = outline.map(([x, y], i) => Math.hypot(ends[i]![0] - x, ends[i]![1] - y));
  const total = lengths.reduce((sum, length) => sum + length, 0);
  let side = 0;
  let before = 0;
  return Array.from({ length: count }, (_, i) => {
    const at = (total * i) / count;
    while (side < lengths.length - 1 && before + lengths[side]! <= at) before += lengths[side++]!;
    const u = lengths[side] ? (at - before) / lengths[side]! : 0;
    const [x, y] = outline[side]!;
    return [x + (ends[side]![0] - x) * u, y + (ends[side]![1] - y) * u] as const;
  });
}

/** A rounded rectangle, clockwise from the top left corner; a circle is one with r = w / 2. */
export function roundRect(x: number, y: number, w: number, h: number, r = 0): Point[] {
  const centres = [[x + r, y + r], [x + w - r, y + r], [x + w - r, y + h - r], [x + r, y + h - r]] as const;
  return centres.flatMap(([cx, cy], corner) =>
    Array.from({ length: r > 0 ? 7 : 1 }, (_, i) => {
      const angle = Math.PI * (1 + corner / 2 + i / 12);
      return [cx + r * Math.cos(angle), cy + r * Math.sin(angle)] as const;
    }),
  );
}

const mix = (a: number, b: number, u: number): number => a + (b - a) * u;

export interface Frame {
  d: string;
  paint: Paint;
  opacity: number;
}

const STAGGER = 0.35;

/** Piece `index` of `count` at time t (0..1). Pieces leave one after another and
    squeeze towards the height `through`, where the arrow is, on their way. */
export function morphAt({ from, to }: Piece, t: number, index: number, count: number, through: number): Frame {
  const start = count > 1 ? (STAGGER * index) / (count - 1) : 0;
  const u = Math.min(1, Math.max(0, (t - start) / (1 - STAGGER)));
  const eased = u < 0.5 ? 4 * u ** 3 : 1 - (2 - 2 * u) ** 3 / 2;
  const squeeze = 1 - 0.55 * Math.sin(Math.PI * eased);
  const a = resample(from.outline);
  const b = resample(to.outline);
  const points = a.map(([x, y], i) => {
    const py = mix(y, b[i]![1], eased);
    return `${mix(x, b[i]![0], eased).toFixed(1)} ${(through + (py - through) * squeeze).toFixed(1)}`;
  });
  const paint = Object.fromEntries(
    (Object.keys(from.paint) as (keyof Paint)[]).map((key) => [key, mix(from.paint[key], to.paint[key], eased)]),
  ) as unknown as Paint;
  return { d: `M${points.join("L")}Z`, paint, opacity: Math.min(1, u * 8) };
}
