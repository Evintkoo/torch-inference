// Copyright (c) 2026 Torviello.
// LP-17 story: a pure function from the validated report to an ordered deck of
// plain-language slides. Every sentence, figure and outcome is derived from
// verdicts, cells and summary; no outcome is written by hand and the word
// "fastest" is never used. Body copy stays at about 25 words per slide.
import {
  contenderName, floorSummary, fmtMb, fmtRps, footprint, isFloor, isServerRival, multipleOf, outcomeOf, tally, verdictsFor, type Outcome,
} from "./benchmark-derive";
import { ENGINE_ID, type BenchmarkReport, type Verdict } from "./benchmark-report";

export interface Side {
  name: string;
  value: number;
  figure: string;
  unit: string;
}

export type Visual =
  | { type: "question"; answers: number; tests: number; concurrency: number }
  | { type: "race"; runners: readonly { id: string; name: string; engine: boolean; sitsOut: string | null; role: "engine" | "server" | "ceiling" | "extra" }[] }
  | { type: "rules"; items: readonly { icon: "computer" | "check" | "repeat"; text: string }[] }
  | { type: "tally"; total: number; items: readonly { outcome: Outcome; value: number; label: string }[] }
  | { type: "duel"; engine: Side; rival: Side; multiple: string; outcome: Outcome; context: string; takeaway: string }
  | { type: "list"; items: readonly { outcome: Outcome; title: string; text: string }[] }
  | {
      type: "compare";
      items: readonly { label: string; engine: string; rival: string; words: string; direction: "better" | "worse" | "same" }[];
    }
  | { type: "facts"; items: readonly string[] }
  | { type: "proof" }
  | { type: "close" };

export interface Slide {
  id: string;
  eyebrow: string;
  heading: string;
  body: string;
  visual: Visual;
}

/** When the test ran: how many people asked at once, in everyday words. */
function when(k: number): string {
  return k <= 1 ? "one person asks at a time" : `${k} people ask at the same time`;
}

export { multipleOf };

/** Row order on the race slide: the engine, its login-on row, rival servers, then the no-server ceilings. */
function rank(r: BenchmarkReport, id: string): number {
  if (id === ENGINE_ID) return 0;
  if (isServerRival(r, id)) return 2;
  if (isFloor(r, id)) return 3;
  return 1;
}

/** The middle result across the tests, at the busiest load: how many answers the engine gives for each one the fastest rival gives. */
function hookFigures(r: BenchmarkReport): { answers: number; tests: number; concurrency: number } {
  const ratios = r.workloads
    .map((w) => verdictsFor(r, w.id).at(-1))
    .filter((v): v is Verdict => v !== undefined && v.rival_rps > 0)
    .map((v) => v.engine_rps / v.rival_rps)
    .sort((p, q) => p - q);
  const middle = ratios.length === 0 ? 1 : ratios.length % 2 ? ratios[(ratios.length - 1) / 2]! : (ratios[ratios.length / 2 - 1]! + ratios[ratios.length / 2]!) / 2;
  return {
    answers: Math.min(20, Math.max(1, Math.round(middle))),
    tests: ratios.length,
    concurrency: r.protocol.concurrencies.length > 0 ? Math.max(...r.protocol.concurrencies) : 1,
  };
}

const seconds = (ms: number): string => `${(ms / 1000).toFixed(1)} seconds`;

function takeaway(vs: readonly Verdict[], engine: string, rival: string): string {
  const outcomes = new Set(vs.map(outcomeOf));
  if (outcomes.size === 1) {
    const o = outcomeOf(vs[0]!);
    if (o === "win") return `${engine} came out ahead of ${rival}.`;
    if (o === "loss") return `${rival} came out ahead of ${engine}.`;
    return "Neither came out clearly ahead.";
  }
  const word: Record<Outcome, string> = { win: "Ahead", tie: "Level", loss: "Behind" };
  const parts = vs.map(
    (v, i) => `${i === 0 ? word[outcomeOf(v)] : word[outcomeOf(v)].toLowerCase()} with ${v.concurrency <= 1 ? "one person at a time" : `${v.concurrency} at the same time`}`,
  );
  return `${parts.join("; ")}.`;
}

