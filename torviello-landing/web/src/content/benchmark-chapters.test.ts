// Copyright (c) 2026 Torviello.
// LP-25: the story of each test is read from the report, wins, ties and losses alike.
import { expect, test } from "bun:test";

import fixture from "../../tests/fixtures/benchmark-results.fixture.json";
import { chapters, duration, openingWords } from "./benchmark-chapters";
import { parseReport } from "./benchmark-report";

const report = parseReport(structuredClone(fixture));
const byId = (r = report) => Object.fromEntries(chapters(r).map((c) => [c.id, c]));

/** The fixture with rival servers in the verdicts and a small model in one test. */
function realistic() {
  const raw = structuredClone(fixture) as any;
  for (const v of raw.verdicts) v.fastest_rival = "fastapi-torch";
  for (const v of raw.verdicts.filter((x: any) => x.workload === "tts")) Object.assign(v, { beat: true, ratio: 9.2, engine_rps: 17918, rival_rps: 1947 });
  for (const c of raw.cells.filter((x: any) => x.workload === "tts")) {
    const rps = { torviello: 17918, "torch-raw": 61025.5, "fastapi-torch": 1947, litserve: 1567 }[c.contender as string]!;
    Object.assign(c, { min_rps: rps, max_rps: rps });
    c.median.rps = rps;
  }
  raw.summary.cells_beat = raw.verdicts.filter((v: any) => v.beat).length;
  return parseReport(raw);
}

test("a win, a tie and a loss each get an honest headline", () => {
  const c = byId();
  expect(c["classify-resnet18"]!.headline).toBe("20% more answers than Raw torch");
  expect(c["tts"]!.headline).toBe("Level with Raw torch");
  expect(c["detect"]!.headline).toBe("Behind Raw torch by 40%");
  expect(byId(realistic())["tts"]!.headline).toBe("9.2 times as many answers as FastAPI + torch");
});

test("the chart has servers only, one group per load, on a linear axis from zero", () => {
  for (const c of chapters(report)) {
    expect(c.chart.scale.kind).toBe("linear");
    expect(c.chart.scale.lo).toBe(0);
    expect(c.chart.groups.map((g) => g.heading)).toEqual(["8 requests at once", "1 request at a time"]);
    for (const row of c.chart.groups.flatMap((g) => g.rows)) expect(["engine", "rival"]).toContain(row.tone);
  }
});

test("a contender that failed the answer check is named, not charted", () => {
  const detect = byId()["detect"]!;
  expect(detect.chart.groups.flatMap((g) => g.rows).map((r) => r.id)).not.toContain("litserve");
  expect(detect.chart.note).toContain("LitServe");
});

test("the limit is the model alone, with each server's share of it", () => {
  const tts = byId(realistic())["tts"]!;
  expect(tts.limit).toEqual({
    alone: "61,026",
    shares: [
      { name: "Torviello engine", percent: 29, tone: "engine" },
      { name: "FastAPI + torch", percent: 3, tone: "rival" },
    ],
  });
  expect(tts.heavy).toBe(false);
});

test("a report without model-only runs has no limit and no claim about the model's weight", () => {
  const raw = structuredClone(fixture) as any;
  raw.cells = raw.cells.filter((c: any) => c.contender !== "torch-raw");
  for (const v of raw.verdicts) v.fastest_rival = "fastapi-torch";
  raw.contenders = raw.contenders.filter((c: any) => c.id !== "torch-raw");
  for (const c of chapters(parseReport(raw))) expect([c.limit, c.weight]).toEqual([null, null]);
});

test("the time for a million requests is told only for a clear win of two times or more", () => {
  expect(byId(realistic())["tts"]!.million).toBe("One million requests at this pace take 56 seconds. With FastAPI + torch they take 8 min 34 s.");
  expect(byId()["classify-resnet18"]!.million).toBeNull();
  expect(byId()["tts"]!.million).toBeNull();
});

test("light models come first and the heavy ones close the story", () => {
  const order = chapters(realistic());
  expect(order.map((c) => c.heavy)).toEqual([false, true, true]);
  expect(order[0]!.id).toBe("tts");
});

test("the opening counts the clear wins and names where the lead ends", () => {
  expect(openingWords(chapters(realistic()))).toBe(
    "9.2 times as many answers per second as the fastest rival server in 1 of 3 tests. Image classification (ResNet-18): 20% more answers than FastAPI + torch. Object detection: behind FastAPI + torch by 40%.",
  );
  expect(openingWords(chapters(report))).toBe("No test has a lead of two times or more. Every result is below.");
});

test("durations read as people say them", () => {
  expect([duration(5.51), duration(55.8), duration(513.6), duration(6472)]).toEqual(["6 seconds", "56 seconds", "8 min 34 s", "1 h 48 min"]);
  expect(duration(3599.8)).toBe("1 h 0 min");
});
