// Copyright (c) 2026 Torviello.
// LP3-02: the hero engine as data. Four parts on one shaft, one per stage of
// the request path: the intake (Request), the gate (Admission), the finned
// core (Model) and the outlet (Result). Every solid is turned around the x
// axis. Plain numbers, so it is tested without a canvas.

export interface Vec3 {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

export type Material = "graphite" | "steel" | "copper";

export interface Face {
  /** 0..3 the stage the face belongs to; -1 the shaft between them. */
  readonly part: number;
  readonly material: Material;
  readonly points: readonly Vec3[];
  readonly normal: Vec3;
}

export const PART_COUNT = 4;
export const ASSEMBLED_GAP = 1.02;
export const SEPARATED_GAP = 2.5;
/** No solid reaches further than this from the shaft. */
export const MAX_RADIUS = 1.2;

export function partCentre(index: number, spread: number): number {
  return (index - (PART_COUNT - 1) / 2) * (ASSEMBLED_GAP + (SEPARATED_GAP - ASSEMBLED_GAP) * spread);
}

/** A ring profile: position along the shaft, outer and inner radius. */
interface Turned {
  readonly from: number;
  readonly to: number;
  readonly outerFrom: number;
  readonly outerTo: number;
  readonly inner: number;
  readonly material: Material;
  /** Buried between its neighbours: only the outer wall can ever be seen. */
  readonly wallOnly?: boolean;
}

const SEGMENTS = 28;
/** End rings are cut into bands no wider than this, so depth sorting holds. */
const BAND = 0.16;

function normalise(x: number, y: number, z: number): Vec3 {
  const length = Math.hypot(x, y, z) || 1;
  return { x: x / length, y: y / length, z: z / length };
}

const polar = (x: number, radius: number, angle: number): Vec3 => ({
  x,
  y: radius * Math.cos(angle),
  z: radius * Math.sin(angle),
});

/** Turn one profile around the shaft: outer wall, bore, and the two end rings. */
function turn(part: number, offset: number, solid: Turned, segments = SEGMENTS): Face[] {
  const faces: Face[] = [];
  const { from, to, outerFrom, outerTo, inner, material, wallOnly } = solid;
  const x0 = offset + from;
  const x1 = offset + to;
  const slope = (outerFrom - outerTo) / (to - from);
  for (let i = 0; i < segments; i += 1) {
    const a = (i / segments) * Math.PI * 2;
    const b = ((i + 1) / segments) * Math.PI * 2;
    const mid = (a + b) / 2;
    const face = (points: Vec3[], normal: Vec3): void => {
      faces.push({ part, material, points, normal });
    };
    face(
      [polar(x0, outerFrom, a), polar(x1, outerTo, a), polar(x1, outerTo, b), polar(x0, outerFrom, b)],
      normalise(slope, Math.cos(mid), Math.sin(mid)),
    );
    if (wallOnly) continue;
    if (inner > 0) {
      face(
        [polar(x0, inner, a), polar(x0, inner, b), polar(x1, inner, b), polar(x1, inner, a)],
        normalise(0, -Math.cos(mid), -Math.sin(mid)),
      );
    }
    for (const [x, outer, direction] of [[x0, outerFrom, -1], [x1, outerTo, 1]] as const) {
      const bands = Math.max(1, Math.ceil((outer - inner) / BAND));
      for (let band = 0; band < bands; band += 1) {
        const low = inner + ((outer - inner) * band) / bands;
        const high = inner + ((outer - inner) * (band + 1)) / bands;
        face([polar(x, low, a), polar(x, high, a), polar(x, high, b), polar(x, low, b)], { x: direction, y: 0, z: 0 });
      }
    }
  }
  return faces;
}

const ring = (
  from: number,
  to: number,
  outer: number,
  inner: number,
  material: Material,
): Turned => ({ from, to, outerFrom: outer, outerTo: outer, inner, material });

/** Bolt heads on a circle, on one end of a part. */
function bolts(part: number, offset: number, x: number, radius: number, count: number): Face[] {
  return Array.from({ length: count }, (_, i) => {
    const angle = (i / count) * Math.PI * 2 + Math.PI / count;
    const centre = polar(0, radius, angle);
    return turn(part, offset, ring(x, x + 0.08, 0.07, 0, "steel"), 6).map((face) => ({
      ...face,
      points: face.points.map((p) => ({ x: p.x, y: p.y + centre.y, z: p.z + centre.z })),
    }));
  }).flat();
}

/** The four parts, each built around its own centre. */
const PARTS: readonly ((part: number, at: number) => Face[])[] = [
  // Request: a flared intake with a machined lip and a port.
  (part, at) => [
    ...turn(part, at, ring(-0.5, -0.36, 1.18, 0.86, "steel")),
    ...turn(part, at, { from: -0.36, to: 0.22, outerFrom: 1.06, outerTo: 0.74, inner: 0.56, material: "graphite" }),
    ...turn(part, at, ring(0.22, 0.46, 0.8, 0.26, "steel")),
    ...turn(part, at, ring(-0.42, -0.3, 0.34, 0.14, "copper")),
    ...bolts(part, at, -0.58, 1.02, 8),
  ],
  // Admission: a gate, a toothed valve ring around a copper hub.
  (part, at) => [
    ...turn(part, at, ring(-0.24, 0.24, 1.14, 0.9, "graphite")),
    ...turn(part, at, ring(-0.32, -0.24, 1.06, 0.94, "steel")),
    ...turn(part, at, ring(-0.1, 0.1, 0.9, 0.58, "steel"), 10),
    ...turn(part, at, ring(-0.16, 0.16, 0.42, 0.14, "copper")),
    ...bolts(part, at, -0.34, 1.0, 12),
  ],
  // Model: a finned core, copper between the fins.
  (part, at) => [
    ...[-0.46, -0.24, -0.02, 0.2, 0.42].flatMap((x) =>
      turn(part, at, ring(x, x + 0.08, 1.2, 0.2, "graphite")),
    ),
    ...[-0.38, -0.16, 0.06, 0.28].flatMap((x) =>
      turn(part, at, { ...ring(x, x + 0.14, 1.1, 0.2, "copper"), wallOnly: true }),
    ),
    ...turn(part, at, ring(0.5, 0.58, 0.6, 0.22, "steel")),
    ...turn(part, at, ring(-0.54, -0.46, 0.6, 0.22, "steel")),
  ],
  // Result: a nozzle that opens into one flange.
  (part, at) => [
    ...turn(part, at, ring(-0.46, -0.28, 0.84, 0.24, "steel")),
    ...turn(part, at, { from: -0.28, to: 0.3, outerFrom: 0.66, outerTo: 0.98, inner: 0.46, material: "graphite" }),
    ...turn(part, at, ring(0.3, 0.46, 1.14, 0.66, "steel")),
    ...turn(part, at, ring(0.46, 0.52, 0.66, 0.5, "copper")),
    ...bolts(part, at, 0.46, 0.96, 8),
  ],
];

export function buildEngine(spread: number): readonly Face[] {
  const faces = PARTS.flatMap((build, part) => build(part, partCentre(part, spread)));
  // The shaft, in short pieces so depth sorting stays right between the parts.
  const start = partCentre(0, spread);
  const end = partCentre(PART_COUNT - 1, spread);
  const pieces = 24;
  const step = (end - start) / pieces;
  for (let i = 0; i < pieces; i += 1) {
    faces.push(...turn(-1, start + i * step, ring(0, step, 0.09, 0, "copper"), 8));
  }
  return faces;
}
