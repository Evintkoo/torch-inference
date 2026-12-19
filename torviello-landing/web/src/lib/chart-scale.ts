// Copyright (c) 2026 Torviello.
// LP-21: pure scales and ticks for the hand-drawn technical charts. A scale maps
// a measured value to a position between 0 and 1; layout turns that into pixels.

export interface Scale {
  kind: "log" | "linear";
  lo: number;
  hi: number;
  /** Position in [0, 1]; values outside the domain (and junk) are clamped. */
  pos(value: number): number;
}

const clamp01 = (n: number): number => (n < 0 ? 0 : n > 1 ? 1 : n);

export function logScale(lo: number, hi: number): Scale {
  const a = Math.log10(lo);
  const span = Math.log10(hi) - a;
  return {
    kind: "log",
    lo,
    hi,
    pos: (v) => (Number.isFinite(v) && v > 0 && span > 0 ? clamp01((Math.log10(v) - a) / span) : 0),
  };
}

export function linearScale(hi: number): Scale {
  return {
    kind: "linear",
    lo: 0,
    hi,
    pos: (v) => (Number.isFinite(v) && hi > 0 ? clamp01(v / hi) : 0),
  };
}

/** Whole decades that contain every positive finite value (one decade at least). */
export function niceLogDomain(values: readonly number[]): [number, number] {
  const ok = values.filter((v) => Number.isFinite(v) && v > 0);
  if (ok.length === 0) return [1, 10];
  const lo = Math.floor(Math.log10(Math.min(...ok)) + 1e-9);
  let hi = Math.ceil(Math.log10(Math.max(...ok)) - 1e-9);
  if (hi <= lo) hi = lo + 1;
  return [Number(`1e${lo}`), Number(`1e${hi}`)];
}

export function logTicks(lo: number, hi: number): number[] {
  const out: number[] = [];
  const first = Math.round(Math.log10(lo));
  const last = Math.round(Math.log10(hi));
  for (let k = first; k <= last; k += 1) out.push(Number(`1e${k}`));
  return out;
}

/** Round ticks from zero, the last one at or past `max`. */
export function linearTicks(max: number, target: number): { ticks: number[]; hi: number } {
  const top = Number.isFinite(max) && max > 0 ? max : 1;
  const raw = top / Math.max(1, target);
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? 10 * mag);
  const ticks: number[] = [];
  for (let v = 0; v < top + step * 0.999; v += step) ticks.push(Number(v.toPrecision(12)));
  while (ticks.length > 2 && ticks[ticks.length - 2]! >= top) ticks.pop();
  return { ticks, hi: ticks[ticks.length - 1]! };
}

export function formatTick(v: number): string {
  if (v >= 1_000_000) return `${Number((v / 1_000_000).toPrecision(3))}M`;
  if (v >= 1000) return `${Number((v / 1000).toPrecision(3))}k`;
  return String(Number(v.toPrecision(3)));
}
