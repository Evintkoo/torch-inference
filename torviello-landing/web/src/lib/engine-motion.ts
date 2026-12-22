// Copyright (c) 2026 Torviello.
// LP3-06: the engine separates once on load; under reduced motion it is
// already separated and nothing tweens.

export const SEPARATE_MS = 1100;

export const initialSpread = (reducedMotion: boolean): number => (reducedMotion ? 1 : 0);

/** Ease in and out between two spreads. */
export function spreadAt(from: number, to: number, elapsedMs: number, durationMs: number): number {
  const t = durationMs <= 0 ? 1 : Math.min(1, Math.max(0, elapsedMs / durationMs));
  const eased = t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2;
  return from + (to - from) * eased;
}
