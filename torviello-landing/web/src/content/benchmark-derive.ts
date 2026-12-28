// Copyright (c) 2026 Torviello.
// LP-17: pure derivations from the validated report. No sentence or outcome
// is written by hand: wins, ties and losses all come from `verdicts`.
import type { ChartGroup, ChartRow, Tone } from "../lib/chart-layout";
import { linearScale, linearTicks, logScale, logTicks, niceLogDomain, type Scale } from "../lib/chart-scale";
import { ENGINE_ID, type BenchmarkReport, type Cell, type Verdict } from "./benchmark-report";

import type { Outcome } from "@torviello/design/src/types";

export type { Outcome };

/** Below this ratio an unproven result counts as slower, not level. */
export const TIE_FLOOR = 0.95;

export function outcomeOf(v: Verdict): Outcome {
  if (v.beat) return "win";
  return v.ratio < TIE_FLOOR ? "loss" : "tie";
}

export interface Tally {
  win: number;
  tie: number;
  loss: number;
  total: number;
}

export function tally(verdicts: readonly Verdict[]): Tally {
  const t: Tally = { win: 0, tie: 0, loss: 0, total: verdicts.length };
  for (const v of verdicts) t[outcomeOf(v)] += 1;
  return t;
}

export function headlineFor(verdicts: readonly Verdict[]): string {
  const t = tally(verdicts);
  return `Faster in ${t.win} of ${t.total} comparisons, level in ${t.tie}, slower in ${t.loss}.`;
}

export function contenderName(r: BenchmarkReport, id: string): string {
  return r.contenders.find((c) => c.id === id)?.name ?? id;
}

const FLOOR_ROLE = "in-process floor";

/** A no-server runner: the model alone, with no web layer, so a ceiling and not a rival. */
export function isFloor(r: BenchmarkReport, id: string): boolean {
  return r.contenders.find((c) => c.id === id)?.role.includes(FLOOR_ROLE) ?? false;
}

/** A rival server: it takes part in the verdicts and in the typical-rival footprint. */
export function isServerRival(r: BenchmarkReport, id: string): boolean {
  return r.contenders.find((c) => c.id === id)?.role === "rival";
}

/** What the model-only rows leave out, and how close the engine gets to them at the busiest load. */
export function ceilingWords(r: BenchmarkReport): string {
  const top = Math.max(1, ...r.protocol.concurrencies);
  const shares = r.workloads.flatMap((w) => {
    const cells = r.cells.filter((c) => c.workload === w.id && c.concurrency === top && c.parity.verdict === "pass");
    const engine = cells.find((c) => c.contender === ENGINE_ID)?.median.rps ?? 0;
    const alone = Math.max(0, ...cells.filter((c) => isFloor(r, c.contender)).map((c) => c.median.rps));
    return engine > 0 && alone > 0 ? [{ title: w.title, share: Math.round((100 * engine) / alone) }] : [];
  }).sort((a, b) => a.share - b.share);
  const what =
    "The dashed rows are not servers. They run only the model, on data already prepared in memory: no web request, no image or audio to open, no answer to write. Every server has to do that work, so they show the limit, not a rival.";
  const [low, high] = [shares[0], shares.at(-1)];
  if (!low || !high || low === high) return what;
  return `${what} The heavier the model, the closer a server gets: the engine reaches ${low.share}% of that limit on ${low.title} and ${high.share}% on ${high.title}.`;
}

export interface FloorSummary {
  names: string[];
  /** Comparisons in which at least one floor out-ran the engine. */
  ahead: number;
  total: number;
}

/** How the no-server ceilings compare with the engine, from the same cells the verdicts use. */
export function floorSummary(r: BenchmarkReport): FloorSummary {
  const floors = r.contenders.filter((c) => c.excluded === null && isFloor(r, c.id));
  let ahead = 0;
  for (const v of r.verdicts) {
    const best = Math.max(
      0,
      ...floors.map(
        (f) => r.cells.find((c) => c.contender === f.id && c.workload === v.workload && c.concurrency === v.concurrency)?.median.rps ?? 0,
      ),
    );
    if (best > v.engine_rps) ahead += 1;
  }
  return { names: floors.map((f) => f.name), ahead, total: r.verdicts.length };
}

