// Copyright (c) 2026 Torviello.
// LP-17: the typed contract of the competitive benchmark results
// (torviello.bench.compete/1) and the strict validator that guards it. The
// parser rejects missing fields, extra fields, non-finite numbers and
// inconsistent references so a bad file fails the build instead of rendering.

export interface Host {
  chip: string;
  cores: number;
  os: string;
  ram_gb: number;
  power: string;
  load1_before: number;
}

export interface Protocol {
  runs: number;
  warmup_s: number;
  measure_s: number;
  concurrencies: readonly number[];
  budget_cores: number;
  precision: string;
  batch: number;
  load_generator: string;
}

export interface Contender {
  id: string;
  name: string;
  kind: "server" | "runtime";
  version: string;
  role: string;
  excluded: { reason: string } | null;
}

export interface Workload {
  id: string;
  route: string;
  model_id: string;
  title: string;
  plain: string;
}

export interface Run {
  rps: number;
  p50_ms: number;
  p95_ms: number;
  p99_ms: number;
  errors: number;
}

export interface Parity {
  verdict: "pass" | "reject";
  max_abs_diff: number;
  top1_agree: number;
}

export interface Cell {
  workload: string;
  contender: string;
  concurrency: number;
  runs: readonly Run[];
  median: { rps: number; p50_ms: number; p95_ms: number; p99_ms: number };
  min_rps: number;
  max_rps: number;
  rss_peak_mb: number;
  rss_idle_mb: number;
  cold_start_ms: number;
  artifact_mb: number;
  parity: Parity;
}

export interface Verdict {
  workload: string;
  concurrency: number;
  fastest_rival: string;
  engine_rps: number;
  rival_rps: number;
  ratio: number;
  p_value: number;
  engine_p99_ms: number;
  rival_p99_ms: number;
  beat: boolean;
}

export interface Fault {
  id: string;
  edit: string;
  expected: string;
  observed: string;
  tripped: boolean;
}

export interface Summary {
  cells_beat: number;
  cells_total: number;
  headline_plain: string;
  limits: readonly string[];
}

export interface BenchmarkReport {
  schema: "torviello.bench.compete/1";
  date: string;
  label: "LOCAL-ONLY";
  host: Host;
  protocol: Protocol;
  contenders: readonly Contender[];
  workloads: readonly Workload[];
  cells: readonly Cell[];
  verdicts: readonly Verdict[];
  faults: readonly Fault[];
  summary: Summary;
}

/** The id of the engine among the contenders (the row verdicts speak for). */
export const ENGINE_ID = "torviello";

type Obj = Record<string, unknown>;

function fail(path: string, message: string): never {
  throw new Error(`benchmark results invalid at ${path}: ${message}`);
}

function object(value: unknown, path: string, keys: readonly string[]): Obj {
  if (typeof value !== "object" || value === null || Array.isArray(value)) fail(path, "expected an object");
  const o = value as Obj;
  for (const k of keys) if (!(k in o)) fail(`${path}.${k}`, "missing field");
  for (const k of Object.keys(o)) if (!keys.includes(k)) fail(`${path}.${k}`, "unexpected extra field");
  return o;
}

function str(value: unknown, path: string): string {
  if (typeof value !== "string" || value.trim() === "") fail(path, "expected a non-empty string");
  return value;
}

function num(value: unknown, path: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) fail(path, "expected a finite number");
  return value;
}

function nonNeg(value: unknown, path: string): number {
  const n = num(value, path);
  if (n < 0) fail(path, "expected a number >= 0");
  return n;
}

function bool(value: unknown, path: string): boolean {
  if (typeof value !== "boolean") fail(path, "expected a boolean");
  return value;
}

function list<T>(value: unknown, path: string, item: (v: unknown, p: string) => T): T[] {
  if (!Array.isArray(value)) fail(path, "expected an array");
  return value.map((v, i) => item(v, `${path}[${i}]`));
}

function oneOf<T extends string>(value: unknown, path: string, allowed: readonly T[]): T {
  if (typeof value !== "string" || !allowed.includes(value as T)) fail(path, `expected one of ${allowed.join(", ")}`);
  return value as T;
}

const statKeys = ["rps", "p50_ms", "p95_ms", "p99_ms"] as const;

function parseRun(v: unknown, p: string): Run {
  const o = object(v, p, [...statKeys, "errors"]);
  return {
    rps: nonNeg(o.rps, `${p}.rps`),
    p50_ms: nonNeg(o.p50_ms, `${p}.p50_ms`),
    p95_ms: nonNeg(o.p95_ms, `${p}.p95_ms`),
    p99_ms: nonNeg(o.p99_ms, `${p}.p99_ms`),
    errors: nonNeg(o.errors, `${p}.errors`),
  };
}

