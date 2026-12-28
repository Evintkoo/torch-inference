// Copyright (c) 2026 Torviello.
// LP-17: every sentence and outcome on the report is derived from the
// verdicts; these tests pin a win, a tie and a loss to their wording.
import { expect, test } from "bun:test";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "./benchmark-report";
import {
  cellsFor, comparisonWords, floorSummary, footprint, isFloor, isServerRival, proofSummary, contenderName, fmtMs, fmtRps, headlineFor, outcomeOf, tally,
  CEILING_TAG, ENGINE_SIZE_BASIS, barsFor, footprintCharts, latencyChart, throughputChart, toneOf,
} from "./benchmark-derive";

const report = parseReport(structuredClone(fixture));
const v = (w: string, c: number) => report.verdicts.find((x) => x.workload === w && x.concurrency === c)!;

test("a significant lead is a win, a loss is a loss, noise is a tie", () => {
  expect(outcomeOf(v("classify-resnet18", 1))).toBe("win");
  expect(outcomeOf(v("detect", 1))).toBe("loss");
  expect(outcomeOf(v("tts", 1))).toBe("tie");
});

test("an unproven lead is a tie, never a win", () => {
  const unproven = { ...v("tts", 1), ratio: 1.2, beat: false };
  expect(outcomeOf(unproven)).toBe("tie");
});

test("the tally counts every verdict exactly once", () => {
  expect(tally(report.verdicts)).toEqual({ win: 2, tie: 2, loss: 2, total: 6 });
});

test("the headline is built from the tally and states wins, ties and losses", () => {
  expect(headlineFor(report.verdicts)).toBe(
    "Faster in 2 of 6 comparisons, level in 2, slower in 2.",
  );
  const none = report.verdicts.map((x) => ({ ...x, beat: false, ratio: 0.5 }));
  expect(headlineFor(none)).toBe("Faster in 0 of 6 comparisons, level in 0, slower in 6.");
});

test("comparison words say how much faster, slower or level", () => {
  expect(comparisonWords(v("classify-resnet18", 1), "Raw torch")).toBe("20% faster than Raw torch");
  expect(comparisonWords(v("detect", 1), "Raw torch")).toBe("40% slower than Raw torch");
  expect(comparisonWords(v("tts", 1), "Raw torch")).toBe("level with Raw torch");
});

test("cells list the engine first, then rivals by speed, skipping nothing that ran", () => {
  const cells = cellsFor(report, "detect", 8);
  expect(cells[0]!.contender).toBe("torviello");
  expect(cells.map((c) => c.contender)).toEqual(["torviello", "torch-raw", "fastapi-torch", "litserve"]);
});

test("names and number formats", () => {
  expect(contenderName(report, "litserve")).toBe("LitServe");
  expect(fmtRps(1234.567)).toBe("1,235");
  expect(fmtRps(12.345)).toBe("12.3");
  expect(fmtRps(0.5)).toBe("0.50");
  expect(fmtMs(1500)).toBe("1.50 s");
  expect(fmtMs(12.34)).toBe("12.3 ms");
});

test("footprint compares the engine with the median of comparable rivals, with truthful direction", () => {
  const rows = footprint(report);
  expect(rows.map((r) => r.key)).toEqual(["rss_peak_mb", "cold_start_ms", "artifact_mb"]);
  const mem = rows[0]!;
  expect(mem.engine).toBe(410);
  expect(mem.rival).toBe(980);
  expect(mem.direction).toBe("better");
  expect(mem.words).toBe("uses 58% less memory than the typical rival");
  const worse = structuredClone(report) as any;
  for (const c of worse.cells) if (c.contender === "torviello") c.rss_peak_mb = 2000;
  expect(footprint(worse)[0]!.words).toBe("uses 104% more memory than the typical rival");
});

test("rejected-parity cells never feed a comparison", () => {
  const rows = footprint(report);
  const raw = structuredClone(report) as any;
  for (const c of raw.cells) if (c.parity.verdict === "reject") c.rss_peak_mb = 99999;
  expect(footprint(raw)[0]!.rival).toBe(rows[0]!.rival);
});

test("a level footprint reads 'as', not 'than'", () => {
  const same = structuredClone(report) as any;
  for (const c of same.cells) if (c.contender === "torviello") c.artifact_mb = 420;
  expect(footprint(same)[2]!.words).toBe("is about the same size as the typical rival");
});

test("the proof summary carries the derived headline, the label, date and three slots", () => {
  const s = proofSummary(report);
  expect(s.headline).toBe("Faster in 2 of 6 comparisons, level in 2, slower in 2.");
  expect(s.label).toBe("LOCAL-ONLY");
  expect(s.slots.map((x) => x.value)).toEqual([2, 2, 2]);
  expect(s.outcomes).toEqual(["win", "win", "tie", "tie", "loss", "loss"]);
});

test("a no-server runner is a floor, a rival server is not, and the engine is neither", () => {
  const r = report;
  expect(isFloor(r, "torch-raw")).toBe(true);
  expect(isFloor(r, "fastapi-torch")).toBe(false);
  expect(isServerRival(r, "fastapi-torch")).toBe(true);
  expect(isServerRival(r, "torch-raw")).toBe(false);
  expect(isServerRival(r, "torviello")).toBe(false);
});

test("the floor summary counts the comparisons where a no-server runner out-ran the engine", () => {
  const r = report;
  const summary = floorSummary(r);
  expect(summary.total).toBe(r.verdicts.length);
  const expected = r.verdicts.filter((v) => {
    const cell = r.cells.find((c) => c.contender === "torch-raw" && c.workload === v.workload && c.concurrency === v.concurrency);
    return (cell?.median.rps ?? 0) > v.engine_rps;
  }).length;
  expect(summary.ahead).toBe(expected);
  expect(summary.names).toEqual(["Raw torch"]);
});

