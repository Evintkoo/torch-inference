// Copyright (c) 2026 Torviello.
// LP-25: the story of each test in the technical view. One headline, one picture,
// the limit apart from the rivals. Every figure and outcome comes from the report.
import type { ChartGroup } from "../lib/chart-layout";
import { linearScale, linearTicks } from "../lib/chart-scale";
import {
  cellsFor, concurrencyWords, contenderName, fmtRps, isFloor, isServerRival, outcomeOf, throughputRow, toneOf, verdictsFor, withheldNote, type ChartData,
} from "./benchmark-derive";
import { ENGINE_ID, type BenchmarkReport, type Verdict } from "./benchmark-report";

/** From this ratio a lead is told as "times as many"; below it, as a percentage. */
const CLEAR_LEAD = 2;
/** From this share of the model-only speed, the model and not the server sets the pace. */
const HEAVY_SHARE = 50;

export interface Share {
  name: string;
  percent: number;
  tone: "engine" | "rival";
}

export interface Chapter {
  id: string;
  title: string;
  route: string;
  model: string;
  headline: string;
  /** The two figures behind the headline, and the other loads. */
  lead: string;
  million: string | null;
  login: string | null;
  /** The model takes most of the time, so no server can be far ahead. */
  heavy: boolean;
  weight: string | null;
  limit: { alone: string; shares: Share[] } | null;
  /** Ratio at the busiest load when it is a proven lead of two times or more. */
  times: number | null;
  chart: ChartData;
}

export function duration(seconds: number): string {
  const s = Math.round(seconds);
  if (s < 60) return `${s} seconds`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${s % 60} s`;
  const minutes = Math.round(s / 60);
  return `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

const lowerFirst = (s: string): string => s[0]!.toLowerCase() + s.slice(1);
const isClear = (v: Verdict): boolean => outcomeOf(v) === "win" && v.ratio >= CLEAR_LEAD;

function headlineOf(v: Verdict, rival: string): string {
  const o = outcomeOf(v);
  if (o === "tie") return `Level with ${rival}`;
  if (o === "loss") return `Behind ${rival} by ${Math.round((1 - v.ratio) * 100)}%`;
  return isClear(v) ? `${v.ratio.toFixed(1)} times as many answers as ${rival}` : `${Math.round((v.ratio - 1) * 100)}% more answers than ${rival}`;
}

function chapterOf(r: BenchmarkReport, w: BenchmarkReport["workloads"][number]): Chapter | null {
  const verdicts = verdictsFor(r, w.id);
  const top = verdicts.at(-1);
  if (!top) return null;
  const rival = contenderName(r, top.fastest_rival);
  const passed = cellsFor(r, w.id, top.concurrency).filter((c) => c.parity.verdict === "pass");

  const others = verdicts.slice(0, -1).map((v) => {
    return ` With ${concurrencyWords(v.concurrency)}: ${lowerFirst(headlineOf(v, contenderName(r, v.fastest_rival)))}.`;
  });
  const auth = passed.find((c) => toneOf(r, c.contender) === "auth");
  const loginCost = auth ? Math.round((1 - auth.median.rps / top.engine_rps) * 100) : 0;

  const alone = Math.max(0, ...passed.filter((c) => isFloor(r, c.contender)).map((c) => c.median.rps));
  const share = (rps: number): number => Math.round((100 * rps) / alone);
  const heavy = alone > 0 && share(top.engine_rps) >= HEAVY_SHARE;

  const loads = [...r.protocol.concurrencies].sort((a, b) => b - a);
  const cells = loads.flatMap((k) => cellsFor(r, w.id, k));
  const groups: ChartGroup[] = loads.map((k) => ({
    heading: concurrencyWords(k),
    rows: cellsFor(r, w.id, k)
      .filter((c) => c.parity.verdict === "pass" && (c.contender === ENGINE_ID || isServerRival(r, c.contender)))
      .map((c) => throughputRow(r, c)),
  }));
  const { ticks, hi } = linearTicks(Math.max(0, ...groups.flatMap((g) => g.rows.map((row) => row.hi ?? row.value))), 4);

  return {
    id: w.id,
    title: w.title,
    route: w.route,
    model: w.model_id,
    headline: headlineOf(top, rival),
    lead: `With ${concurrencyWords(top.concurrency)}, the engine gives ${fmtRps(top.engine_rps)} answers per second and ${rival} gives ${fmtRps(top.rival_rps)}.${others.join("")}`,
    million: isClear(top)
      ? `One million requests at this pace take ${duration(1e6 / top.engine_rps)}. With ${rival} they take ${duration(1e6 / top.rival_rps)}.`
      : null,
    login: auth
      ? `With login checks on, the engine still gives ${fmtRps(auth.median.rps)} per second${loginCost > 0 ? `, ${loginCost}% fewer` : ""}.`
      : null,
    heavy,
    weight:
      alone === 0
        ? null
        : heavy
          ? "Heavy model: almost all the time goes to the model itself, so every good server ends up close together."
          : "Light model: it needs very little time itself, so this test shows what the server around it costs.",
    limit:
      alone === 0
        ? null
        : {
            alone: fmtRps(alone),
            shares: [
              { name: contenderName(r, ENGINE_ID), percent: share(top.engine_rps), tone: "engine" },
              ...(isServerRival(r, top.fastest_rival) ? [{ name: rival, percent: share(top.rival_rps), tone: "rival" as const }] : []),
            ],
          },
    times: isClear(top) ? top.ratio : null,
    chart: {
      title: "Answers per second",
      finding: "Longer is better. The axis starts at zero, so a bar twice as long means twice as many answers.",
      unit: "answers per second (median of runs, whisker = slowest to fastest run)",
      scale: linearScale(hi),
      ticks,
      groups,
      note: withheldNote(r, cells),
    },
  };
}

/** Light models first, where the server decides; the heavy ones close the story. */
export function chapters(r: BenchmarkReport): Chapter[] {
  const all = r.workloads.map((w) => chapterOf(r, w)).filter((c): c is Chapter => c !== null);
  return [...all.filter((c) => !c.heavy), ...all.filter((c) => c.heavy)];
}

export function openingWords(all: readonly Chapter[]): string {
  const times = all.flatMap((c) => (c.times === null ? [] : [c.times])).sort((a, b) => a - b);
  if (times.length === 0) return "No test has a lead of two times or more. Every result is below.";
  const [low, high] = [times[0]!.toFixed(1), times.at(-1)!.toFixed(1)];
  const rest = all.filter((c) => c.times === null).map((c) => ` ${c.title}: ${lowerFirst(c.headline)}.`);
  return `${low === high ? low : `${low} to ${high}`} times as many answers per second as the fastest rival server in ${times.length} of ${all.length} tests.${rest.join("")}`;
}
