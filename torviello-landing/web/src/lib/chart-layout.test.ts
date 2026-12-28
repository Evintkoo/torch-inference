// Copyright (c) 2026 Torviello.
// LP-21: bar geometry for the min, median and max of a row, and the wide and stacked layouts.
import { expect, test } from "bun:test";

import { layoutChart, type ChartSpec } from "./chart-layout";
import { linearScale, logScale } from "./chart-scale";

const spec: ChartSpec = {
  scale: logScale(1, 1000),
  ticks: [1, 10, 100, 1000],
  groups: [
    {
      heading: "8 requests at once",
      rows: [
        { id: "a", label: "A", value: 100, lo: 10, hi: 1000, text: "100", tone: "engine" },
        { id: "b", label: "B", value: 10, text: "10", tone: "rival" },
        { id: "zero", label: "Z", value: 0, text: "0", tone: "rival" },
        { id: "nan", label: "N", value: Number.NaN, text: "x", tone: "rival" },
        { id: "c", label: "C", value: 500, text: "500", tone: "ceiling", tag: "no server: ceiling" },
      ],
    },
  ],
};

test("zero, missing and non-finite values are skipped, the rest keep their order", () => {
  const l = layoutChart(spec, "wide");
  expect(l.rows.map((r) => r.id)).toEqual(["a", "b", "c"]);
});

test("the bar ends at the median and the whisker spans min to max on the same scale", () => {
  const l = layoutChart(spec, "wide");
  const a = l.rows[0]!;
  const full = l.plot.x1 - l.plot.x0;
  expect(a.x).toBe(l.plot.x0);
  expect(a.w).toBeCloseTo(full * (2 / 3), 5);
  expect(a.whisker!.x1).toBeCloseTo(l.plot.x0 + full * (1 / 3), 5);
  expect(a.whisker!.x2).toBeCloseTo(l.plot.x1, 5);
  expect(l.rows[1]!.whisker).toBeNull();
});

test("a bar is never thinner than a visible sliver and never leaves the plot", () => {
  const l = layoutChart({ ...spec, groups: [{ rows: [{ id: "t", label: "T", value: 1, text: "1", tone: "rival" }] }] }, "wide");
  expect(l.rows[0]!.w).toBeGreaterThanOrEqual(2);
  for (const r of layoutChart(spec, "narrow").rows) expect(r.x + r.w).toBeLessThanOrEqual(layoutChart(spec, "narrow").plot.x1 + 1e-9);
});

test("the value label sits right of the bar and inside the viewBox", () => {
  for (const mode of ["wide", "narrow"] as const) {
    const l = layoutChart(spec, mode);
    for (const r of l.rows) {
      expect(r.textX).toBeGreaterThan(r.x + r.w);
      expect(r.textX).toBeLessThan(l.width);
    }
  }
});

test("the stacked layout puts the label above the bar and keeps the text at a readable size", () => {
  const w = layoutChart(spec, "wide");
  const n = layoutChart(spec, "narrow");
  expect(n.width).toBeLessThan(w.width);
  expect(n.rows[0]!.labelY).toBeLessThan(n.rows[0]!.barY);
  expect(n.plot.x0).toBeLessThan(w.plot.x0);
  expect(n.fontSize).toBeGreaterThanOrEqual(12);
});

test("ticks and group headings are placed and rows do not overlap", () => {
  const l = layoutChart(spec, "wide");
  expect(l.ticks.map((t) => t.label)).toEqual(["1", "10", "100", "1k"]);
  expect(l.ticks[0]!.x).toBe(l.plot.x0);
  expect(l.groups[0]!.heading).toBe("8 requests at once");
  for (let i = 1; i < l.rows.length; i += 1) expect(l.rows[i]!.barY).toBeGreaterThan(l.rows[i - 1]!.barY);
  expect(l.axisY).toBeGreaterThan(l.rows.at(-1)!.barY);
  expect(l.height).toBeGreaterThan(l.axisY);
});

test("a chart with no plottable row has no rows and still a height", () => {
  const l = layoutChart({ ...spec, groups: [{ rows: [] }] }, "wide");
  expect(l.rows).toEqual([]);
  expect(l.height).toBeGreaterThan(0);
});

test("a long group heading takes two lines on a narrow screen, and one on a wide screen", () => {
  const heading = "Image classification (demo model), 2 requests at once";
  const group = (h: string) => ({
    scale: linearScale(100),
    ticks: [0, 100],
    groups: [{ heading: h, rows: [{ id: "a", label: "A", value: 50, text: "50", tone: "engine" as const }] }],
  });
  const narrow = layoutChart(group(heading), "narrow");
  expect(narrow.groups.map((g) => g.heading)).toEqual(["Image classification (demo model),", "2 requests at once"]);
  expect(narrow.groups[1]!.y).toBeGreaterThan(narrow.groups[0]!.y);
  expect(narrow.rows[0]!.labelY - narrow.groups[1]!.y).toBe(
    layoutChart(group("Short"), "narrow").rows[0]!.labelY - layoutChart(group("Short"), "narrow").groups[0]!.y,
  );
  expect(layoutChart(group(heading), "wide").groups.map((g) => g.heading)).toEqual([heading]);
});
