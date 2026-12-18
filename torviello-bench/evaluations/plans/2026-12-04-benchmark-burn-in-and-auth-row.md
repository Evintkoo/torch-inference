# Benchmark Burn-in and Auth Row Implementation Plan

This document is the plan (Part 1) and the test specification (Part 2) for ticket 0066.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use checkbox (`- [ ]`) syntax.

**Status:** 🚧 WIP (ticket 0066). Review done: an independent reviewer recomputed the verdict and confirmed the root cause (see "Evidence"). Tasks 1 to 3 are the code; Task 4 is the re-run.

**Goal:** Remove a measured first-run artifact from the competitive benchmark with a discarded burn-in run, and make the `engine-auth` row measure with a real token, without changing any threshold or rule.

**Architecture:** (1) The campaign runs `burn_in + runs` interleaved rounds. The first `burn_in` round (default 1) runs every contender exactly like a measured round, is stored in `state.burn_in` for the record, and never reaches a verdict. (2) `Handle` carries request headers; the engine adapter sets `Authorization` for the auth row; `client.post`, the parity gate and the load generator send them. (3) The whole campaign is re-run into a new report; campaign 1 stays published as a record.

**Tech Stack** (verified 2026-12-04): Python 3.12, uv, pytest, oha 1.17.0, Rust release binary of `torviello-engine` (unchanged).

**Spec:** AC-BENCH-09 (beat rule, amended with the burn-in clause), AC-BENCH-08 (quiet host, record), AC-BENCH-02 (same harness for every contender), RP-016; feature `competitive-performance-and-footprint.feature`.

## Evidence (why this plan exists)

Campaign 1 (`evaluations/reports/2026-12-03-competitive-cpu/`) judged 11 of 12 cells a beat. The twelfth, ResNet-18 at 2 clients, had ratio 1.11 but p = 0.0754.

| Observation | Number |
|---|---|
| Engine run values, rps | 57.3, 80.3, 80.1, 80.1, 80.3 |
| Fastest rival (fastapi-torch) run values | 72.1, 72.2, 71.8, 72.3, 72.4 |
| p with all 5 runs / with runs 2 to 5 | 0.0754 / 0.0143 |
| Cells whose run 1 is more than 7% below the median of runs 2 to 5 | 27 of 72 (none above) |
| Leave-one-out dips below 0.9 by run index (1..5) | 24, 0, 0, 0, 1 |
| Engine run 1 p99 | 79.9 ms against 26.4 ms later; 0 errors |
| Host record for run 1 | load 2.27, CPU busy 12.6%, similar to later runs |

Reviewer verdicts: claim A (the cell fails only because of run 1) CONFIRMED; claim B (run 1 is depressed across contenders, not an engine property) CONFIRMED for the artifact, UNCERTAIN on the mechanism: "first run" cannot be told apart from "time since the campaign started". The fix therefore discards a whole first round and does not claim to know which of the two it is. Also: the raw PyTorch floor (not a rival) is about 4% faster than the engine at this cell; the report keeps saying so.

Second finding: the `engine-auth` row failed 100% of requests in all four workloads. `measure_cell` builds its load spec without headers, `client.post` takes none, and the parity gate sends none, although the adapter builds a valid token for model loading.

## What the operator does

1. Put the Mac on a quiet host (AC or battery override), run `just bench-compete`. Expect about 15 minutes of measuring plus about 3 minutes of burn-in, then the 1 minute soak. Time target: 25 minutes end to end.
2. Read `results.json` and the report page. Nothing else to run.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `burn_in_round_done` | info | `campaign.run_campaign` | run index, contenders, workloads | once per burn-in round |
| `burn_in_recorded` | info | `campaign.run_group` | cell key, rps, p99 | once per cell of a burn-in round |
| `auth_header_sent` | debug | `client.post` | header names only, never values | per parity request |

Production runs print one line per finished step at info. Failures name contender, workload, concurrency and the error text of the harness (never the token). Redaction: the `Authorization` value and the benchmark secret never appear in logs, state or reports. Alert rule: a burn-in cell that is more than 10 times slower than the median of its measured runs is printed as a warning line. Runbook: if `engine-auth` shows 401 in parity, check that `Handle.headers` is set by the adapter. A test per event is listed in Part 2. Log size: one line per cell, under 100 KB per campaign.

## Scope

In scope: `campaign.py`, `measure.py`, `client.py`, `contenders/base.py`, `contenders/engine.py`, `compete.py`, `report.py` (limit text), tests, spec files, docs, the re-run. Out of scope: any engine code, any threshold, the rival configurations, the container lane (ticket 0063, Task 3 to 5 of the open-items plan).

## Stack and versions

| Item | Version | Source |
|---|---|---|
| Python | 3.12 | `uv run python -V` |
| oha | 1.17.0 | host manifest |
| Beat rule | margin 1.05, alpha 0.05, p99 no worse, 5 runs | `campaign.RULE`, unchanged |

**Gaps this plan closes:** G1 first-run artifact decides a verdict. G2 `engine-auth` row cannot be measured. G3 the harness records host state once per run only, so the cause of a dip cannot be told apart afterwards (host state is now also recorded for the burn-in round, run by run).

