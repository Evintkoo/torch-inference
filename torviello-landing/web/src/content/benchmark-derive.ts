// Copyright (c) 2026 Torviello.
// LP-17: pure derivations from the validated report. No sentence or outcome
// is written by hand: wins, ties and losses all come from `verdicts`.
import { ENGINE_ID, type BenchmarkReport, type Cell, type Verdict } from "./benchmark-report";

export type Outcome = "win" | "tie" | "loss";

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
  return `Faster in ${t.win} of ${t.total} tests, level in ${t.tie}, slower in ${t.loss}.`;
}

export function contenderName(r: BenchmarkReport, id: string): string {
  return r.contenders.find((c) => c.id === id)?.name ?? id;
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
  const comparable = r.cells.filter((c) => c.contender !== ENGINE_ID && c.parity.verdict === "pass");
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
export interface ProofSummary {
  headline: string;
  label: string;
  date: string;
  host: string;
  slots: readonly { label: string; value: number; outcome: Outcome }[];
  /** One entry per test, wins first, then ties, then losses (the tally strip). */
  outcomes: readonly Outcome[];
}

const OUTCOME_ORDER: readonly Outcome[] = ["win", "tie", "loss"];

export function proofSummary(r: BenchmarkReport): ProofSummary {
  const t = tally(r.verdicts);
  return {
    headline: headlineFor(r.verdicts),
    label: r.label,
    date: r.date,
    host: r.host.chip,
    slots: [
      { label: "Tests faster", value: t.win, outcome: "win" },
      { label: "Tests level", value: t.tie, outcome: "tie" },
      { label: "Tests slower", value: t.loss, outcome: "loss" },
    ],
    outcomes: OUTCOME_ORDER.flatMap((o) => Array.from({ length: t[o] }, () => o)),
  };
}
