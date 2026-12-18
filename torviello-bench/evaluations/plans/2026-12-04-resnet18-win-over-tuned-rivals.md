# ResNet-18 Win Over Tuned Rivals Implementation Plan

This document is the plan (Part 1) and the test specification (Part 2) for ticket 0067.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use checkbox (`- [ ]`) syntax.

**Status:** 📋 PLANNED (ticket 0067). Evidence is campaign 2 (`evaluations/reports/2026-12-04-competitive-cpu/state.json`), read before this plan.

**Goal:** Make the engine beat the fastest parity-passing rival on ResNet-18 at 1 and 2 clients under the unchanged beat rule, with every contender tuned by the same stronger method.

**Architecture:** (1) Tuning becomes robust: the grid is swept `TUNE_ROUNDS` (3) times in interleaved order, the score of a config is the median over rounds, and it is the sum of per-concurrency throughput at 1 and 2 clients (the two concurrencies the campaign measures), identical for all contenders. (2) The engine gets the compute lever L1 of plan 0065: the ResNet asset is optionally shipped frozen with fused conv and batchnorm, behind a flag that defaults off, and is enabled only if it passes the parity gate and measures at least `T_LEVER` faster. (3) Campaign 3 runs in a new report; campaigns 1 and 2 stay published as records.

**Tech Stack** (verified 2026-12-04): Python 3.12, uv, pytest, oha 1.17.0, torch 2.x (TorchScript `torch.jit.freeze`, `optimize_for_inference`), Rust `tch` 0.27 (no freeze API; the lever ships in the exported asset), engine release binary.

**Spec:** AC-BENCH-09 (beat rule, unchanged), AC-BENCH-08 (quiet host), AC-BENCH-02 (same harness and same tuning method for every contender), AC-BENCH-03 (parity before timing), RP-016; plan 0065 lever L1 and L4.

## Evidence (why this plan exists)

| Observation (campaign 2, ResNet-18) | Number |
|---|---|
| Engine at 1 client / 2 clients, rps | 64.2 / 72.9 (config 2 workers x 1 thread) |
| Fastest rival bentoml, rps | 74.7 / 77.2 (config 1 worker x 2 threads) |
| Ratio, p | 0.859, 0.7897 / 0.945, 0.2738 |
| Engine rps in the 4 s tuning sweep at 2 clients, 2x1 / 1x2 | 129.9 / 115.4 |
| Same config measured in the campaign | 72.9 |
| Other 10 cells | beat, ratio 6.1 to 11.1 |

Findings: (a) the engine config was frozen from one 4 s sample taken on a busy host and was 1.8x off the later measurement, so the choice between 2x1 and 1x2 was noise; (b) tuning only at 2 clients picks a config that wastes a core at 1 client (2x1 uses one thread per request); (c) the engine path around the forward pass is already lean (`runtime/torchscript.rs`: one copy in, `no_grad`, one copy out), so no per-request code lever is large against a roughly 13 ms forward; (d) the forward itself has no execution lever applied. UNCERTAIN: how much a frozen graph gains (a single-thread A/B under load 58 gave 15% on the minimum, not usable as evidence).

## What the operator does

1. Wait for a quiet host (`load1 < 5`, CPU busy < 40%, AC power or the owner battery override). Run `just bench-compete`. Time target: 35 minutes (tuning grows from about 4 to about 12 minutes).
2. Read `results.json` and the report page; nothing else to run.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `tune_round_done` | info | `tuning.sweep` | contender, workload, config, concurrency, round, rps | per grid point per round |
| `tune_choice` | info | `tuning.sweep` | contender, workload, chosen config, score, spread across rounds | per workload |
| `tune_unstable` | warn | `tuning.sweep` | contender, workload, spread | when spread across rounds exceeds `T_SPREAD` |
| `lever_decision` | info | `compete.lever` | lever id, parity verdict, speedup, enabled | once per lever |

Production runs print one info line per event above; every failure is diagnosable from them. No model content, no tokens, no raw errors are logged. Alert rule: a `tune_unstable` line means the host was too noisy and the tuning must be redone, never accepted. Runbook: rerun `tune` after the host is quiet. A test per event is in Part 2. Log size: under 200 KB per campaign.

## Scope

In scope: `tuning.py`, `compete.py`, `report.py` (limit text), an optional frozen ResNet asset in the shared export, specs, docs, tests, campaign 3. Out of scope: thresholds, rival code, the container lane (ticket 0063), any change that only helps the engine row (rivals get the same tuning method and may load the same frozen asset: fairness rule FR-4).

## Stack and versions

| Item | Version | Source |
|---|---|---|
| Python | 3.12 | `uv run python -V` |
| oha | 1.17.0 | host manifest |
| tch | 0.27.0 | engine `Cargo.toml` |
| Beat rule | margin 1.05, alpha 0.05, p99 no worse, 5 runs, burn-in 1 | `campaign.RULE`, unchanged |

