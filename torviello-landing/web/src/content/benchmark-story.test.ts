// Copyright (c) 2026 Torviello.
// LP-17 story: the report becomes an ordered deck of plain-language slides.
// The builder is pure; these tests pin the arc, the truthfulness rules and the
// banned-jargon rule for a mixed outcome and three synthetic extremes.
import { describe, expect, test } from "bun:test";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { buildStory, type Slide } from "./benchmark-story";
import { parseReport, type BenchmarkReport } from "./benchmark-report";

const clone = (): any => structuredClone(fixture);
const make = (mutate: (raw: any) => void = () => {}): BenchmarkReport => {
  const raw = clone();
  mutate(raw);
  raw.summary.cells_beat = raw.verdicts.filter((v: any) => v.beat).length;
  raw.summary.cells_total = raw.verdicts.length;
  return parseReport(raw);
};

const mixed = make();
const allWins = make((raw) => {
  for (const v of raw.verdicts) { v.beat = true; v.ratio = 1.4; v.engine_rps = 140; v.rival_rps = 100; }
});
const allLosses = make((raw) => {
  for (const v of raw.verdicts) { v.beat = false; v.ratio = 0.5; v.engine_rps = 50; v.rival_rps = 100; }
});
const noRival = make((raw) => {
  for (const c of raw.contenders) if (c.id === "litserve") c.excluded = { reason: "did not start" };
  raw.cells = raw.cells.filter((c: any) => c.contender !== "litserve");
});

const BANNED = /\b(rps|p50|p95|p99|parity|concurrency|rss|median|mann|latency)\b/i;
const strings = (value: unknown, key = ""): string[] => {
  if (typeof value === "string") return key === "id" ? [] : [value];
  if (Array.isArray(value)) return value.flatMap((v) => strings(v));
  if (value && typeof value === "object") return Object.entries(value).flatMap(([k, v]) => strings(v, k));
  return [];
};
const words = (s: string): number => s.trim().split(/\s+/).length;
const byKind = (slides: Slide[], kind: string) => slides.filter((s) => s.visual.type === kind);

describe("the arc", () => {
  const slides = buildStory(mixed);
  test("opens with hook, race, rules, verdict and closes with proof and close", () => {
    expect(slides.map((s) => s.visual.type).slice(0, 4)).toEqual(["question", "race", "rules", "tally"]);
    expect(slides.map((s) => s.visual.type).slice(-2)).toEqual(["proof", "close"]);
  });
  test("one workload slide per workload, between the verdict and the fine print", () => {
    expect(byKind(slides, "duel")).toHaveLength(3);
    expect(slides[4]!.heading).toBe("Image classification (ResNet-18)");
  });
  test("the where-it-loses and the footprint slides exist for a mixed result", () => {
    expect(byKind(slides, "list")).toHaveLength(1);
    expect(byKind(slides, "compare")).toHaveLength(1);
    expect(slides.length).toBe(12);
  });
  test("slide ids are unique and every slide has a heading", () => {
    expect(new Set(slides.map((s) => s.id)).size).toBe(slides.length);
    for (const s of slides) expect(s.heading.length).toBeGreaterThan(2);
  });
});

describe("plain words", () => {
  for (const [name, report] of [["mixed", mixed], ["all wins", allWins], ["all losses", allLosses], ["rival excluded", noRival]] as const) {
    test(`${name}: no jargon, no 'fastest', short body copy`, () => {
      const slides = buildStory(report);
      for (const text of slides.flatMap((s) => strings(s))) {
        expect(BANNED.test(text)).toBe(false);
        expect(/fastest/i.test(text)).toBe(false);
      }
      for (const s of slides) expect(words(s.body)).toBeLessThanOrEqual(25);
      for (const s of byKind(slides, "duel")) expect(words((s.visual as any).takeaway)).toBeLessThanOrEqual(25);
    });
  }
});

describe("the race slide counts servers and ceilings apart", () => {
  const race = buildStory(mixed)[1]!;
  test("the engine leads the rows and the no-server ceilings come after every rival server", () => {
    const order = (buildStory(mixed)[1]!.visual as any).runners.map((x: any) => x.role);
    expect(order[0]).toBe("engine");
    expect(order.indexOf("ceiling")).toBeGreaterThan(order.lastIndexOf("server"));
  });
  test("rival servers and no-server runners are counted separately", () => {
    expect(race.body).toBe("Torviello engine against 2 well-known servers, plus 1 no-server runner as a ceiling, on the same machine.");
  });
  test("a no-server runner is marked as a reference lane", () => {
    const runners = (race.visual as any).runners;
    expect(runners.find((x: any) => x.id === "torch-raw").role).toBe("ceiling");
    expect(runners.find((x: any) => x.id === "fastapi-torch").role).toBe("server");
  });
});