const ratioText = (n: number): string => (n >= 1.1 ? n.toFixed(1) : n.toFixed(2));

/** "1.2x faster", "1.7x slower" or "no clear difference", from the verdict only. */
export function multipleOf(v: Verdict): string {
  const o = outcomeOf(v);
  if (o === "win") return `${ratioText(v.ratio)}x faster`;
  if (o === "loss") return v.ratio <= 0 ? "far slower" : `${ratioText(1 / v.ratio)}x slower`;
  return "no clear difference";
}

/** "20% faster than X", "40% slower than X" or "level with X". */
export function comparisonWords(v: Verdict, rivalName: string): string {
  const o = outcomeOf(v);
  const pct = Math.round(Math.abs(v.ratio - 1) * 100);
  if (o === "tie" || pct === 0) return `level with ${rivalName}`;
  if (o === "loss") return `${pct}% slower than ${rivalName}`;
  return `${pct}% faster than ${rivalName}`;
}

/** The cell comparison for one workload and concurrency: engine first, then by speed. */
export function cellsFor(r: BenchmarkReport, workload: string, concurrency: number): Cell[] {
  const cells = r.cells.filter((c) => c.workload === workload && c.concurrency === concurrency);
  return cells.sort((a, b) => {
    if (a.contender === ENGINE_ID) return -1;
    if (b.contender === ENGINE_ID) return 1;
    return b.median.rps - a.median.rps;
  });
}

export function verdictsFor(r: BenchmarkReport, workload: string): Verdict[] {
  return r.verdicts.filter((v) => v.workload === workload).sort((a, b) => a.concurrency - b.concurrency);
}

const nf = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });

export function fmtRps(n: number): string {
  if (n >= 100) return nf.format(n);
  if (n >= 10) return n.toFixed(1);
  return n.toFixed(2);
}