function verdictHeading(t: ReturnType<typeof tally>): string {
  if (t.total === 0) return "No head-to-head result.";
  if (t.win === t.total) return "Faster in every comparison.";
  if (t.loss === t.total) return "Slower in every comparison.";
  if (t.win === 0) return "It did not win a comparison.";
  return `Faster in ${t.win} of ${t.total} comparisons.`;
}

export function buildStory(r: BenchmarkReport): Slide[] {
  const engine = contenderName(r, ENGINE_ID);
  const t = tally(r.verdicts);
  const ranked = r.contenders.filter((c) => c.excluded === null);
  const servers = ranked.filter((c) => isServerRival(r, c.id)).length;
  const ceilings = ranked.filter((c) => isFloor(r, c.id)).length;
  const slides: Slide[] = [];

  slides.push({
    id: "hook",
    eyebrow: "The story",
    heading: "How fast can AI answer?",
    body: "Think of a checkout queue. Every extra second someone waits is a person thinking about leaving. We timed it.",
    visual: { type: "question", ...hookFigures(r) },
  });

  slides.push({
    id: "race",
    eyebrow: "The race",
    heading: `${ranked.length} ${ranked.length === 1 ? "runner" : "runners"}. One track.`,
    body:
      servers > 0
        ? `${engine} against ${servers} well-known ${servers === 1 ? "server" : "servers"}${ceilings > 0 ? `, plus ${ceilings} no-server ${ceilings === 1 ? "runner" : "runners"} as a ceiling` : ""}, on the same machine.`
        : `${engine} ran on this machine. No rival could take part.`,
    visual: {
      type: "race",
      runners: [...r.contenders].sort((p, q) => rank(r, p.id) - rank(r, q.id)).map((c) => ({
        id: c.id, name: c.name, engine: c.id === ENGINE_ID, sitsOut: c.excluded?.reason ?? null,
        role: c.id === ENGINE_ID ? "engine" : isFloor(r, c.id) ? "ceiling" : isServerRival(r, c.id) ? "server" : "extra",
      })),
    },
  });

  slides.push({
    id: "rules",
    eyebrow: "The rules",
    heading: "Fair rules.",
    body: "Like a race, everyone gets the same start. A wrong answer is a disqualification, not a fast time.",
    visual: {
      type: "rules",
      items: [
        { icon: "computer", text: `Same computer. Each got ${r.protocol.budget_cores} processor cores.` },
        { icon: "check", text: "Same model, same questions. Wrong answers don't count." },
        { icon: "repeat", text: `Every test repeated ${r.protocol.runs} times.` },
      ],
    },
  });

  slides.push({
    id: "verdict",
    eyebrow: "The result",
    heading: verdictHeading(t),
    body:
      t.total === 0
        ? "Nothing in this run could be compared head to head."
        : `${r.workloads.length} tests at ${r.protocol.concurrencies.length} load levels, against other servers. Level in ${t.tie}, slower in ${t.loss}.${t.win === 0 ? " The slow spots are where we work next." : ""}`,
    visual: {
      type: "tally",
      total: t.total,
      items: [
        { outcome: "win", value: t.win, label: "comparisons faster" },
        { outcome: "tie", value: t.tie, label: "comparisons level" },
        { outcome: "loss", value: t.loss, label: "comparisons slower" },
      ],
    },
  });

  r.workloads.forEach((w, i) => {
    const vs = verdictsFor(r, w.id);
    const hero = vs[vs.length - 1];
    const eyebrow = `Test ${i + 1} of ${r.workloads.length}`;
    if (!hero) {
      slides.push({
        id: `test-${w.id}`, eyebrow, heading: w.title, body: w.plain,
        visual: { type: "facts", items: ["No head-to-head result for this test."] },
      });
      return;
    }
    const rival = contenderName(r, hero.fastest_rival);
    slides.push({
      id: `test-${w.id}`,
      eyebrow,
      heading: w.title,
      body: w.plain,
      visual: {
        type: "duel",
        engine: { name: engine, value: hero.engine_rps, figure: fmtRps(hero.engine_rps), unit: "answers every second" },
        rival: { name: rival, value: hero.rival_rps, figure: fmtRps(hero.rival_rps), unit: "answers every second" },
        multiple: multipleOf(hero),
        outcome: outcomeOf(hero),
        context: when(hero.concurrency),
        takeaway: takeaway(vs, engine, rival),
      },
    });
  });

  const notWins = r.verdicts.filter((v) => outcomeOf(v) !== "win");
  const floors = floorSummary(r);
  if (notWins.length > 0 || floors.ahead > 0) {
    const title = (id: string): string => r.workloads.find((w) => w.id === id)?.title ?? id;
    slides.push({
      id: "where-it-loses",
      eyebrow: "Said plainly",
      heading: "Where it doesn't win.",
      body: "Here the others were as quick, or quicker. We show it so you can judge.",
      visual: {
        type: "list",
        items: [...notWins.map((v) => {
          const rival = contenderName(r, v.fastest_rival);
          const o = outcomeOf(v);
          return {
            outcome: o,
            title: title(v.workload),
            text:
              o === "loss"
                ? `${multipleOf(v)} than ${rival}, when ${when(v.concurrency)}.`
                : `No clear difference from ${rival}, when ${when(v.concurrency)}.`,
          };
        }),
        ...(floors.ahead > 0
          ? [{
              outcome: "loss" as const,
              title: "No-server runners",
              text: `${floors.names.join(" and ")} ran the model alone, with no web layer, and were faster than the engine in ${floors.ahead} of ${floors.total} comparisons. They are the ceiling for any server.`,
            }]
          : [])],
      },
    });
  }

  const rows = footprint(r);
  if (rows.length > 0) {
    const labels = { rss_peak_mb: "Memory used", cold_start_ms: "Time to get ready", artifact_mb: "Size on disk (TorchScript build plus libtorch)" } as const;
    slides.push({
      id: "footprint",
      eyebrow: "Beyond speed",
      heading: "Memory, start-up and size.",
      body: "Compared with the typical rival server across every test. Smaller is better for all three.",
      visual: {
        type: "compare",
        items: rows.map((row) => {
          const f = row.key === "cold_start_ms" ? seconds : fmtMb;
          return { label: labels[row.key], engine: f(row.engine), rival: f(row.rival), words: row.words, direction: row.direction };
        }),
      },
    });
  }

  const out = r.contenders.filter((c) => c.excluded !== null).map((c) => c.name);
  const rejected = [...new Set(r.cells.filter((c) => c.parity.verdict === "reject").map((c) => contenderName(r, c.contender)))];
  const facts = [
    `${r.label}: one computer (${r.host.chip}), one day (${r.date}).`,
    "It says nothing about other machines or real traffic.",
  ];
  if (out.length > 0) facts.push(`Did not take part: ${out.join(", ")}.`);
  if (rejected.length > 0) facts.push(`Gave different answers, so not ranked there: ${rejected.join(", ")}.`);
  if (r.summary.limits.length > 0) facts.push(`${r.summary.limits.length} more notes from the run are in the Technical view.`);
  slides.push({
    id: "meaning",
    eyebrow: "The fine print",
    heading: "What this does, and doesn't, mean.",
    body: "A fair test on one machine. Not a promise about yours.",
    visual: { type: "facts", items: facts },
  });

  slides.push({
    id: "proof",
    eyebrow: "The proof",
    heading: "Want the proof?",
    body: "Every run, every number and every check is in the Technical view.",
    visual: { type: "proof" },
  });

  slides.push({
    id: "close",
    eyebrow: "Next",
    heading: "Try it yourself.",
    body: "Install the engine and run it on your own machine.",
    visual: { type: "close" },
  });

  return slides;
}
