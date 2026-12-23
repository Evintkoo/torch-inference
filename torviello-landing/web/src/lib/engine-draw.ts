// Copyright (c) 2026 Torviello.
// LP3-04: the engine on a plain 2D canvas, no WebGL. An orthographic camera
// turns the model, hidden faces are dropped, the rest are painted far to near
// and lit from one direction. A tall box runs the shaft top to bottom.
import { buildEngine, MAX_RADIUS, PART_COUNT, partCentre, SEPARATED_GAP, type Material, type Vec3 } from "./engine-model";

export const DEFAULT_YAW = 0.5;
const PITCH = 0.2;

export interface View {
  readonly width: number;
  readonly height: number;
  /** Turn about the upright axis, radians. */
  readonly yaw: number;
  /** 0 assembled .. 1 separated. */
  readonly spread: number;
  /** The highlighted part, 0..3. */
  readonly selected: number;
}

export type Palette = Readonly<Record<Material, string>>;

export interface Polygon {
  readonly points: readonly (readonly [number, number])[];
  readonly fill: string;
}

const isTall = (view: View): boolean => view.height > view.width;

/**
 * Pixels per model unit. When there is room, separated parts land on the
 * centres of four equal columns (above their stage buttons); the other side of
 * the box limits the size so nothing is cut off.
 */
function scaleOf(view: View): number {
  const long = isTall(view) ? view.height : view.width;
  const short = isTall(view) ? view.width : view.height;
  // A tall box has no columns to match: the three gaps and one part fill it.
  const spacing = SEPARATED_GAP * Math.cos(DEFAULT_YAW);
  const columns = isTall(view) ? long / ((PART_COUNT - 1) * spacing + MAX_RADIUS * 1.6) : long / PART_COUNT / spacing;
  const across = short / (MAX_RADIUS * 2 * 1.06);
  return Math.min(columns, across);
}

/** Turn a direction: x along the screen's long side, y up, z toward the viewer. */
function rotate(p: Vec3, yaw: number): Vec3 {
  const x = p.x * Math.cos(yaw) + p.z * Math.sin(yaw);
  const z = -p.x * Math.sin(yaw) + p.z * Math.cos(yaw);
  return { x, y: p.y * Math.cos(PITCH) - z * Math.sin(PITCH), z: p.y * Math.sin(PITCH) + z * Math.cos(PITCH) };
}

/**
 * Place a point. The tilt looks down on each solid but is measured from the
 * shaft, so the shaft stays level and every part sits above its column.
 */
function place(p: Vec3, yaw: number): Vec3 {
  const turned = rotate(p, yaw);
  const depth = p.z * Math.cos(yaw);
  return { x: turned.x, y: p.y * Math.cos(PITCH) - depth * Math.sin(PITCH), z: turned.z };
}

function toScreen(p: Vec3, view: View, scale: number): [number, number] {
  return isTall(view)
    ? [view.width / 2 - p.y * scale, view.height / 2 + p.x * scale]
    : [view.width / 2 + p.x * scale, view.height / 2 - p.y * scale];
}

export function partScreenCentre(part: number, view: View): { x: number; y: number } {
  const centre = place({ x: partCentre(part, view.spread), y: 0, z: 0 }, view.yaw);
  const along = centre.x * scaleOf(view);
  return isTall(view)
    ? { x: view.width / 2, y: view.height / 2 + along }
    : { x: view.width / 2 + along, y: view.height / 2 };
}

/** The part nearest to a point of the box. */
export function partAt(x: number, y: number, view: View): number {
  const distance = (part: number): number => {
    const centre = partScreenCentre(part, view);
    return isTall(view) ? Math.abs(centre.y - y) : Math.abs(centre.x - x);
  };
  return [0, 1, 2, 3].reduce((best, part) => (distance(part) < distance(best) ? part : best), 0);
}

const rgb = (hex: string): [number, number, number] => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];

const mix = (a: [number, number, number], b: [number, number, number], share: number): [number, number, number] => [
  a[0] + (b[0] - a[0]) * share,
  a[1] + (b[1] - a[1]) * share,
  a[2] + (b[2] - a[2]) * share,
];

// One key light from the upper left, in view space.
const LIGHT: Vec3 = { x: -0.45, y: 0.7, z: 0.55 };

function shade(base: [number, number, number], normal: Vec3, lit: boolean, inPart: boolean): string {
  const facing = Math.max(0, normal.x * LIGHT.x + normal.y * LIGHT.y + normal.z * LIGHT.z);
  const shine = facing ** 14 * 90;
  // The selected part is lit fully; the others step back.
  const level = (0.2 + 0.85 * facing) * (lit ? 1.15 : inPart ? 0.72 : 0.9);
  const [r, g, b] = base.map((channel) => Math.min(255, Math.round(channel * level + shine))) as [number, number, number];
  return `rgb(${r} ${g} ${b})`;
}

export function project(view: View, palette: Palette): Polygon[] {
  const scale = scaleOf(view);
  const colours = {
    graphite: rgb(palette.graphite),
    steel: rgb(palette.steel),
    copper: rgb(palette.copper),
  };
  // The selected part turns copper: the orange marks the choice.
  const chosen = {
    graphite: mix(colours.graphite, colours.copper, 0.45),
    steel: colours.copper,
    copper: colours.copper,
  };
  const drawn: (Polygon & { depth: number })[] = [];
  for (const face of buildEngine(view.spread)) {
    const normal = rotate(face.normal, view.yaw);
    if (normal.z <= 0.001) continue;
    const points = face.points.map((p) => place(p, view.yaw));
    const lit = face.part === view.selected;

    // In a tall box the light stays upper left of the screen.
    const seen = isTall(view) ? { x: -normal.y, y: -normal.x, z: normal.z } : normal;
    drawn.push({
      depth: points.reduce((sum, p) => sum + p.z, 0) / points.length,
      points: points.map((p) => toScreen(p, view, scale)),
      fill: shade(lit ? chosen[face.material] : colours[face.material], seen, lit, face.part >= 0),
    });
  }
  return drawn.sort((a, b) => a.depth - b.depth).map(({ points, fill }) => ({ points, fill }));
}

export function paint(context: CanvasRenderingContext2D, polygons: readonly Polygon[], width: number, height: number): void {
  context.clearRect(0, 0, width, height);
  context.lineWidth = 0.7;
  context.lineJoin = "round";
  for (const { points, fill } of polygons) {
    context.beginPath();
    for (const [i, [x, y]] of points.entries()) {
      if (i === 0) context.moveTo(x, y);
      else context.lineTo(x, y);
    }
    context.closePath();
    context.fillStyle = fill;
    // The same colour around the edge closes the hairline seams between faces.
    context.strokeStyle = fill;
    context.fill();
    context.stroke();
  }
}