## Gaps this plan closes

Tuning decided on one noisy sample; tuning scored one concurrency; no compute lever on a compute-bound model; the report claimed a beat that depended on rivals being under-tuned.

## Alternatives considered

| Option | Verdict |
|---|---|
| Hand-set the engine to 1x2 | Rejected: a guess; the method must serve every contender |
| Longer single sweep | Rejected: does not remove the 2-config noise, median of rounds does |
| Quantize or lower precision | Rejected: changes outputs, fails parity |
| Fork `tch` to add freeze | Rejected: a new dependency fork; the asset route needs none |
| Drop ResNet-18 from the verdicts | Rejected: hides a loss |

## Risks

| Risk | Pinned by |
|---|---|
| Host noise again flips the choice | `T-TUNE-2`, `T-TUNE-3` |
| Score at 1 client favors a config that loses at 2 | `T-TUNE-1` |
| Frozen asset changes outputs | `T-LEVER-1`, fault F3 |
| The lever helps the engine only | `T-LEVER-2` |
| The rewrite weakens a gate | `T-GATE-1` |

## Requirements

- **FR-1** Tuning MUST run each grid point in `TUNE_ROUNDS` interleaved rounds and score by median.
- **FR-2** The score MUST sum throughput at every concurrency the campaign measures.
- **FR-3** A round spread above `T_SPREAD` MUST abort the tuning with `HostBusy`-style failure, not freeze a config.
- **FR-4** Every contender MUST use the same tuning method and the same model asset.
- **FR-5** A lever MUST pass the parity gate (`T_PARITY`) and measure at least `T_LEVER` before it is enabled.
- **NFR-1** No threshold, rule or gate may be loosened.

## Acceptance: hypotheses and proofs

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | Median-of-rounds tuning picks the same config in two independent tunings | run `tune` twice on a quiet host | the chosen config differs for any contender and workload |
| H2 | With the stronger tuning the engine beats the fastest rival at ResNet-18, 1 and 2 clients | campaign 3, 5 runs, burn-in 1 | any of the two cells has ratio < 1.05 or p >= 0.05 or worse p99 |
| H3 | The frozen asset keeps outputs within `T_PARITY` | parity gate on the frozen asset | gate returns fail |
| H4 | The frozen asset is at least `T_LEVER` faster at equal threads | paired interleaved A/B on a quiet host | speedup < `T_LEVER` |
| H5 | The other 10 cells still beat | campaign 3 verdicts | any of them stops beating |
| H6 | If H2 fails after Tasks 1 and 2, a lower-level lever (channels_last asset, then a native freeze shim) closes it | paired A/B on a quiet host, then campaign 4 | still not beating after both levers, then the report states the cells not won and why |

| Threshold | Value |
|---|---|
| `T_MARGIN` | 1.05 (unchanged) |
| `T_P` | 0.05 (unchanged) |
| `T_PARITY` | the existing parity tolerance (unchanged) |
| `TUNE_ROUNDS` | 3 |
| `T_SPREAD` | 0.15 of the median |
| `T_LEVER` | 1.05 |

Fault-injection matrix (edit one input, expect a named result):

| Id | Input edited | Expect |
|---|---|---|
| F1 | one tune round replaced by a 5x slower run | `tune_unstable`, tuning aborts, exit code 1 |
| F2 | grid reduced to one config | tuning refuses (needs at least two) |
| F3 | frozen asset weights perturbed by 1e-3 | parity gate fails, lever stays off |
| F4 | concurrency list in the score omits 1 | `T-TUNE-1` fails |
| F5 | rival tuned with fewer rounds | harness refuses mixed methods |

Given/When/Then: Given a quiet host, when tuning runs, then each config has 3 rounds and one chosen score (FR-1, `T-TUNE-2`). Given a spread above `T_SPREAD`, when tuning ends, then it fails (FR-3, `T-TUNE-3`). Given the frozen asset, when parity runs, then it passes before timing (FR-5, `T-LEVER-1`).

## Execution contract: one shot, nothing left open

**Preflight gate.** Needed: a quiet Mac (load1 < 5, CPU busy < 40%, AC or `BENCH_ALLOW_BATTERY=1`), `~/.cache/torviello/libtorch/torch`, the release binary, `oha`. If any is missing, print the list and stop.

No stub, TODO, skip or placeholder. A lever that fails H3 or H4 stays off and is recorded as measured, not hidden. Thresholds above are frozen once. Done means H1 to H5 hold on evidence (run ids in the ticket log) and lint and tests are green; if H2 fails after the lever and the tuning, stop and report with the verdict table, do not edit a threshold. If it fails partway, stop at the failing task and leave the tree clean. Out of scope: commit, push, merge (need the owner).

## Global Constraints

`nice -n 10`, Rust `-j 2`, never overlap Cargo, never kill user processes, tests next to code, plans in this format.

## Review Focus

Does any change give the engine something the rivals lack? Is every tuned number from a quiet host?