test("the typical-rival footprint uses rival servers only", () => {
  const r = structuredClone(report);
  const before = footprint(r)[0]!.rival;
  // A no-server runner with no memory figure must not drag the median down.
  for (const c of r.cells) if (c.contender === "torch-raw") c.rss_peak_mb = 0;
  expect(footprint(r)[0]!.rival).toBe(before);
});

// LP-21: chart data is derived from the report.
const everyValue = (g: { rows: readonly { value: number }[] }[]) => g.flatMap((x) => x.rows.map((y) => y.value));

test("tones: engine, no-server ceilings and rivals are told apart, login-on is its own tone", () => {
  expect(toneOf(report, "torviello")).toBe("engine");
  expect(toneOf(report, "torch-raw")).toBe("ceiling");
  expect(toneOf(report, "litserve")).toBe("rival");
  const raw = structuredClone(fixture) as any;
  raw.contenders.push({ id: "engine-auth", name: "Engine (login on)", kind: "server", version: "1", role: "extra (login on)", excluded: null });
  expect(toneOf(parseReport(raw), "engine-auth")).toBe("auth");
});

test("the throughput chart plots only report medians, with the ceiling marked and the run range kept", () => {
  const c = throughputChart(report, "classify-resnet18", 8);
  const rows = c.groups[0]!.rows;
  expect(rows.map((r) => r.value).sort()).toEqual(report.cells.filter((x) => x.workload === "classify-resnet18" && x.concurrency === 8).map((x) => x.median.rps).sort());
  const ceiling = rows.find((r) => r.id === "torch-raw")!;
  expect(ceiling.tag).toBe(CEILING_TAG);
  expect(rows.find((r) => r.id === "litserve")!.tag).toBeUndefined();
  const eng = rows.find((r) => r.id === "torviello")!;
  expect(eng.lo).toBeLessThanOrEqual(eng.value);
  expect(eng.hi).toBeGreaterThanOrEqual(eng.value);
  expect(c.finding).toContain("the model alone, without any server, reaches 220");
});

test("a parity-rejected contender is not charted and the note says so", () => {
  const c = throughputChart(report, "detect", 1);
  expect(c.groups[0]!.rows.map((r) => r.id)).not.toContain("litserve");
  expect(c.note).toContain("LitServe");
  expect(throughputChart(report, "tts", 1).note).toBeNull();
});

test("throughput charts share one log axis whose decades contain every plotted value", () => {
  const a = throughputChart(report, "tts", 1);
  const b = throughputChart(report, "classify-resnet18", 8);
  expect(a.scale.lo).toBe(b.scale.lo);
  expect(a.scale.hi).toBe(b.scale.hi);
  for (const v of everyValue(a.groups)) expect(v).toBeGreaterThanOrEqual(a.scale.lo);
  expect(a.ticks[0]).toBe(a.scale.lo);
});

test("the latency chart pairs the engine p99 with the fastest rival's, straight from the verdicts", () => {
  const c = latencyChart(report);
  expect(c.groups).toHaveLength(report.verdicts.length);
  const g = c.groups[0]!;
  const vd = report.verdicts.find((x) => g.heading!.startsWith(report.workloads.find((w) => w.id === x.workload)!.title))!;
  expect(g.rows.map((r) => r.value)).toEqual([vd.engine_p99_ms, vd.rival_p99_ms]);
  expect(c.finding).toMatch(/in \d+ of 6 comparisons/);
});

test("memory, start-up and size: three charts, no zeros, no ceiling in memory or start-up, ceiling kept in size", () => {
  const [mem, cold, size] = footprintCharts(report) as [any, any, any];
  expect(mem.title).toBe("Peak memory");
  for (const c of [mem, cold, size]) for (const v of everyValue(c.groups)) expect(v).toBeGreaterThan(0);
  expect(mem.groups.flatMap((g: any) => g.rows).some((r: any) => r.id === "torch-raw")).toBe(false);
  expect(cold.groups.flatMap((g: any) => g.rows).some((r: any) => r.id === "torch-raw")).toBe(false);
  expect(size.groups.flatMap((g: any) => g.rows).some((r: any) => r.id === "torch-raw" && r.tag === CEILING_TAG)).toBe(true);
  expect(mem.scale.kind).toBe("linear");
});

test("a floor that reports zero memory is skipped even where floors are allowed", () => {
  const raw = structuredClone(fixture) as any;
  for (const c of raw.cells) if (c.contender === "torch-raw") c.artifact_mb = 0;
  const [, , size] = footprintCharts(parseReport(raw)) as [any, any, any];
  expect(size.groups.flatMap((g: any) => g.rows).some((r: any) => r.id === "torch-raw")).toBe(false);
});

test("the size chart says the engine row is the TorchScript build plus libtorch", () => {
  const [, , size] = footprintCharts(report) as [any, any, any];
  expect(ENGINE_SIZE_BASIS).toContain("TorchScript build plus libtorch");
  expect(size.unit).toContain(ENGINE_SIZE_BASIS);
});

test("bars carry their test id and barsFor picks the named tests or all of them", () => {
  const s = proofSummary(report);
  expect(s.bars.map((b) => b.workload)).toEqual(report.workloads.map((w) => w.id));
  expect(barsFor(s, ["tts", "missing"]).map((b) => b.workload)).toEqual(["tts"]);
  expect(barsFor(s, "all")).toHaveLength(s.bars.length);
  expect(barsFor(s, ["missing"])).toEqual([]);
});