## Alternatives considered

| Alternative | Why not |
|---|---|
| Drop run 1 from the existing data and re-judge | Choosing the sample after seeing the verdict. Rejected. |
| Raise runs from 5 to 7 | Does not remove the artifact; one low run still moves p, and it costs more time. |
| Longer warm-up per cell (2 s to 10 s) | Each cell starts a fresh process; the dip is not cell warm-up (run 2 is fine with the same warm-up). Costs 6x more time. |
| Median-only decision | Weakens the rule. Rejected by AC-BENCH-09. |
| Burn-in round, discarded, uniform for every contender (chosen) | Same treatment for all, thresholds untouched, cost of one round. |

## Risks

| Risk | Pinned by |
|---|---|
| A burn-in round leaks into a verdict | T-BI-1 |
| Burn-in applies to some contenders only | T-BI-2 |
| Old state files without the new fields break loading | T-BI-3 |
| `engine-auth` still sends no token | T-AUTH-1 |
| The token appears in a log or in state.json | T-AUTH-2 |
| The artifact is not run 1 only and a second round is also dirty | H4 (re-run check) |

## Requirements

- FR1 The campaign MUST run `burn_in` rounds, default 1, before the measured rounds, with the same order logic, tuning and contenders.
- FR2 Burn-in rows MUST NOT be used in any verdict, summary or ratio.
- FR3 Burn-in rows MUST be stored in `state.json` and be reported in the protocol text.
- FR4 The beat rule, margin, alpha, p99 rule and the number of measured runs MUST NOT change.
- FR5 The engine-auth row MUST send a valid `Authorization` header in the parity gate and in the load.
- FR6 The token MUST NOT be written to state, results or logs.
- NFR1 Campaign duration MUST stay under 30 minutes of measuring time.

## Acceptance: hypotheses and proofs

| ID | Hypothesis | Experiment | Falsified when |
|---|---|---|---|
| H1 | Burn-in rows never reach a verdict | unit test with a slow burn-in row | any verdict value changes with the burn-in row |
| H2 | Burn-in applies to every contender | unit test over all contenders | a contender has no burn-in row |
| H3 | engine-auth completes parity and every workload | real engine process, 4 workloads | any request fails or parity rejects |
| H4 | After the burn-in the first measured round is not depressed | re-run; compute run1/median(runs 2..5) over measured rounds | more than 10% of cells dip by more than 7% in the first measured round |
| H5 | The verdict rule is unchanged | `tests/test_stats.py` and `test_campaign.py` existing tests green, no edit to `RULE` | any change in `RULE` or `stats.py` |

**Thresholds (frozen now):** `T_MARGIN` = 1.05, `T_P` = 0.05, `N_RUNS` = 5, `BURN_IN` = 1, `T_DIP` = 0.93, `T_DIP_SHARE` = 10%.

**Fault-injection matrix** (edit exactly one input, expect a named outcome):

| ID | Edit | Expected |
|---|---|---|
| F1 | Set `burn_in = 0` | the protocol line says 0 burn-in rounds and the H4 check is skipped with a warning; verdicts equal campaign 1 |
| F2 | Make one burn-in row 10x slower | no change in any verdict |
| F3 | Send no `Authorization` header to engine-auth | parity reject with status 401, named in the report |
| F4 | Send a token signed with the wrong secret | parity reject with status 401 |
| F5 | Remove the burn-in rows from state.json and reload | loads, protocol line says 0 recorded |

**Acceptance (Given/When/Then)**

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| a campaign with burn_in 1 and 5 runs | verdicts are built | burn-in rows are absent from every input | FR2 | T-BI-1 |
| 7 contenders | the burn-in round runs | every contender has a burn-in row | FR1 | T-BI-2 |
| an old state file | it is loaded | it loads with an empty burn-in | NFR | T-BI-3 |
| engine-auth | parity and load run | status 200 and zero errors | FR5 | T-AUTH-1 |
| a campaign | state and logs are written | no token text is present | FR6 | T-AUTH-2 |

## Execution contract: one shot, nothing left open

**Preflight gate:** release engine binary present (`target/release/torviello-engine`, rebuilt 2026-12-04), libtorch at `~/.cache/torviello/libtorch/torch`, `oha` on PATH, host load under 5 (battery override allowed by the owner, 2026-12-03). If missing, print the list and stop.