## Decisions (all settled)

Median of 3 rounds; sum over concurrencies 1 and 2; abort on spread; asset-based lever with a default-off flag.

## File Structure

| Source | Test |
|---|---|
| `benchlib/tuning.py` | `tests/test_tuning.py` |
| `benchlib/compete.py` | `contenders/_shared/tests/test_campaign.py` |
| shared export (frozen asset) | `contenders/_shared/tests/test_export.py` |

## Tasks

### Task 1: Robust tuning

**Tests:** `T-TUNE-1..3`. **Creates/Modifies:** `tuning.py`, `compete.py`. **Interfaces:** `sweep(contender, workload, models, rounds=TUNE_ROUNDS) -> dict`, `score(per_round: list[dict[int, float]]) -> float`, `spread(values) -> float`.

- [ ] Add the three tests; run, expect FAIL.
- [ ] Implement interleaved rounds, median, concurrency sum, spread abort; run, expect PASS.
- [ ] Commit: `Tune every contender by median of interleaved rounds over both concurrencies (ticket 0067)`.

**Acceptance:** H1, F1, F2, F4, F5.

### Task 2: Frozen ResNet asset lever

**Tests:** `T-LEVER-1`, `T-LEVER-2`. **Creates/Modifies:** shared export, `compete.py`. **Interfaces:** `export_resnet18(directory, frozen: bool) -> Path`.

- [ ] Add tests; run, expect FAIL.
- [ ] Implement the frozen export and the parity plus speedup decision; run, expect PASS.
- [ ] Commit: `Add an optional frozen ResNet-18 asset decided by parity and measured speedup (ticket 0067)`.

**Acceptance:** H3, H4, F3.

### Task 2b: Lower-level levers (conditional on campaign 3)

Owner direction 2026-12-04: "if the engine cant beat the other competitor i think lower level optimization will be needed". Runs only if campaign 3 leaves a ResNet-18 cell not won. **Tests:** `T-LEVER-3` (channels_last asset keeps outputs within `T_PARITY`), `T-LEVER-4` (shim output equals the unfrozen module, and the shim crate is the only place `unsafe` appears). **Creates/Modifies:** shared export (`channels_last` option), then only if needed a separate `torviello-libtorch-shim` crate inside `torviello-engine/` with an owner-recorded `unsafe` exception, never in the main crate (`unsafe_code = "forbid"` stays).

- [ ] Add the tests; run, expect FAIL.
- [ ] Order: channels_last asset first, then the native freeze shim; measure each on a quiet host and keep a lever only at `T_LEVER` or better with parity intact.
- [ ] Commit: `Add channels_last ResNet-18 asset behind a parity-gated flag (ticket 0067)`.

**Acceptance:** H6, F3.

### Task 3: Spec and docs

- [ ] Amend AC-BENCH-02 and AC-BENCH-09 (tuning method), `BENCHMARKS.md`, benchmark README; run the enforcer tests for the spec files.
- [ ] Commit: `Specify median-of-rounds tuning and the lever decision rule (ticket 0067)`.

**Acceptance:** NFR-1.

### Task 4: Campaign 3 and publication

- [ ] On a quiet host run `tune`, `campaign`, `runtimes`, `soak`, `faults`, `report` into `2026-12-05-competitive-cpu`; record run ids and verdicts in the ticket; sync the landing page.
- [ ] Commit: `Publish competitive benchmark campaign 3 (ticket 0067)`.

**Acceptance:** H2, H5.

## Part 2: test specification

### `tests/test_tuning.py`

- `test_t_tune_1_score_sums_every_campaign_concurrency`: `score([{1: 60, 2: 70}, {1: 62, 2: 72}, {1: 61, 2: 71}])` equals the median per concurrency summed (132.0 for these inputs).
- `test_t_tune_2_median_ignores_one_outlier_round`: rounds `[100, 100, 20]` score 100.
- `test_t_tune_3_spread_above_threshold_aborts`: `sweep` over a real contender whose rounds differ by more than `T_SPREAD` raises and writes no `tuned.json` (uses a real server and a real load, no fake).

### `contenders/_shared/tests/test_export.py`

- `test_t_lever_1_frozen_asset_matches_golden_output`: frozen ResNet output within `T_PARITY` of the unfrozen asset on the corpus.
- `test_t_lever_2_every_contender_may_load_the_same_asset`: the asset path is the shared one, not an engine-only path.

### `contenders/_shared/tests/test_campaign.py`

- `test_t_lever_3_channels_last_asset_matches_golden_output`: channels_last ResNet output within `T_PARITY` of the unfrozen asset.
- `test_t_lever_4_unsafe_only_in_the_shim_crate`: the main crate still forbids `unsafe_code`; any `unsafe` lives in the shim crate.
- `test_t_gate_1_thresholds_unchanged`: `RULE.margin == 1.05`, `RULE.alpha == 0.05`.
