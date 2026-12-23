// Copyright (c) 2026 Torviello.
// The assembled engine's light (TD-02): circuit traces with travelling pulses,
// rising beams and one shockwave. Painted on the drawing's canvas, additively.
const TAU = Math.PI * 2;
const EDGE = 345;

export type Point = readonly [number, number];

// One side of the board: each trace leaves the base plate, jogs 45 degrees and runs out.
export const TRACES: readonly (readonly Point[])[] = [-270, -200, -135, -70, -20, 40, 105, 170, 240, 285].map((x, i) => {
  const run = 40 + ((i * 53) % 90);
  const jog = (x < 0 ? -1 : 1) * (20 + ((i * 37) % 70));
  return [[x, EDGE], [x, EDGE + run], [x + jog, EDGE + run + Math.abs(jog)], [x + jog, 640]];
});

/** How bright the light is: dim while the layers are apart, full once assembled. */
export function lightPower(gap: number): number {
  return 0.16 + 0.84 * (1 - Math.min(1, Math.max(0, gap))) ** 2;
}

/** The point a fraction `u` (0..1) of the way along a polyline. */
export function pointAlong(path: readonly Point[], u: number): Point {
  const lengths = path.slice(1).map((p, i) => Math.hypot(p[0] - path[i]![0], p[1] - path[i]![1]));
  let left = u * lengths.reduce((sum, length) => sum + length, 0);
  for (const [i, length] of lengths.entries()) {
    const [x, y] = path[i]!;
    const [X, Y] = path[i + 1]!;
    if (left <= length) return [x + ((X - x) * left) / length, y + ((Y - y) * left) / length];
    left -= length;
  }
  return path[path.length - 1]!;
}

/** Traces on the board under the engine; call with the context set to that plane. */
export function drawBoard(c: CanvasRenderingContext2D, power: number, time: number, flash: number): void {
  c.save();
  c.globalCompositeOperation = "lighter";
  const fade = c.createRadialGradient(0, 0, 260, 0, 0, 600);
  fade.addColorStop(0, "#ffd9c4");
  fade.addColorStop(0.45, "#ff713f");
  fade.addColorStop(0.8, "#c2410c");
  fade.addColorStop(1, "#c2410c00");
  for (let side = 0; side < 4; side += 1) {
    c.rotate(TAU / 4);
    for (const [i, path] of TRACES.entries()) {
      c.beginPath();
      for (const [x, y] of path) c.lineTo(x, y);
      c.strokeStyle = fade;
      c.globalAlpha = 0.18 * power;
      c.lineWidth = 9;
      c.stroke();
      c.globalAlpha = 0.85 * power;
      c.lineWidth = 2;
      c.stroke();
      const u = (time * (0.22 + (i % 3) * 0.07) + i * 0.37 + side * 0.21) % 1;
      const [x, y] = pointAlong(path, u);
      c.fillStyle = "#fff4ec";
      c.globalAlpha = power * (1 - u);
      c.fillRect(x - 4, y - 4, 8, 8);
      c.globalAlpha = power * (1 - u) * 0.25;
      c.fillRect(x - 10, y - 10, 20, 20);
    }
  }
  if (flash > 0 && flash < 1) {
    c.globalAlpha = (1 - flash) ** 2;
    c.strokeStyle = "#ffc2a3";
    c.lineWidth = 4 + 18 * (1 - flash);
    c.beginPath();
    c.arc(0, 0, 200 + 400 * flash, 0, TAU);
    c.stroke();
  }
  c.restore();
}

/** Beams and sparks rising from the cover, whose centre sits at screen (600, y). */
export function drawBeams(c: CanvasRenderingContext2D, y: number, yaw: number, power: number, time: number): void {
  c.save();
  c.resetTransform();
  c.globalCompositeOperation = "lighter";
  for (let i = 0; i < 11; i += 1) {
    const angle = yaw + (i * TAU) / 11;
    const radius = 150 + ((i * 71) % 130);
    const x = 600 + radius * Math.cos(angle);
    const foot = y + radius * 0.49 * Math.sin(angle);
    const height = (230 + ((i * 97) % 170)) * (0.85 + 0.15 * Math.sin(time * 1.7 + i * 2.1));
    const beam = c.createLinearGradient(0, foot, 0, foot - height);
    beam.addColorStop(0, i % 3 ? "#ff713f" : "#f6f5f1");
    beam.addColorStop(1, "#ff713f00");
    c.fillStyle = beam;
    c.globalAlpha = 0.1 * power;
    c.fillRect(x - 9, foot - height, 18, height);
    c.globalAlpha = 0.6 * power;
    c.fillRect(x - 1, foot - height, 2, height);
    for (let j = 0; j < 3; j += 1) {
      const u = (time * 0.3 + j / 3 + i * 0.13) % 1;
      c.globalAlpha = power * (1 - u);
      c.fillStyle = "#fff4ec";
      c.fillRect(x - 2 + 7 * Math.sin(i + j * 4), foot - u * height, 4, 4);
    }
  }
  c.restore();
}
