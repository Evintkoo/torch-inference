// Copyright (c) 2026 Torviello.
// LP-21: a chart is an SVG with a title, a plain-text finding, an axis with a unit and a
// stated scale, and a direct value label on every bar.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { footprintCharts, latencyChart, throughputChart } from "../../content/benchmark-derive";
import { parseReport } from "../../content/benchmark-report";
import ChartBars from "./ChartBars.svelte";
import ChartLegend from "./ChartLegend.svelte";

const report = parseReport(structuredClone(fixture));
const data = throughputChart(report, "classify-resnet18", 8);
const html = render(ChartBars, { props: { uid: "t", data } }).html;

test("the chart is an SVG image with an accessible name and a plain-text finding", () => {
  expect(html).toContain('role="img"');
  expect(html).toContain('aria-labelledby="t-title t-finding"');
  expect(html).toContain('id="t-title"');
  expect(html).toContain(`id="t-finding">${data.finding.replace("'", "&#39;")}`);
});

test("the axis states its unit and the log scale, with labelled decade ticks", () => {
  expect(html).toContain("log scale");
  expect(html).toContain("answers per second");
  for (const t of ["10", "100", "1k"]) expect(html).toContain(`>${t}</text>`);
});

test("every plotted contender has a bar and a direct value label; the ceiling is marked", () => {
  const rows = data.groups[0]!.rows;
  for (const r of rows) {
    expect(html).toContain(`data-row="${r.id}"`);
    expect(html).toContain(`>${r.text}</text>`);
  }
  expect(html).toContain('data-tone="ceiling"');
  expect(html).toContain("model only, not a server");
  expect(html).toContain('data-tone="engine"');
});

test("both layouts are drawn so the narrow screen can stack the labels", () => {
  expect(html.match(/<svg/g)).toHaveLength(2);
  expect(html).toContain('data-layout="wide"');
  expect(html).toContain('data-layout="narrow"');
});

test("a withheld contender is named in text and has no bar", () => {
  const out = render(ChartBars, { props: { uid: "d", data: throughputChart(report, "detect", 1) } }).html;
  expect(out).toContain("Not charted: LitServe");
  expect(out).not.toContain('data-row="litserve"');
});

test("latency and footprint charts render with their own axis words and no zero bar", () => {
  const lat = render(ChartBars, { props: { uid: "l", data: latencyChart(report) } }).html;
  expect(lat).toContain("milliseconds");
  expect(lat).toContain("log scale");
  for (const [i, c] of footprintCharts(report).entries()) {
    const out = render(ChartBars, { props: { uid: `f${i}`, data: c } }).html;
    expect(out).toContain("linear scale from zero");
    expect(out).not.toContain('width="0"');
  }
});

test("the legend names the ceiling as not a rival, and has no list", () => {
  const out = render(ChartLegend, { props: { hasAuth: true } }).html;
  expect(out).toContain("model only, not a server");
  expect(out).toContain("login on");
  expect(out).not.toContain("<ul");
});
