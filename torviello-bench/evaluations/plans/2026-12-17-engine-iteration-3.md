# Engine Iteration 3 Implementation Plan

Part 1 is the plan (instrument first, then the verdict on E50, E51, E52, E60, E61, E63); Part 2 is the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]`.

**Goal:** Build a measurement that can separate a 10% change on the small request rows, use it to answer whether the engine is slower or faster on E50, E51, E52, E60, E61 and E63, and then use it to find and fix measured costs on every other part of the engine that it can reach.

**Architecture:** Today old and new binaries run in different processes at different minutes, so host drift (3 to 7x inside one binary) and an identical-bytes copy (0.84x to 1.47x) swamp the effect. The new instrument, `benchlib.process_eval.paired`, starts both engines at once and sends every request to both, alternating the order (AB, BA), and analyses the per-pair ratio. Drift hits both sides of a pair equally.

**Tech Stack:** Python 3.12 harness (`benchlib`), pytest; engine binaries from the cache (`89114de5` base, `a5dccea0` final, a byte copy as A/A control); no engine change. Verified 2026-12-17.

**Spec:** none; derived from this conversation and `evaluations/reports/2026-12-17-engine-iteration-3-proofs/spikes/spike1.md` (ticket 0079).

**Status:** 🚧 WIP (owner approved on 2026-12-17 and asked to improve the other parts along the way; see D2)

## What the operator does

1. Wait for a host that passes the gate (load1 <= 20, CPU busy <= 60%, AC power); never raise a limit.
2. `bench benchlib.process_eval.paired --a <binary> --b <binary> --rows E50,E51,E52,E60,E61,E63 --out DIR` (about 3 minutes
   per pair of binaries). Targets: A/A check 10 min, verdict 15 min, report 10 min.

## Logging and debugging

Harness only; no engine event changes. `paired` prints one line per row and block (`row`, `pairs`, `median_ratio`,
`ci_lo`, `ci_hi`), the gate reading at start and end of each block, and writes `paired.json` (every pair's walls, both
engines' CPU time per block). A block whose gate reading changes class (load1 over 20 at the end) is marked invalid and
rerun. Nothing logs request content.

## Scope

In: the other parts along the way (D2, Task 4); the `paired` module and its tests, the chart-04 median fix (done in `2e4737e4`), the A/A and positive controls, the
verdict on the six rows, reports A and B in the standard layout. Out of scope: an engine change without a measured cost (spike 1 found none on the six rows), push, merge, deploy of the landing page, production runs. Rival benchmarks are in scope since 2026-12-17 (D4, Task 5). W5/W6/W8-W10 keep their iteration 2 status.

### Gaps this plan closes

Spike 1 found that sequential runs cannot separate these rows (E50 old 0.095 to 0.315 ms inside one binary; copy/old
0.84 to 1.47). Chart 04 compared run 1 of each side and showed +72%/+102%; fixed to medians in `2e4737e4`.

## Alternatives considered

| Option | Why not |
|---|---|
| More sequential runs | the copy already moves 47%; 8 rounds did not separate anything |
| Pin CPUs | macOS has no affinity API |
| Quiet the host only | owner-controlled and unreliable (gate refused for hours) |
| Paired requests across two live engines | chosen: drift cancels inside each pair |

## Risks

| Risk | Mitigation |
|---|---|
| Two engines share the CPU and disturb each other | alternate A/B per request, one in flight at a time; A/A control exposes any bias |
| Position effect (second request is warmer) | randomise AB/BA per pair; analyse both orders separately |
| Fewer cores for E52 (forward uses all) | one engine busy at a time; same intra-op threads |

### Risks pinned by tests

Position bias -> `test_paired_order_is_balanced`; drift -> `test_paired_ratio_ignores_common_drift`; a bad statistic ->
`test_a_ten_percent_shift_is_detected_and_an_identical_pair_is_not`.

## Requirements

- FR-1 `paired` MUST send each request to both engines back to back, order random per pair, one request in flight.
- FR-2 It MUST report the median paired ratio with a bootstrap 95% CI (10,000 resamples, fixed seed).
- FR-3 A row is "faster"/"SLOWER" only if the CI excludes 1 in both blocks (repeated batch) and the A/A control for
  that row does not.
- FR-4 It MUST refuse a host that fails the gate (exit 3) and MUST NOT accept limit overrides.
- NFR-1 One A/A run of the six rows MUST finish in 5 minutes at n=2000 pairs per row.

## Acceptance: hypotheses and proofs

- **H0 (instrument is sound, A/A):** base vs its byte copy, six rows, two blocks: every row's CI contains 1 and its
  half-width is <= `T_AA`. Falsified if any row's CI excludes 1 or exceeds `T_AA`.
- **H1 (instrument is tighter):** the median CI width is <= 1/3 of the spike 1 spread of the copy against base (copy/old
  0.84 to 1.47, width 0.63). Falsified if wider.
- **H2 (instrument can detect):** a positive control (one engine started with a config known to cost more, chosen in Task 1
  from `config.rs`, expected +10% or more) is flagged "SLOWER" on E52 and the six-row set in both blocks. Falsified if missed.
- **H4 (other parts):** for each part of the request path outside the logged stages (HTTP, auth, parse, respond), start-up
  (E01) and the lifecycle rows, the paired instrument gives a verdict; a fix is made only for a cost that is separated
  and larger than 10% of its row, and passes if the paired CI of the fixed binary against base excludes 1 on that row
  in both blocks and no other row is SLOWER. Falsified if a fix is made without a separated cost, or if it regresses a row.
- **H3 (verdict):** base vs final on the six rows: each row ends faster, SLOWER or overlap, from two blocks. No
  threshold; overlap is reported as "no claim". Falsified only if the instrument fails H0 to H2 (then not settled).

### Named thresholds

| Name | Value | Frozen when |
|---|---|---|
| `T_AA` | CI half-width on A/A | set from the first A/A block of Task 1 (never above 5%), then never edited |
| `T_PAIRS` | 2000 pairs per row per block | now |
| `T_BOOT` | 10,000 resamples, seed 7 | now |
| `T_MOVE` | 10% median move = "not settled" when overlapping | iteration 1 rule |

### Fault-injection matrix

| Id | Input edited | Expect |
|---|---|---|
| F1 | host load above gate at start | exit 3, no `paired.json` |
| F2 | engine B killed mid-block | the block is invalid and rerun, not averaged |
| F3 | A and B given the same binary path | ratio CI contains 1 (also H0) |
| F4 | order fixed to AB only | the position test fails |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| two engines, one binary | 2000 pairs | CI contains 1 | FR-2 | `test_a_ten_percent_shift_is_detected_and_an_identical_pair_is_not` |
| drift of +50% over time on both | analysis | ratio unchanged | FR-1 | `test_paired_ratio_ignores_common_drift` |
| busy host | start | exit 3 | FR-4 | `test_paired_refuses_a_busy_host` |

## Execution contract: one shot, nothing left open

### Preflight gate

Needed from the owner: approval of this plan; a quiet host for 25 minutes in total. Present already: binaries in
`~/.cache/torviello/candidate` (rebuilt 2026-12-17, same source as the iteration 2 binaries, different bytes; the
reports say so), libtorch 2.15, the fixture symlinks. If a binary is missing, print the list and stop.

### Rules

- No stub, TODO, skip or deferred item. A spike ends in a working procedure or a stop with the failing proof.
- `T_AA` is frozen once from the first A/A block and never edited. By-design limits go in the reports as BLOCKED with a ticket.
- Done means proven: H0 to H3 each have a verdict with run ids in `proof-log.md`; fmt, bench pytest and gates green.
- If H0 fails, stop at Task 1 and report: the six rows stay "not settled" and no verdict is written.
- Out of scope for the run: merge, push, production runs.

## Global Constraints

Host gate never raised; one Cargo command at a time (none are needed); CPU bounded (`nice -n 10`); commits local only;
no attribution lines.

## Review Focus

Does the pairing really cancel drift (read the order randomisation and the ratio analysis first)? Is the A/A control run
against the same code path as the real pair?

## Decisions (all settled)

- D1 Paired requests across two live engines (owner chose "fix the instrument first" on 2026-12-17).
- D2 Owner asked on 2026-12-17 to improve the other parts along the way. Engine changes are allowed only for costs the paired
  instrument separates (H4); W5/W6 stay blocked on dependency approvals and W8 to W10 stay with their own tickets.
- D4 Owner asked on 2026-12-17 for the comparison with the other engines for the landing page. The existing competitive
  harness (`just bench-compete`, schema `torviello.bench.compete/1`, report folder `<date>-competitive-cpu`) is rerun with the
  iteration 3 binary; the result is synced into `torviello-landing/web` with `sync-benchmark.ts` and committed locally. It
  stays labelled LOCAL-ONLY (one Mac, a stated protocol); no deploy, no push.
- D3 Binaries are the rebuilt ones; no claim crosses days.

## File Structure

| Source | Test |
|---|---|
| `torviello-bench/benchmarks/benchlib/process_eval/paired.py` | `torviello-bench/benchmarks/tests/test_paired.py` |
| `.../process_eval/compare_charts.py` (chart 04 median, done) | `tests/test_process_eval.py` |

## Tasks

### Task 1: The paired instrument and the A/A check (H0, H1, F1-F4)

**Tests:** `test_paired.py`: `test_paired_order_is_balanced`, `test_paired_ratio_ignores_common_drift`,
`test_a_ten_percent_shift_is_detected_and_an_identical_pair_is_not`, `test_paired_refuses_a_busy_host`.
**Creates:** `paired.py`, `test_paired.py`. **Interfaces:** `paired_ratio(a: list[float], b: list[float], seed: int = 7) ->
tuple[float, float, float]` (median ratio b/a, ci_lo, ci_hi); `run(args) -> int`.

- [ ] Add the four tests; run, expect FAIL (module missing).
- [ ] Implement `paired.py`; run, expect PASS; mutate the order randomiser to fixed AB and see the balance test fail.
- [ ] Commit `feat(bench): add paired request-level comparison of two engines`.
- [ ] Run A/A (base vs copy), two blocks; freeze `T_AA`; record in `proof-log.md`.

**Acceptance:** H0, H1, F1 to F4.

### Task 2: Positive control and the verdict (H2, H3)

- [ ] Pick the cost-adding config from `config.rs` and run the positive control on the six rows, two blocks.
- [ ] Run base vs final, two blocks; mark each row; recheck any SLOWER row with 30+ cycles and 8 rotated runs plus the copy.
- [ ] Commit `docs(bench): record the paired verdict on the six rows`.

**Acceptance:** H2, H3.

### Task 3: Other parts along the way (H4)

- [ ] Spike 2: with `paired`, base vs base-plus-profile of the outside-stage share on E50, E60 and the health/auth rows;
  name the cost (allocation, parse, middleware) with a measured share before choosing a fix.
- [ ] For each separated cost: test first (red), fix, green, mutate the test once, one commit per fix, then paired
  base vs fixed (two blocks) and the lifecycle rows including E01 (start-up recheck, six rounds).
- [ ] Gates after each fix batch: fmt, clippy (default, torchscript, all features), `cargo test --workspace --locked`,
  coverage >= 99%, bench pytest; one Cargo command at a time, `-j 2`, `nice -n 10`.

**Acceptance:** H4.

### Task 4: Reports and ticket

- [ ] Report A (`R/<date>-engine-process-eval-3/`) and report B (`R/<date>-engine-iteration-3-proofs/`) in the
  standard layout via `report.py`, `compare_charts` (chart 04 with medians), `compare_report`; recalc the workbook.
- [ ] Verdicts H0 to H3 in the proof README; log ticket 0079; commit locally.

**Acceptance:** every hypothesis has a verdict with evidence.

## Part 2: test specification

`test_paired.py`
- `test_paired_order_is_balanced(n=2000)`: the share of AB orders is 0.5 +- 0.03.
- `test_paired_ratio_ignores_common_drift`: b = a x 1.0, both multiplied by a ramp 1.0 to 1.5; the CI contains 1.
- `test_a_ten_percent_shift_is_detected_and_an_identical_pair_is_not`: b = 1.1 a with 5% noise gives ci_lo > 1; b = a gives a CI containing 1.
- `test_paired_refuses_a_busy_host`: a gate reading over limit returns exit 3 and writes no file.

### Task 5: Competitive comparison for the landing page (D4)

- [ ] Preflight: `oha`, Java (TorchServe), contender environments (`uv sync` in each `contenders/*`), versions lock; the host
  limit of the competitive harness (load1 < 5, AC power) is its own and is never raised. Stop and report if it refuses for an hour.
- [ ] Run manifest, tune, campaign, runtimes, soak, faults, report with the iteration 3 binary into
  `R/2026-12-17-competitive-cpu/`; a claim "faster" or "SLOWER" follows the harness's own rule (every run beyond every run).
- [ ] `bun run scripts/sync-benchmark.ts <results.json>` in `torviello-landing/web`, run the landing tests and build, commit
  locally with the report. The data keeps its LOCAL-ONLY label; rivals the harness excludes stay excluded with the reason.

**Acceptance:** the landing build passes on the new data and every figure on the page traces to `results.json` (sha256 recorded).
