---
name: engine-improvement-iteration
description: Use when running another improvement iteration on the torviello engine — designing fixes for weak points from a per-process evaluation or performance review, planning them, implementing and testing them, benchmarking the new binary against the old one, or writing the results report, before/after comparison and charts. Also use when asked "where is the report", "compare to the old engine", or "is it faster".
---

# Engine improvement iteration

## Overview

One iteration takes the weak points of the last per-process evaluation through design, plan, implementation, tests
and benchmarks, and ends with proof. **Core principle: a claim about old vs new comes only from runs of both binaries
interleaved on the same host in the same session, and the deliverable has the same structure as the last
evaluation plus a marked comparison.** Numbers from different days are never compared: host load alone moves every
row.

This skill wraps the repo rules; it does not replace them. Follow `AGENTS.md`, GOV-06..GOV-11 and the user's
`PLAN-FORMAT.md`. Exact commands are in [commands.md](commands.md).

## The iteration: phases, artifacts, gates

`<date>` is today, `<topic>` a short slug. `R = torviello-bench/evaluations/reports`. If a folder for `<date>`
already exists, append `-2`; never overwrite a report.

| # | Phase | Leaves behind | Gate to go on |
|---|---|---|---|
| 0 | Ticket | `torviello-roles` ticket, started, with the owner's direction logged | ticket exists (GOV-11) |
| 1 | Design | spikes that measure each weak point's share **before** choosing a fix (`R/<date>-<topic>-proofs/spikes/`); designs in the plan | every fix targets a measured cost |
| 2 | Plan | `torviello-bench/evaluations/plans/<date>-<topic>.md` in PLAN-FORMAT: falsifiable hypotheses H1..Hn with thresholds, fault matrix, preflight list | owner approves; thresholds frozen |
| 3 | Baseline | the **old binary is the one the last report measured** (`meta.binary_sha256` in its `results.json`), saved as `~/.cache/torviello/baseline/torviello-engine-<sha8>`; if missing, build it at that report's `meta.git_commit`. A/A runs `baseline-a/`, `baseline-b/`; `band.json` | two old-binary runs that passed the host gate |
| 4 | Execute | one commit per fix, test first; each fix's test mutated once and seen to fail | red → green → mutation fails the test |
| 5 | Test | gates green: fmt, clippy (default, `torchscript`, all features), tests, coverage ≥ 99%, bench pytest | all green, flakes root-caused, not retried away |
| 6 | Benchmark | `after/old-1, new-1, old-2, new-2, old-3, new-3`, then `after/scaling-old`, `after/scaling-new` | each run passed the host gate (see below) |
| 7 | Compare | `interleaved.json`; `verdict.json` against the band **and** `verdict-old-control.json` (old runs against the same band) | every SLOWER row investigated (below) |
| 8 | Report | the two report sets below, sent to the owner | every hypothesis has a verdict with evidence |

## Host gate

`run` and `scaling` refuse a busy host and exit 3: load1 > 20, CPU busy > 60% or battery power; `scaling` also marks
a level invalid when other processes use more than 2 cores. **Never raise `--max-load`, `--max-cpu-busy` or
`--max-foreign-cores` to get a run through.** On exit 3, wait and rerun that run. If the host stays refused for an
hour, ask the owner (for example, whether to pause Docker; you never stop it yourself). If the owner says "generate
it now", build the report from the runs that passed and label every unsettled row; do not start new runs on a
refused host.

## Weak points you cannot fix

A weak point ends as **blocked** when the fix needs something only the owner can give (a dependency approval, a
corpus, access): name exactly what is needed. It ends as **out of scope** when another ticket or plan owns it: name
that ticket. Both go in the targets table with the reason; neither is left as "todo".

## The deliverable (the owner asks for exactly this)

