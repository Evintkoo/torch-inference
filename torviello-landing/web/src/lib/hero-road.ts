// Copyright (c) 2026 Torviello.
// The hero's 3D asset, as data: a road that bends away into the distance, the
// lanes of light that flow along it (each one a request on its way through the
// engine), the fence posts on one side and the lamps on the other. Everything
// is generated from one seed, so the asset is identical on every load, and it
// is plain numbers so it is tested without WebGL. hero-scene.ts turns it into
// meshes.

export interface Vec3 {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

/** Deterministic 32-bit generator (mulberry32): the same seed gives the same asset. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Control points of the road centre line, near the camera first, bending away to the left. */
export function roadPoints(): readonly Vec3[] {
  return [
    { x: 1.0, y: 0, z: 10 },
    { x: 0.4, y: 0, z: 3 },
    { x: -0.9, y: 0, z: -7 },
    { x: -3.6, y: 0, z: -19 },
    { x: -8.0, y: 0, z: -33 },
    { x: -13.5, y: 0, z: -47 },
    { x: -19.5, y: 0, z: -62 },
  ];
}

export const ROAD_WIDTH = 4.4;

export interface Lane {
  /** Sideways offset from the centre line, in road units (road is ROAD_WIDTH wide). */
  readonly lateral: number;
  readonly height: number;
  /** Tube radius of the light core. */
  readonly radius: number;
  /** How fast its pulses travel and how many fit along the road. */
  readonly speed: number;
  readonly cycles: number;
  readonly phase: number;
  /** 0 = orange, 1 = warm white. */
  readonly warmth: number;
}

/** The lanes of light: dense near the middle of the road, sparse toward the edges. */
export function lanes(count: number, seed: number): readonly Lane[] {
  const next = rng(seed);
  return Array.from({ length: count }, () => {
    const edge = next() * 2 - 1;
    const lateral = Math.sign(edge) * Math.abs(edge) ** 1.6 * (ROAD_WIDTH / 2 - 0.15);
    return {
      lateral,
      height: 0.02 + next() * 0.16,
      radius: 0.012 + next() * 0.03,
      speed: 0.05 + next() * 0.09,
      cycles: 2 + next() * 4,
      phase: next(),
      warmth: next() ** 2,
    };
  });
}

export interface Post {
  /** Position along the road as 0 (near) to 1 (far), and the offset from the centre line. */
  readonly along: number;
  readonly lateral: number;
  readonly height: number;
}

/** Fence posts on the right edge, evenly spaced with a little jitter in height. */
export function fencePosts(count: number, seed: number): readonly Post[] {
  const next = rng(seed);
  return Array.from({ length: count }, (_, i) => ({
    along: (i + 0.5) / count,
    lateral: ROAD_WIDTH / 2 + 0.55,
    height: 0.5 + next() * 0.12,
  }));
}

/** Street lamps on the left edge: where the soft round glows sit. */
export function lamps(count: number, seed: number): readonly Post[] {
  const next = rng(seed);
  return Array.from({ length: count }, (_, i) => ({
    along: (i + 0.5 + (next() - 0.5) * 0.3) / count,
    lateral: -(ROAD_WIDTH / 2 + 0.9),
    height: 1.9 + next() * 0.3,
  }));
}