function parseCell(v: unknown, p: string): Cell {
  const o = object(v, p, [
    "workload", "contender", "concurrency", "runs", "median", "min_rps", "max_rps",
    "rss_peak_mb", "rss_idle_mb", "cold_start_ms", "artifact_mb", "parity",
  ]);
  const m = object(o.median, `${p}.median`, statKeys);
  const par = object(o.parity, `${p}.parity`, ["verdict", "max_abs_diff", "top1_agree"]);
  const runs = list(o.runs, `${p}.runs`, parseRun);
  if (runs.length === 0) fail(`${p}.runs`, "expected at least one run");
  return {
    workload: str(o.workload, `${p}.workload`),
    contender: str(o.contender, `${p}.contender`),
    concurrency: nonNeg(o.concurrency, `${p}.concurrency`),
    runs,
    median: {
      rps: nonNeg(m.rps, `${p}.median.rps`),
      p50_ms: nonNeg(m.p50_ms, `${p}.median.p50_ms`),
      p95_ms: nonNeg(m.p95_ms, `${p}.median.p95_ms`),
      p99_ms: nonNeg(m.p99_ms, `${p}.median.p99_ms`),
    },
    min_rps: nonNeg(o.min_rps, `${p}.min_rps`),
    max_rps: nonNeg(o.max_rps, `${p}.max_rps`),
    rss_peak_mb: nonNeg(o.rss_peak_mb, `${p}.rss_peak_mb`),
    rss_idle_mb: nonNeg(o.rss_idle_mb, `${p}.rss_idle_mb`),
    cold_start_ms: nonNeg(o.cold_start_ms, `${p}.cold_start_ms`),
    artifact_mb: nonNeg(o.artifact_mb, `${p}.artifact_mb`),
    parity: {
      verdict: oneOf(par.verdict, `${p}.parity.verdict`, ["pass", "reject"]),
      max_abs_diff: nonNeg(par.max_abs_diff, `${p}.parity.max_abs_diff`),
      top1_agree: nonNeg(par.top1_agree, `${p}.parity.top1_agree`),
    },
  };
}

function parseVerdict(v: unknown, p: string): Verdict {
  const o = object(v, p, [
    "workload", "concurrency", "fastest_rival", "engine_rps", "rival_rps", "ratio",
    "p_value", "engine_p99_ms", "rival_p99_ms", "beat",
  ]);
  const ratio = nonNeg(o.ratio, `${p}.ratio`);
  const beat = bool(o.beat, `${p}.beat`);
  if (beat && ratio <= 1) fail(`${p}.ratio`, "a beat verdict needs a ratio above 1");
  const pValue = nonNeg(o.p_value, `${p}.p_value`);
  if (pValue > 1) fail(`${p}.p_value`, "expected a probability in [0, 1]");
  return {
    workload: str(o.workload, `${p}.workload`),
    concurrency: nonNeg(o.concurrency, `${p}.concurrency`),
    fastest_rival: str(o.fastest_rival, `${p}.fastest_rival`),
    engine_rps: nonNeg(o.engine_rps, `${p}.engine_rps`),
    rival_rps: nonNeg(o.rival_rps, `${p}.rival_rps`),
    ratio,
    p_value: pValue,
    engine_p99_ms: nonNeg(o.engine_p99_ms, `${p}.engine_p99_ms`),
    rival_p99_ms: nonNeg(o.rival_p99_ms, `${p}.rival_p99_ms`),
    beat,
  };
}

function checkReferences(r: BenchmarkReport): void {
  const workloads = new Set(r.workloads.map((w) => w.id));
  const contenders = new Set(r.contenders.map((c) => c.id));
  if (!contenders.has(ENGINE_ID)) fail("contenders", `the engine contender "${ENGINE_ID}" is missing`);
  r.cells.forEach((c, i) => {
    if (!workloads.has(c.workload)) fail(`cells[${i}].workload`, `unknown workload "${c.workload}"`);
    if (!contenders.has(c.contender)) fail(`cells[${i}].contender`, `unknown contender "${c.contender}"`);
  });
  r.verdicts.forEach((v, i) => {
    if (!workloads.has(v.workload)) fail(`verdicts[${i}].workload`, `unknown workload "${v.workload}"`);
    if (!contenders.has(v.fastest_rival)) fail(`verdicts[${i}].fastest_rival`, `unknown contender "${v.fastest_rival}"`);
  });
  const beat = r.verdicts.filter((v) => v.beat).length;
  if (r.summary.cells_total !== r.verdicts.length) fail("summary.cells_total", "does not equal the number of verdicts");
  if (r.summary.cells_beat !== beat) fail("summary.cells_beat", "does not equal the number of beat verdicts");
}

