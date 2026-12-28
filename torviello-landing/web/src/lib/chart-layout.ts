// Copyright (c) 2026 Torviello.
// LP-21: turns a chart spec (rows of measured values on a scale) into pixel geometry
// for two layouts of the same chart: wide (labels left of the bars) and stacked
// (label above each bar, for narrow screens). No DOM; the component only draws.
import { formatTick, type Scale } from "./chart-scale";

export type Tone = "engine" | "auth" | "rival" | "ceiling";
export type Mode = "wide" | "narrow";

export interface ChartRow {
  id: string;
  label: string;
  value: number;
  /** Slowest and fastest run: drawn as a whisker when both are given. */
  lo?: number;
  hi?: number;
  /** The direct value label. */
  text: string;
  tone: Tone;
  /** Extra mark under the name, for example "no server: ceiling". */
  tag?: string;
}

export interface ChartGroup {
  heading?: string;
  rows: readonly ChartRow[];
}

export interface ChartSpec {
  scale: Scale;
  ticks: readonly number[];
  groups: readonly ChartGroup[];
}

export interface PlacedRow {
  id: string;
  label: string;
  tag: string | undefined;
  tone: Tone;
  text: string;
  x: number;
  w: number;
  barY: number;
  barH: number;
  labelX: number;
  labelY: number;
  tagX: number;
  tagY: number;
  anchor: "start" | "end";
  tagAnchor: "start" | "end";
  textX: number;
  textY: number;
  whisker: { x1: number; x2: number; y: number } | null;
}

export interface Layout {
  mode: Mode;
  width: number;
  height: number;
  fontSize: number;
  plot: { x0: number; x1: number };
  axisY: number;
  ticks: { x: number; label: string }[];
  groups: { heading: string; y: number }[];
  rows: PlacedRow[];
}

interface Dims {
  width: number;
  font: number;
  labelW: number;
  padL: number;
  gutter: number;
  rowH: number;
  barH: number;
  head: number;
  gap: number;
  top: number;
  axis: number;
}

const DIMS: Record<Mode, Dims> = {
  wide: { width: 640, font: 12, labelW: 212, padL: 0, gutter: 78, rowH: 30, barH: 14, head: 26, gap: 12, top: 8, axis: 24 },
  narrow: { width: 320, font: 13, labelW: 0, padL: 8, gutter: 70, rowH: 40, barH: 12, head: 26, gap: 10, top: 8, axis: 24 },
};

const plottable = (r: ChartRow): boolean => Number.isFinite(r.value) && r.value > 0;

/** Longest heading that fits one line of the narrow layout; a longer one breaks at its last comma. */
const NARROW_HEADING_CHARS = 44;
const HEADING_LINE = 16;

function headingLines(heading: string, mode: Mode): string[] {
  const cut = heading.lastIndexOf(", ");
  if (mode === "wide" || heading.length <= NARROW_HEADING_CHARS || cut < 0) return [heading];
  return [heading.slice(0, cut + 1), heading.slice(cut + 2)];
}

export function layoutChart(spec: ChartSpec, mode: Mode): Layout {
  const d = DIMS[mode];
  const x0 = d.padL + d.labelW + (mode === "wide" ? 8 : 0);
  const x1 = d.width - d.gutter;
  const full = x1 - x0;
  const px = (v: number): number => x0 + spec.scale.pos(v) * full;
  const rows: PlacedRow[] = [];
  const groups: { heading: string; y: number }[] = [];
  let y = d.top;
  for (const g of spec.groups) {
    const list = g.rows.filter(plottable);
    if (list.length === 0) continue;
    if (g.heading) {
      headingLines(g.heading, mode).forEach((heading, i) => {
        y += i === 0 ? d.head : HEADING_LINE;
        groups.push({ heading, y: y - 8 });
      });
    }
    for (const r of list) {
      // Stacked layout: a ceiling's tag gets its own line between the name and the bar.
      const extra = mode === "narrow" && r.tag ? 14 : 0;
      const barY = mode === "wide" ? y + (d.rowH - d.barH) / 2 : y + 20 + extra;
      const w = Math.max(2, px(r.value) - x0);
      const hasWhisker = r.lo !== undefined && r.hi !== undefined && r.lo > 0 && r.hi >= r.lo;
      const reach = hasWhisker ? Math.max(px(r.value), px(r.hi!)) : px(r.value);
      rows.push({
        id: r.id,
        label: r.label,
        tag: r.tag,
        tone: r.tone,
        text: r.text,
        x: x0,
        w,
        barY,
        barH: d.barH,
        labelX: mode === "wide" ? x0 - 12 : d.padL,
        labelY: mode === "wide" ? (r.tag ? y + 12 : y + d.rowH / 2 + 4) : y + 12,
        tagX: mode === "wide" ? x0 - 12 : d.padL,
        tagY: mode === "wide" ? y + 25 : y + 26,
        anchor: mode === "wide" ? "end" : "start",
        tagAnchor: mode === "wide" ? "end" : "start",
        textX: reach + 8,
        textY: barY + d.barH / 2 + 4,
        whisker: hasWhisker ? { x1: px(r.lo!), x2: px(r.hi!), y: barY + d.barH / 2 } : null,
      });
      y += d.rowH + extra;
    }
    y += d.gap;
  }
  if (rows.length === 0) y = d.top + d.rowH;
  const axisY = y;
  return {
    mode,
    width: d.width,
    height: axisY + d.axis,
    fontSize: d.font,
    plot: { x0, x1 },
    axisY,
    ticks: spec.ticks.map((t) => ({ x: px(t), label: formatTick(t) })),
    groups,
    rows,
  };
}
