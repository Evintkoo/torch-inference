// Copyright (c) 2026 Torviello.
// LP-17: the fixed words of the report page. Nothing here states a result:
// every figure, ranking and verdict sentence is derived from the data.
export const views = [
  { id: "plain", label: "Plain language" },
  { id: "technical", label: "Technical" },
] as const;

export const page = {
  eyebrow: "Benchmark report",
  title: "Torviello benchmark",
  intro:
    "We ran the Torviello engine and well-known alternatives on the same computer, under the same rules, and counted how many requests each one answers per second and how quickly it replies. This page shows every result, including the tests where the engine does not win.",
  scope:
    "This is a single-machine, local run. It says nothing about other hardware or about production traffic.",
} as const;

export const technical = {
  methodTitle: "Method",
  resultsTitle: "Results by workload",
  resultsNote:
    "Medians over the repeated runs; the spread column is the run minimum to maximum requests per second. Rows with a rejected parity check are shown for transparency and excluded from every verdict.",
  statsTitle: "Statistical verdicts",
  statsNote:
    "Ratio is engine requests per second divided by the fastest comparable rival's, both medians. The p-value is one-sided Mann-Whitney U on the per-run rps, testing that the engine is faster. A win needs the verdict's own beat flag; a ratio above 1 with no beat flag is reported as unproven.",
  faultsTitle: "Fault injection",
  faultsNote:
    "Each row edits exactly one input and checks the harness notices. An instrument that cannot fail proves nothing.",
  reproduceTitle: "Reproduce and verify",
  limitsTitle: "Limits",
} as const;
