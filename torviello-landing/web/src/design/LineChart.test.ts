// Copyright (c) 2026 Torviello.
// T-DSN-1 / T-WEB-5: the chart draws a known series, shows gaps as gaps and
// says the same in words.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import LineChart from "@torviello/design/src/ui/molecules/LineChart.svelte";

const at = (s: number) => Date.UTC(2026, 0, 1, 12, 0, s);
const time = (s: number) => new Date(at(s)).toLocaleTimeString();
const chart = (values: (number | null)[], extra: Record<string, unknown> = {}) =>
  render(LineChart, {
    props: { title: "Memory", unit: "MB", points: values.map((value, i) => ({ at: at(i * 10), value })), ...extra },
  }).html;
const lineOf = (html: string) => /class="tv-chart__line" d="([^"]*)"/.exec(html)?.[1];

test("places a known series between its minimum and maximum, over its time span", () => {
  const html = chart([10, 30, 20]);
  // 0..100 both ways, maximum at the top
  expect(lineOf(html)).toBe("M0 100L50 0L100 50");
  expect(html).toMatch(/class="tv-chart__max">30 MB</);
  expect(html).toMatch(/class="tv-chart__min">10 MB</);
  expect(html).toContain(`>${time(0)}<`);
  expect(html).toContain(`>${time(20)}<`);
  expect(html).toContain('height="160"');
  expect(chart([1, 2], { height: 240 })).toContain('height="240"');
});

test("null is a gap, never zero; a lone reading is a dot", () => {
  const html = chart([10, 20, null, 30, null]);
  expect(lineOf(html)).toBe("M0 100L25 50M75 0h0");
  expect(html).toMatch(/class="tv-chart__min">10 MB</);
});

test("says the series in words for screen readers", () => {
  const html = chart([10, null, 30, 20]);
  expect(html).toContain(
    `Memory: 3 readings from ${time(0)} to ${time(30)}. Lowest 10 MB, highest 30 MB, latest 20 MB. Some readings are missing.`,
  );
  expect(chart([10, 30, null])).toContain("latest reading missing");
});

test("empty, all-gap, one-point, equal and non-finite series never print NaN", () => {
  for (const values of [[], [null, null]]) {
    const html = chart(values);
    expect(html).toContain("No readings yet");
    expect(html).toContain("Memory: no readings yet.");
    expect(html).not.toContain("tv-chart__line");
    expect(html).not.toContain("NaN");
  }
  const one = chart([5]);
  expect(lineOf(one)).toBe("M50 50h0");
  expect(one).toContain(`Memory: 1 reading at ${time(0)}: 5 MB.`);
  // the time is the reading's own, not the span of the series
  expect(chart([null, 7, null])).toContain(`Memory: 1 reading at ${time(10)}: 7 MB.`);
  const equal = chart([5, 5, 5]);
  expect(lineOf(equal)).toBe("M0 50L50 50L100 50");
  expect(equal.match(/>5 MB</g)).toHaveLength(1);
  for (const html of [one, equal, chart([1, Number.NaN, Number.POSITIVE_INFINITY, 2])]) {
    expect(html).not.toContain("NaN");
    expect(html).not.toContain("Infinity");
  }
});