**A. New evaluation report, same structure as the last one:** `R/<date>-engine-process-eval/`
- `results.json` and `engine-phase-a.log` from the **most typical new run**: `compare typical` prints it.
- `scaling.json` from `after/scaling-new`.
- `report.py` output: `engine-process-evaluation.md`, `.xlsx` (recalculated, 0 formula errors, lookups spot-checked),
  `inventory.json`, `media/01..09`. The raw inventory is the last report's `inventory.json` without its `eval_id`
  and `measurement` keys; update the rows whose behavior changed before generating.
- `README.md` with the previous README's sections (Files, Subject and conditions, Results, Scaling, Charts, Not
  measured) **plus** "Before and after" (from `interleaved.json`) and "Targets from the performance review" (one
  row per weak point: met, partly met, not met, blocked, out of scope).

**B. Proof folder with the marked comparison:** `R/<date>-<topic>-proofs/`
- `proof-log.md`: chronological record — baseline, fault injections, spikes, measurements, debugging, gates.
- `README.md`: verdict on every hypothesis (holds, partly falsified, falsified, blocked, not settled) with the
  deciding evidence; commits; mutation checks; gates; decisions needed from the owner.
- `results-head.md` (hand-written: weak point → old → new → result → commits; warnings; notes), then
  `compare_charts` → `media/01..10` and `compare_report --head results-head.md` → the results file.
  These charts are the evaluation's nine figures with old and new overlaid and every process marked
  **faster** / **SLOWER** / overlap, plus `10-change-per-process`.

Deliver all of A and B even when the owner says "generate it now": a busy host changes the wording, not the set.

## What you may claim

| Evidence | You may write | You may not write |
|---|---|---|
| Every new run beyond every old run (interleaved) | "faster" / "slower", with the median change | — |
| Runs overlap | "overlap: no claim", listing rows whose medians moved > 10% as **not settled** | "noise", "no change", "regression" |
| Single-run sweep (scaling, input size) | direction only: "points to …, not proof" | a percentage as a result |
| SLOWER on a row the change never touched | nothing yet: run the recheck first | "regression" before the recheck |
| Frozen band flags rows | run the old binary against the same band; if old fails too, the band measures drift | "47 regressions" |
| Threshold missed by the measured result | "partly met" / "falsified", with the number | a new threshold |
| Host gate failed or other processes > 2 cores | the result, labelled with the load | "valid scaling" |

**A scaling direction is settled** only by two sweeps per binary, alternated (old, new, old, new), agreeing at
every level.

**"No regression" needs two interleaved batches** on a host that passed the gate, with no SLOWER row left after
rechecks. Until then the README says "not settled" and the warning goes at the top of the results file.

**Recheck for a SLOWER row** (it took 5 cycles to fake one): run that row alone with more cycles (30+), 8 runs per
binary in rotated order, including a byte-identical copy of the old binary as a control. If the copy is as "slow" as
the new binary, it is the host. If only the new binary is slow, it is a regression: open a defect per the bug-report
standard.

## Red flags — stop and fix

- Comparing this report's numbers with an earlier report's numbers.
- Inventing new file names or a new layout instead of `report.py` + `compare_charts` + `compare_report`.
- Skipping the charts or the marks because time is short.
- Editing a frozen threshold, or re-freezing the band, after seeing data.
- "Slower in every run" on a row with 5 cycles, reported without the recheck.
- A summary that headlines the wins and leaves the slowdowns for the bottom.
- Saying "done" with a gate red, a flaky test retried until green, or a hypothesis without a verdict.

## Common mistakes

| Mistake | Fix |
|---|---|
| Plan written to `docs/superpowers/plans/` | this repo's plans live in `torviello-bench/evaluations/plans/` |
| Benchmarking a stale binary | check the binary's sha and mtime against the commit; save it by sha |
| Scaling fields written by position | `ConcurrencyRow` fields after `KW_ONLY` are keyword-only; pass them by name |
| Body-limit or middleware layer added router-wide | a router layer costs every GET allocations (T-REQ-4/5); scope it to the routes that need it |
| Workbook sent without recalculation | run the xlsx skill's `recalc.py`; 0 errors, then check 2–3 lookups by hand |
