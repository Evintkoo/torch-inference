// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-05 superseded, AC-LP-14),
// amended by LP-20: each audience row carries a measurement, not a photograph.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { fmtRps, proofSummary } from "../../content/benchmark-derive";
import { parseReport } from "../../content/benchmark-report";
import { audiences } from "../../content/landing";
import type { Audience } from "../../content/types";
import AudienceList from "./AudienceList.svelte";

const rows = audiences;
const summary = proofSummary(parseReport(structuredClone(fixture)));
// The fixture report has three tests; point each row at tests it holds.
const fixtureRows: readonly Audience[] = rows.map((row) =>
  row.mark.form === "pair"
    ? { ...row, mark: { form: "pair", workloads: row.name === "For builders" ? ["classify-resnet18"] : ["detect", "tts"] } }
    : row,
);
const withData = (r: readonly Audience[] = fixtureRows) => render(AudienceList, { props: { rows: r, summary } }).html;
const bare = () => render(AudienceList, { props: { rows } }).html;

test("the section is the use-cases anchor with exactly three rows", () => {
  for (const html of [withData(), bare()]) {
    expect(html).toContain('id="use-cases"');
    expect(html).toContain(">Start where you are.</h2>");
    expect(html.match(/class="tv-audience"/g)).toHaveLength(3);
    expect(html).not.toContain("<h3");
  }
});

test("each row keeps its statement, body, and action destination", () => {
  const html = withData();
  for (const row of rows) {
    expect(html).toContain(`>${row.statement}</p>`);
    expect(html).toContain(`href="${row.action.href}"`);
    expect(html).toContain(`>${row.action.label}</a>`);
  }
});

test("external actions open safely and every action pairs an icon", () => {
  const actions = withData().match(/<a class="tv-button[^>]*>.*?<\/a>/gs) ?? [];
  expect(actions).toHaveLength(3);
  for (const a of actions) expect(a).toContain('class="tv-icon"');
  expect(actions.filter((a) => a.includes('rel="noopener noreferrer"'))).toHaveLength(1);
});

test("no row carries a photograph or a scrim (LP-20)", () => {
  for (const html of [withData(), bare()]) {
    expect(html).not.toContain("<img ");
    expect(html).not.toContain("<picture");
    expect(html).not.toContain("scrim");
  }
});

test("with benchmark data each row states a measurement with its test, unit and LOCAL-ONLY label", () => {
  const html = withData();
  const marks = html.match(/<figure class="tv-mark"/g) ?? [];
  expect(marks).toHaveLength(3);
  expect(html.match(/>LOCAL-ONLY</g)).toHaveLength(3);
  expect(html).toContain("Answers per second");
  const tts = summary.bars.find((b) => b.workload === "tts")!;
  expect(html).toContain(`>${fmtRps(tts.engine)}<`);
  expect(html).toContain(`>${tts.title}<`);
});

test("a pair shows the engine and the fastest rival; the team row shows every test's multiple", () => {
  const html = withData();
  const teams = html.slice(html.indexOf("For AI teams"), html.indexOf("For real-world AI"));
  for (const bar of summary.bars) expect(teams).toContain(`>${bar.multiple}<`);
  const pair = html.slice(html.indexOf("For real-world AI"));
  expect(pair).toContain("tv-mark__fill--engine");
  expect(pair).toContain("tv-mark__fill--rival");
});

test("a mark never types a number: every figure is in the report", () => {
  const html = withData();
  const figures = new Set(summary.bars.flatMap((b) => [fmtRps(b.engine), fmtRps(b.rival), b.multiple]));
  const shown = [...html.matchAll(/class="tv-mark__figure[^"]*">([^<]*)</g)].map((m) => m[1]!.split(" · ")[0]!);
  expect(shown.length).toBeGreaterThan(0);
  for (const f of shown) expect(figures.has(f)).toBe(true);
});

test("without benchmark data a row is text only and says so by omission", () => {
  const html = bare();
  expect(html).not.toContain("tv-mark");
  expect(html).not.toContain("LOCAL-ONLY");
  expect(html.match(/data-mark="none"/g)).toHaveLength(3);
});

test("a row whose tests the report lacks is text only", () => {
  const html = withData([{ ...rows[0]!, mark: { form: "pair", workloads: ["no-such-test"] } }]);
  expect(html).not.toContain("tv-mark");
});

test("no list marker is drawn (LP-19)", () => {
  expect(withData()).not.toMatch(/[•◦▪▫‣⁃∙]/);
});