/** Validate untrusted JSON against the contract; throws a path-specific error. */
export function parseReport(raw: unknown): BenchmarkReport {
  const o = object(raw, "report", [
    "schema", "date", "label", "host", "protocol", "contenders", "workloads",
    "cells", "verdicts", "faults", "summary",
  ]);
  if (o.schema !== "torviello.bench.compete/1") fail("schema", "expected torviello.bench.compete/1");
  if (o.label !== "LOCAL-ONLY") fail("label", "expected LOCAL-ONLY");
  const date = str(o.date, "date");
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) fail("date", "expected YYYY-MM-DD");
  const h = object(o.host, "host", ["chip", "cores", "os", "ram_gb", "power", "load1_before"]);
  const pr = object(o.protocol, "protocol", [
    "runs", "warmup_s", "measure_s", "concurrencies", "budget_cores", "precision", "batch", "load_generator",
  ]);
  const s = object(o.summary, "summary", ["cells_beat", "cells_total", "headline_plain", "limits"]);
  const report: BenchmarkReport = {
    schema: "torviello.bench.compete/1",
    date,
    label: "LOCAL-ONLY",
    host: {
      chip: str(h.chip, "host.chip"), cores: nonNeg(h.cores, "host.cores"), os: str(h.os, "host.os"),
      ram_gb: nonNeg(h.ram_gb, "host.ram_gb"), power: str(h.power, "host.power"),
      load1_before: nonNeg(h.load1_before, "host.load1_before"),
    },
    protocol: {
      runs: nonNeg(pr.runs, "protocol.runs"), warmup_s: nonNeg(pr.warmup_s, "protocol.warmup_s"),
      measure_s: nonNeg(pr.measure_s, "protocol.measure_s"),
      concurrencies: list(pr.concurrencies, "protocol.concurrencies", num),
      budget_cores: nonNeg(pr.budget_cores, "protocol.budget_cores"),
      precision: str(pr.precision, "protocol.precision"), batch: nonNeg(pr.batch, "protocol.batch"),
      load_generator: str(pr.load_generator, "protocol.load_generator"),
    },
    contenders: list(o.contenders, "contenders", (v, p) => {
      const c = object(v, p, ["id", "name", "kind", "version", "role", "excluded"]);
      const ex = c.excluded === null ? null : object(c.excluded, `${p}.excluded`, ["reason"]);
      return {
        id: str(c.id, `${p}.id`), name: str(c.name, `${p}.name`),
        kind: oneOf(c.kind, `${p}.kind`, ["server", "runtime"]), version: str(c.version, `${p}.version`),
        role: str(c.role, `${p}.role`), excluded: ex === null ? null : { reason: str(ex.reason, `${p}.excluded.reason`) },
      };
    }),
    workloads: list(o.workloads, "workloads", (v, p) => {
      const w = object(v, p, ["id", "route", "model_id", "title", "plain"]);
      return {
        id: str(w.id, `${p}.id`), route: str(w.route, `${p}.route`), model_id: str(w.model_id, `${p}.model_id`),
        title: str(w.title, `${p}.title`), plain: str(w.plain, `${p}.plain`),
      };
    }),
    cells: list(o.cells, "cells", parseCell),
    verdicts: list(o.verdicts, "verdicts", parseVerdict),
    faults: list(o.faults, "faults", (v, p) => {
      const f = object(v, p, ["id", "edit", "expected", "observed", "tripped"]);
      return {
        id: str(f.id, `${p}.id`), edit: str(f.edit, `${p}.edit`), expected: str(f.expected, `${p}.expected`),
        observed: str(f.observed, `${p}.observed`), tripped: bool(f.tripped, `${p}.tripped`),
      };
    }),
    summary: {
      cells_beat: nonNeg(s.cells_beat, "summary.cells_beat"), cells_total: nonNeg(s.cells_total, "summary.cells_total"),
      headline_plain: str(s.headline_plain, "summary.headline_plain"),
      limits: list(s.limits, "summary.limits", str),
    },
  };
  checkReferences(report);
  return report;
}