describe("the verdict slide tells the truth in every outcome", () => {
  const verdict = (r: BenchmarkReport) => buildStory(r)[3]!;
  test("mixed: counts from the verdicts", () => {
    expect(verdict(mixed).heading).toBe("Faster in 2 of 6 comparisons.");
    expect((verdict(mixed).visual as any).items.map((i: any) => i.value)).toEqual([2, 2, 2]);
  });
  test("all wins says so and shows no losses", () => {
    expect(verdict(allWins).heading).toBe("Faster in every comparison.");
    // The only entry left is the no-server ceiling, never a rival result.
    const items = (byKind(buildStory(allWins), "list")[0]!.visual as any).items;
    expect(items.map((i: any) => i.title)).toEqual(["No-server runners"]);
  });
  test("all losses says so, shows zero wins and what happens next", () => {
    expect(verdict(allLosses).heading).toBe("Slower in every comparison.");
    expect((verdict(allLosses).visual as any).items[0].value).toBe(0);
    expect(verdict(allLosses).body).toContain("slow spots are where we work next");
    expect((byKind(buildStory(allLosses), "list")[0]!.visual as any).items).toHaveLength(7);
  });
  test("the body names the unit: tests at load levels, against other servers", () => {
    expect(verdict(mixed).body).toContain("3 tests at 2 load levels, against other servers");
  });
  test("a win, a tie and a loss keep the same slide shape and the same three equal figures", () => {
    const items = (verdict(mixed).visual as any).items;
    expect(items.map((i: any) => i.outcome)).toEqual(["win", "tie", "loss"]);
  });
});

describe("workload slides", () => {
  const duels = byKind(buildStory(mixed), "duel").map((s) => s.visual as any);
  test("the hero comparison uses the busiest level and says how many times", () => {
    expect(duels[0].multiple).toBe("1.2x faster");
    expect(duels[0].outcome).toBe("win");
    expect(duels[0].context).toBe("8 people ask at the same time");
    expect(duels[1].multiple).toBe("1.7x slower");
    expect(duels[2].multiple).toBe("no clear difference");
  });
  test("figures are answers per second in plain words", () => {
    expect(duels[0].engine.figure).toBe("264");
    expect(duels[0].engine.unit).toBe("answers every second");
  });
  test("a workload whose outcome changes with load says so", () => {
    const mixedLoad = make((raw) => {
      const v = raw.verdicts.find((x: any) => x.workload === "detect" && x.concurrency === 1);
      v.beat = true; v.ratio = 1.5; v.engine_rps = 75; v.rival_rps = 50;
    });
    const duel = byKind(buildStory(mixedLoad), "duel")[1]!.visual as any;
    expect(duel.takeaway).toBe("Ahead with one person at a time; behind with 8 at the same time.");
  });
});

describe("race, fine print and footprint", () => {
  test("the race names every contender and marks the excluded one as sitting out", () => {
    const race = byKind(buildStory(mixed), "race")[0]!.visual as any;
    expect(race.runners.map((r: any) => r.name)).toContain("Torviello engine");
    expect(race.runners.find((r: any) => r.id === "bentoml").sitsOut).toContain("FIXTURE");
    expect(race.runners.filter((r: any) => r.engine)).toHaveLength(1);
  });
  test("an extra excluded contender is shown as sitting out too", () => {
    const race = byKind(buildStory(noRival), "race")[0]!.visual as any;
    expect(race.runners.filter((r: any) => r.sitsOut !== null)).toHaveLength(2);
  });
  test("the fine print keeps LOCAL-ONLY, the date and the host", () => {
    const facts = (byKind(buildStory(mixed), "facts")[0]!.visual as any).items.join(" ");
    expect(facts).toContain("LOCAL-ONLY");
    expect(facts).toContain("2026-12-03");
    expect(facts).toContain("FIXTURE chip (synthetic)");
  });
  test("footprint says less or more truthfully", () => {
    const cmp = (byKind(buildStory(mixed), "compare")[0]!.visual as any).items;
    expect(cmp.map((i: any) => i.label)).toEqual(["Memory used", "Time to get ready", "Size on disk (TorchScript build plus libtorch)"]);
    expect(cmp[0].words).toBe("uses 58% less memory than the typical rival");
    expect(cmp[1].engine).toBe("0.9 seconds");
  });
  test("a report with no comparable rival omits the footprint slide instead of inventing one", () => {
    const lonely = make((raw) => {
      raw.cells = raw.cells.filter((c: any) => c.contender === "torviello");
      raw.verdicts = [];
    });
    expect(byKind(buildStory(lonely), "compare")).toHaveLength(0);
    expect(buildStory(lonely)[3]!.heading).toBe("No head-to-head result.");
  });
});