export function fmtMs(ms: number): string {
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)} s`;
  if (ms >= 10) return `${ms.toFixed(1)} ms`;
  return `${ms.toFixed(2)} ms`;
}

export function fmtMb(mb: number): string {
  return mb >= 100 ? `${nf.format(mb)} MB` : `${mb.toFixed(1)} MB`;
}

export function concurrencyWords(k: number): string {
  return k === 1 ? "1 request at a time" : `${k} requests at once`;
}

export interface FootprintRow {
  key: "rss_peak_mb" | "cold_start_ms" | "artifact_mb";
  label: string;
  engine: number;
  /** Median over every comparable rival cell. */
  rival: number;
  direction: "better" | "worse" | "same";
  words: string;
  format: (n: number) => string;
}

function median(xs: readonly number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m]! : (s[m - 1]! + s[m]!) / 2;
}

const FOOTPRINT: readonly {
  key: FootprintRow["key"];
  label: string;
  format: (n: number) => string;
  less: string;
  more: string;
  same: string;
}[] = [
  { key: "rss_peak_mb", label: "Peak memory", format: fmtMb, less: "uses {p}% less memory", more: "uses {p}% more memory", same: "uses about the same memory" },
  { key: "cold_start_ms", label: "Start-up time", format: fmtMs, less: "starts {p}% sooner", more: "starts {p}% later", same: "starts in about the same time" },
  { key: "artifact_mb", label: "Download size", format: fmtMb, less: "is {p}% smaller", more: "is {p}% larger", same: "is about the same size" },
];

/** Engine against the typical (median) comparable rival; lower is better for all three. */
export function footprint(r: BenchmarkReport): FootprintRow[] {
  // Rival servers only: the engine's own login-on row is not a rival, and the no-server
  // runners report no memory or start-up, which would drag the median toward zero.
  const comparable = r.cells.filter((c) => isServerRival(r, c.contender) && c.parity.verdict === "pass");
  const engine = r.cells.filter((c) => c.contender === ENGINE_ID);
  if (comparable.length === 0 || engine.length === 0) return [];
  return FOOTPRINT.map((f) => {
    const e = median(engine.map((c) => c[f.key]));
    const v = median(comparable.map((c) => c[f.key]));
    const ratio = v === 0 ? 1 : e / v;
    const pct = Math.round(Math.abs(ratio - 1) * 100);
    const direction = pct === 0 || Math.abs(ratio - 1) < 0.05 ? "same" : ratio < 1 ? "better" : "worse";
    const base = direction === "same" ? f.same : direction === "better" ? f.less : f.more;
    return {
      key: f.key, label: f.label, engine: e, rival: v, direction, format: f.format,
      words: `${base.replace("{p}", String(pct))} ${direction === "same" ? "as" : "than"} the typical rival`,
    };
  });
}

/** What the landing page's proof band shows when benchmark data exists. */
/** One test at the busiest load: the engine's answers per second against the fastest rival server's. */
export interface ProofBar {
  /** The test id in the report. */
  workload: string;
  title: string;
  engine: number;
  rival: number;
  rivalName: string;
  outcome: Outcome;
  multiple: string;
}

export interface ProofSummary {
  headline: string;
  /** How many requests arrive at once in the bars below. */
  barsConcurrency: number;
  bars: readonly ProofBar[];
  /** Plain note about the no-server runners that out-ran the engine, or null when none did. */
  ceiling: string | null;
  label: string;
  date: string;
  host: string;
  slots: readonly { label: string; value: number; outcome: Outcome }[];
  /** One entry per comparison, wins first, then ties, then losses (the tally strip). */
  outcomes: readonly Outcome[];
}

/** The bars of the named tests, or of every test; names the report lacks are skipped. */
export function barsFor(summary: ProofSummary, workloads: readonly string[] | "all"): ProofBar[] {
  return workloads === "all" ? [...summary.bars] : summary.bars.filter((b) => workloads.includes(b.workload));
}

const OUTCOME_ORDER: readonly Outcome[] = ["win", "tie", "loss"];

export function proofSummary(r: BenchmarkReport): ProofSummary {
  const t = tally(r.verdicts);
  const bars: ProofBar[] = [];
  for (const w of r.workloads) {
    const v = verdictsFor(r, w.id).at(-1);
    if (!v) continue;
    bars.push({
      workload: w.id,
      title: w.title,
      engine: v.engine_rps,
      rival: v.rival_rps,
      rivalName: contenderName(r, v.fastest_rival),
      outcome: outcomeOf(v),
      multiple: multipleOf(v),
    });
  }
  const floors = floorSummary(r);
  return {
    headline: headlineFor(r.verdicts),
    barsConcurrency: r.protocol.concurrencies.length > 0 ? Math.max(...r.protocol.concurrencies) : 1,
    bars,
    ceiling:
      floors.ahead > 0
        ? `Running the model alone, with no server around it, was faster in ${floors.ahead} of ${floors.total} comparisons. That is the limit for any server; the report shows it.`
        : null,
    label: r.label,
    date: r.date,
    host: r.host.chip,
    slots: [
      { label: "Comparisons faster", value: t.win, outcome: "win" },
      { label: "Comparisons level", value: t.tie, outcome: "tie" },
      { label: "Comparisons slower", value: t.loss, outcome: "loss" },
    ],
    outcomes: OUTCOME_ORDER.flatMap((o) => Array.from({ length: t[o] }, () => o)),
  };
}

// ---------------------------------------------------------------------------
// LP-21: chart data. Every plotted figure and every finding sentence below is
// read from the validated report; nothing is typed.

export const CEILING_TAG = "model only, not a server";

export interface ChartData {
  /** Short title; the unit and the scale are stated beside it. */
  title: string;
  finding: string;
  unit: string;
  scale: Scale;
  ticks: number[];
  groups: ChartGroup[];
  /** Plain note on contenders left off the chart, or null. */
  note: string | null;
}

export function toneOf(r: BenchmarkReport, id: string): Tone {
  if (id === ENGINE_ID) return "engine";
  if (isFloor(r, id)) return "ceiling";
  return r.contenders.find((c) => c.id === id)?.role.startsWith("extra") ? "auth" : "rival";
}

const workloadTitle = (r: BenchmarkReport, id: string): string => r.workloads.find((w) => w.id === id)?.title ?? id;
const maxLevel = (r: BenchmarkReport): number => (r.protocol.concurrencies.length > 0 ? Math.max(...r.protocol.concurrencies) : 1);

/** A parity-rejected cell is a failed answer check: it is never charted as a result. */
function withheldNote(r: BenchmarkReport, cells: readonly Cell[]): string | null {
  const names = [...new Set(cells.filter((c) => c.parity.verdict === "reject").map((c) => contenderName(r, c.contender)))];
  return names.length === 0 ? null : `Not charted: ${names.join(", ")} failed the answer check, so no result is shown for it here.`;
}

function rowOf(r: BenchmarkReport, c: Cell, value: number, text: string, extra: Partial<ChartRow> = {}): ChartRow {
  const tone = toneOf(r, c.contender);
  return { id: c.contender, label: contenderName(r, c.contender), value, text, tone, tag: tone === "ceiling" ? CEILING_TAG : undefined, ...extra };
}

/** Every throughput chart shares one log axis so bars compare across tests. */
function throughputScale(r: BenchmarkReport): { scale: Scale; ticks: number[] } {
  const ok = r.cells.filter((c) => c.parity.verdict === "pass");
  const [lo, hi] = niceLogDomain(ok.flatMap((c) => [c.min_rps, c.median.rps, c.max_rps]));
  return { scale: logScale(lo, hi), ticks: logTicks(lo, hi) };
}

/** Answers per second for one test at one load: median bar, min..max whisker, per contender. */
export function throughputChart(r: BenchmarkReport, workload: string, k: number): ChartData {
  const cells = cellsFor(r, workload, k);
  const rows = cells
    .filter((c) => c.parity.verdict === "pass")
    .map((c) => rowOf(r, c, c.median.rps, fmtRps(c.median.rps), { lo: c.min_rps, hi: c.max_rps }));
  const v = r.verdicts.find((x) => x.workload === workload && x.concurrency === k);
  const best = Math.max(0, ...rows.filter((x) => x.tone === "ceiling").map((x) => x.value));
  const ceiling = best > 0 ? `; the model alone, without any server, reaches ${fmtRps(best)}` : "";
  const rival = v ? contenderName(r, v.fastest_rival) : "";
  const versus = v && outcomeOf(v) === "win" && v.ratio >= 2 ? `${ratioText(v.ratio)} times as fast as ${rival}` : v ? comparisonWords(v, rival) : "";
  const finding = v
    ? `With ${concurrencyWords(k)}, the engine answers ${fmtRps(v.engine_rps)} per second, ${versus}${ceiling}.`
    : `With ${concurrencyWords(k)}: ${rows.length} contenders measured.`;
  const { scale, ticks } = throughputScale(r);
  return {
    title: `${workloadTitle(r, workload)}, ${concurrencyWords(k)}`,
    finding,
    unit: "answers per second (median of runs, whisker = slowest to fastest run)",
    scale,
    ticks,
    groups: [{ rows }],
    note: withheldNote(r, cells),
  };
}

/** p99 latency of the engine against the fastest rival server, per test and load, on a log axis. */
export function latencyChart(r: BenchmarkReport): ChartData {
  const groups: ChartGroup[] = [];
  const values: number[] = [];
  let lower = 0;
  for (const w of r.workloads) {
    for (const v of verdictsFor(r, w.id)) {
      const eng = r.cells.find((c) => c.contender === ENGINE_ID && c.workload === v.workload && c.concurrency === v.concurrency);
      if (!eng || eng.parity.verdict === "reject") continue;
      const rows: ChartRow[] = [
        { id: ENGINE_ID, label: contenderName(r, ENGINE_ID), value: v.engine_p99_ms, text: fmtMs(v.engine_p99_ms), tone: "engine" },
        { id: v.fastest_rival, label: contenderName(r, v.fastest_rival), value: v.rival_p99_ms, text: fmtMs(v.rival_p99_ms), tone: "rival" },
      ];
      if (v.engine_p99_ms > 0 && v.rival_p99_ms > 0) {
        values.push(v.engine_p99_ms, v.rival_p99_ms);
        if (v.engine_p99_ms < v.rival_p99_ms) lower += 1;
      }
      groups.push({ heading: `${w.title}, ${concurrencyWords(v.concurrency)}`, rows });
    }
  }
  const [lo, hi] = niceLogDomain(values);
  return {
    title: "Slowest 1% of answers (p99), engine against the fastest rival server",
    finding: `The engine's p99 reply time is lower than the fastest rival server's in ${lower} of ${groups.length} comparisons; shorter bars are better.`,
    unit: "milliseconds (p99, median of runs)",
    scale: logScale(lo, hi),
    ticks: logTicks(lo, hi),
    groups,
    note: null,
  };
}

/** What the engine's size row is: the figure in the report is that build, not the release download. */
export const ENGINE_SIZE_BASIS = "the engine row is the TorchScript build plus libtorch";

const FAMILIES = [
  { key: "rss_peak_mb", title: "Peak memory", unit: "megabytes (peak resident memory at the busiest load)", fmt: fmtMb, floors: false },
  { key: "cold_start_ms", title: "Start-up time", unit: "milliseconds from launch to first answer", fmt: fmtMs, floors: false },
  { key: "artifact_mb", title: "Size on disk", unit: `megabytes (deployable artifact; ${ENGINE_SIZE_BASIS})`, fmt: fmtMb, floors: true },
] as const;

/** Memory, start-up and size: one chart per family, one group per test, linear axis from zero. */
export function footprintCharts(r: BenchmarkReport): ChartData[] {
  const k = maxLevel(r);
  return FAMILIES.map((f) => {
    const groups: ChartGroup[] = [];
    const all: Cell[] = [];
    for (const w of r.workloads) {
      const cells = cellsFor(r, w.id, k);
      all.push(...cells);
      // The no-server runners report no memory or start-up: they are left out, never plotted as zero.
      const rows = cells
        .filter((c) => c.parity.verdict === "pass" && (f.floors || !isFloor(r, c.contender)) && c[f.key] > 0)
        .map((c) => rowOf(r, c, c[f.key], f.fmt(c[f.key])));
      groups.push({ heading: w.title, rows });
    }
    const engine = all.filter((c) => c.contender === ENGINE_ID).map((c) => c[f.key]).filter((n) => n > 0);
    const rivals = all.filter((c) => isServerRival(r, c.contender) && c.parity.verdict === "pass").map((c) => c[f.key]).filter((n) => n > 0);
    const span = (xs: number[]): string => (xs.length === 0 ? "none" : `${f.fmt(Math.min(...xs))} to ${f.fmt(Math.max(...xs))}`);
    const { ticks, hi } = linearTicks(Math.max(0, ...groups.flatMap((g) => g.rows.map((x) => x.value))), 4);
    return {
      title: f.title,
      finding: `${f.title}: the engine runs from ${span(engine)} across the tests, the rival servers from ${span(rivals)}; shorter bars are better.`,
      unit: f.unit,
      scale: linearScale(hi),
      ticks,
      groups,
      note: withheldNote(r, all),
    };
  });
}
