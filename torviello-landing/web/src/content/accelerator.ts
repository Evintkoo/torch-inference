// Copyright (c) 2026 Torviello.
// LP-23: the newest ResNet-18 run on the Neural Engine, read straight from the
// bench unit's report. Every figure is a median over the rounds of that file.
import run from "@torviello/bench/evaluations/reports/2026-12-25-resnet18-quiet/accel-1.3.0.json";

import { linearScale, linearTicks } from "../lib/chart-scale";
import { fmtRps, type ChartData } from "./benchmark-derive";
import type { Slide } from "./benchmark-story";

interface Row {
  round: number;
  arm: string;
  clients: number;
  rps: number;
  errors: number;
}

export interface Measured {
  median: number;
  min: number;
  max: number;
}

const NAMES = {
  "engine-coreml": "Torviello engine",
  "fastapi-ort-coreml": "FastAPI + ONNX Runtime",
  "fastapi-torch": "FastAPI + torch, CPU",
} as const;
export type Arm = keyof typeof NAMES;
const ARMS = Object.keys(NAMES) as Arm[];

export function measured(rows: readonly Row[], arm: Arm, clients: number): Measured {
  const own = rows.filter((row) => row.arm === arm && row.clients === clients);
  if (own.length < 3 || own.length % 2 === 0 || own.some((row) => row.errors > 0 || !(row.rps > 0))) {
    throw new Error(`accelerator: ${arm} with ${clients} clients needs an odd number of error-free rounds, 3 or more`);
  }
  const rps = own.map((row) => row.rps).sort((a, b) => a - b);
  return { median: rps[(rps.length - 1) / 2]!, min: rps[0]!, max: rps.at(-1)! };
}

/** The engine against the server that runs the same model on the same chip. */
export function acceleratorPair(rows: readonly Row[], clients: number) {
  const engine = measured(rows, "engine-coreml", clients);
  const rival = measured(rows, "fastapi-ort-coreml", clients);
  // A win only when the slowest engine round beats the fastest rival round.
  return { engine: engine.median, rival: rival.median, win: engine.min > rival.max, times: (engine.median / rival.median).toFixed(1) };
}

const CLIENTS = 2;
export const accelerator = {
  version: "1.3.0",
  date: "2026-12-25",
  clients: CLIENTS,
  rivalName: "FastAPI + ONNX Runtime",
  ...acceleratorPair(run.rows, CLIENTS),
};

const people = (clients: number): string => (clients === 1 ? "one request at a time" : `${clients} requests at once`);

export function acceleratorChart(clients: number): ChartData {
  const pair = acceleratorPair(run.rows, clients);
  const rows = ARMS.map((arm) => {
    const { median, min, max } = measured(run.rows, arm, clients);
    return { id: arm, label: NAMES[arm], value: median, text: fmtRps(median), lo: min, hi: max, tone: arm === "engine-coreml" ? ("engine" as const) : ("rival" as const) };
  });
  const { ticks, hi } = linearTicks(Math.max(...rows.map((row) => row.hi)), 4);
  return {
    title: `ResNet-18 on the Neural Engine, ${people(clients)}`,
    finding: `The engine answers ${fmtRps(pair.engine)} per second, ${pair.times} times as many as ${accelerator.rivalName} with the same model on the same chip.`,
    unit: "answers per second (median of rounds, whisker = slowest to fastest round)",
    scale: linearScale(hi),
    ticks,
    groups: [{ rows }],
    note: "The first two rows run the same model on the Neural Engine. The FastAPI + torch row runs on the CPU, so it compares different hardware.",
  };
}

export const acceleratorSlide: Slide = {
  id: "neural-engine",
  heading: `New in ${accelerator.version}: the Neural Engine.`,
  body: "ResNet-18, a realistic photo model, on the AI chip of the same Mac. Both servers run the same model on that chip.",
  visual: {
    type: "duel",
    engine: { name: "Torviello engine", value: accelerator.engine, figure: fmtRps(accelerator.engine), unit: "answers every second" },
    rival: { name: accelerator.rivalName, value: accelerator.rival, figure: fmtRps(accelerator.rival), unit: "answers every second" },
    multiple: `${accelerator.times} times as fast`,
    outcome: accelerator.win ? "win" : "tie",
    context: `${accelerator.clients} people ask at the same time`,
    takeaway: `Measured with version ${accelerator.version} on ${accelerator.date}. The other tests here ran on the CPU.`,
  },
};