- No stub, TODO, skip, xfail or placeholder. Thresholds are the ones frozen above and are never edited afterwards.
- By-design limit: the mechanism of the first-run artifact stays UNCERTAIN (first round or time since start); the plan removes the effect and says so. Ticket 0066 records it.
- Done means proven: H1 to H5 hold on evidence (run ids in the ticket log), ruff, tests and the enforcer green.
- If it fails partway: stop at the failing task, leave the tree clean, report the failing proof with its log.
- Out of scope for the run: commit and push (need the owner's go-ahead), the container lane.

## Global Constraints

Bound CPU (nice, one heavy job at a time); never touch `RULE`, `stats.py` thresholds or rival configs; no attribution lines in commits; commit only with the owner's go-ahead.

## Review Focus

(1) Burn-in rows cannot influence any verdict. (2) The token never leaves memory. (3) The re-run uses the same tuned file rules (frozen once, from the first real run, not retuned).

## Decisions (all settled)

Burn-in is 1 round; default `Protocol.burn_in = 1`. The new run is a new report `2026-12-04-competitive-cpu`; campaign 1 stays as a record. The tuned configurations are re-frozen by the new run's own tuning step (same grid, same rule).

## File Structure

| Source | Test |
|---|---|
| `benchlib/campaign.py` | `tests/` or `contenders/_shared/tests/test_campaign.py` |
| `benchlib/measure.py`, `benchlib/client.py` | `contenders/_shared/tests/test_contenders.py` |
| `benchlib/contenders/base.py`, `engine.py` | `contenders/_shared/tests/test_contenders.py` |
| `benchlib/report.py` | `tests/test_report.py` |

## Tasks

### Task 1: Burn-in round in the campaign

**Tests:** T-BI-1, T-BI-2, T-BI-3 in `contenders/_shared/tests/test_campaign.py`.
**Modifies:** `benchlib/campaign.py` (`Protocol.burn_in`, `State.burn_in`, `State.burn_in_hosts`, `run_group` records into `burn_in` for a burn-in round, `run_campaign` loops `burn_in + runs`), `benchlib/compete.py` (protocol text).
**Interfaces:** `Protocol(runs=5, warmup_s=2, measure_s=10, concurrencies=(1, 2), burn_in=1)`; `run_group(..., run, record: bool)`.

- [ ] Add the tests; run; expect FAIL.
- [ ] Implement; run; expect PASS.
- [ ] Commit: `Discard a burn-in round before the measured runs in the competitive campaign (ticket 0066)`

**Acceptance:** H1, H2, H5, F1, F2, F5.

### Task 2: Token on the handle

**Tests:** T-AUTH-1, T-AUTH-2 in `contenders/_shared/tests/test_contenders.py` (real engine process with JWT on).
**Modifies:** `benchlib/contenders/base.py` (`Handle.headers`), `benchlib/contenders/engine.py` (set header), `benchlib/client.py` (headers argument), `benchlib/measure.py` (parity gate and load spec pass headers).
**Interfaces:** `client.post(port, route, body, content_type, headers=None)`; `LoadSpec.headers` already exists.

- [ ] Add the tests; run; expect FAIL.
- [ ] Implement; run; expect PASS.
- [ ] Commit: `Send the login token from the parity gate and the load generator on the engine-auth row (ticket 0066)`

**Acceptance:** H3, F3, F4.

### Task 3: Spec, docs and report text

**Modifies:** `specifications/checks/AC-BENCH-09.md`, `features/competitive-performance-and-footprint.feature`, `acceptance-criteria.md` (row text), `torviello-docs/docs/BENCHMARKS.md`, `benchlib/report.py` (limit about burn-in and the raw-torch floor), `tests/test_report.py`.

- [ ] Update; run the docs and spec tests; expect PASS.
- [ ] Commit: `Specify the burn-in round and report it with the competitive results (ticket 0066)`

**Acceptance:** FR3, FR4.

### Task 4: Full re-run and publication

**Creates:** `evaluations/reports/2026-12-04-competitive-cpu/`.

- [ ] Preflight, then `just bench-compete` with report name `2026-12-04-competitive-cpu`.
- [ ] Compute H4 from `state.json`; read verdicts; sync the landing page; run the landing gates.
- [ ] Record run ids and the verdict table in the ticket log.
- [ ] Commit: `Publish the second competitive CPU campaign with a burn-in round (ticket 0066)`

**Acceptance:** H4, B5.

## Part 2: test specification

**`test_campaign.py`**
- `test_burn_in_rows_never_reach_a_verdict` (T-BI-1): build a `State` whose burn-in cell for the engine has rps 1.0 and whose measured rows have 80; assert `verdicts()` ratio uses 80.
- `test_every_contender_has_a_burn_in_row` (T-BI-2): run a one-workload campaign with real fake-free contenders (the shared echo server contender used by the existing tests) and assert each id appears in `state.burn_in`.
- `test_old_state_without_burn_in_loads` (T-BI-3): write a JSON file without the new keys; `State.load` returns empty `burn_in` and `burn_in_hosts`.

**`test_contenders.py`**
- `test_engine_auth_row_passes_parity_and_load` (T-AUTH-1): start the engine with `auth=True`, run `parity_gate` and `measure_cell` for the infer-affine workload for 1 s; assert verdict pass and zero errors.
- `test_token_is_not_in_state_or_logs` (T-AUTH-2): run a short group, dump state to JSON and read the engine log; assert the token string is in neither.
- `test_wrong_secret_is_rejected_with_401` (F4): same with a token signed by another secret; parity rejects with status 401.

**`test_report.py`**
- `test_limits_mention_the_burn_in_round`: the limits list contains the burn-in sentence when `state.burn_in` is non-empty.
