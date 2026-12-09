# Engine Performance Optimization Implementation Plan

Part 1 is the plan; Part 2 (test specification) is at the end. This plan expands Task 10 of [the competitive benchmark plan](2026-12-03-competitive-cpu-benchmark.md) and runs only after its campaign 1 has named the fastest rival per cell.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `executing-plans`). Steps use `- [ ]` checkboxes.

**Status:** 📋 PLANNED (ticket 0065, depends on 0063). Nothing here has been run. Every target below is a target, not a result.

**Goal:** Make the Torviello engine beat the fastest rival on every required benchmark cell, with outputs unchanged, or prove which cells it cannot win and why.

**Architecture:** A measure, profile, change, re-measure loop. Campaign 1 gives the gap per cell. A profile of the engine on each losing cell attributes the time to one stage (HTTP and parse, decode, forward pass, post-process, serialize, queueing). The cheapest lever that attacks the largest stage is applied test-first behind a flag, and only the affected cells are re-measured with the same protocol. Every lever keeps the allocation, reactor, copy and differential proofs of ticket 0060 green.

**Tech Stack** (from `Cargo.lock` and the parent plan, re-verified at Task 0 with context7): tokio 1.54.1, axum 0.8.9, tch 0.27.0 on libtorch 2.15.0, image 0.25.10; candidate additions checked at Task 0: the `ort` crate (ONNX Runtime bindings), `mimalloc`. Profiling build: `cargo build --profile profiling` (LTO, one codegen unit, `panic = "unwind"`, debug info).

**Spec:** AC-ENG-28, ENG-022, PERF-02 (engine); AC-BENCH-06, AC-BENCH-08, AC-BENCH-09 (bench). New acceptance rows land in Task 1.

## What the operator does

1. Reads `<report>/summary.md` of campaign 1 and the profile notes the loop writes after each round (5 minutes per round).
2. Approves, per round, the lever the plan proposes next when it adds a dependency or a new backend format (the only owner decisions; everything else runs unattended).
3. Reads the final report. Nothing is merged or pushed without a go-ahead.

## Logging and debugging

Production logs at info only; dev and staging at debug with literal step names. Redaction: never log request bodies, image bytes or raw errors. New events (each with a test):

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `backend_selected` | info | runtime loader | model_id, backend (`torchscript` or `onnx`), reason | once per model load |
| `batch_formed` | debug | batcher (lane B only) | size, wait_us | per batch; sampled 1 in 100 |
| `exec_options` | info | startup | intra_threads, inter_threads, inference_mode, warmup_runs | once |
| `warmup_done` | info | runtime loader | model_id, runs, millis | once per model load |

A lever flag that is off MUST leave the log schema unchanged. Alert rule: any parity-gate rejection in the benchmark exits non-zero and names the lever.

## Scope

In scope: the engine's CPU serving path on W1..W6 of the parent plan, in lane A (single request, no batching anywhere, the headline lane). Lane B (batching enabled for every contender that supports it) is a separate, reported lane and a stretch goal. Out of scope: GPU and Metal, quantization or lower precision (they change outputs and AC-BENCH-06 rejects them in a speed claim), changing any threshold or the beat rule, and the allocator decision of ticket 0061 (which still needs the runner; the allocator here is a local, labelled experiment only).

## Stack and versions

| Component | Version | Source | Used for |
|---|---|---|---|
| tokio | 1.54.1 | `Cargo.lock` 2026-11-24 | async runtime |
| axum | 0.8.9 | `Cargo.lock` | HTTP server |
| tch | 0.27.0 | `Cargo.lock` | libtorch bindings |
| libtorch | 2.15.0 | `LIBTORCH=~/.cache/torviello/libtorch/torch` | TorchScript execution |
| image | 0.25.10 | `Cargo.lock` | PNG decode |
| `ort` crate | resolved and frozen in Task 0 | crates.io via context7 | optional ONNX Runtime backend (L2) |
| `mimalloc` crate | resolved and frozen in Task 0 | crates.io via context7 | optional allocator experiment (L5) |
| Benchmark harness and contender pins | see parent plan `versions.lock.json` | parent Task 0 | campaigns |

## Facts read from the code (2026-12-03)

- Forward passes call `tch::no_grad(|| module.forward_ts(..))` (`src/runtime/torchscript.rs:226`): no `inference_mode` guard and no load-time graph optimization or warm-up were found.
- `inference_intra_threads` is applied once at startup (`runtime/pool.rs:137`); permits default to the logical core count.
- The request path allocates 359 times for `GET /health/live` and 521 for an authenticated `GET /models` (ticket 0060 Task 7 baselines), so the per-request middleware cost is nonzero.
- The metrics, tracing and (with auth on) JWT work happen per request; the head-to-head runs with auth off.
- Open questions answered in Task 0: does tch 0.27 expose `optimize_for_inference` or an inference-mode guard; does axum 0.8's serve path set `TCP_NODELAY`; what share of a W2 request is forward versus everything else.

## Alternatives considered

| Option | Verdict |
|---|---|
| Quantize or use fp16 | Rejected: changes outputs; a speedup that fails the quality check is not publishable |
| Rewrite the HTTP stack | Rejected: no evidence it is the bottleneck; the profile decides |
| Only tune the existing config | Kept as lever L4, free and first |
| Add an ONNX Runtime backend | Kept as L2, gated by the profile and an owner decision, because the strongest rival on compute-bound W2 is likely ORT |
| Micro-batching | Lane B only; it adds latency at low load and rivals batch too |

## Levers (ordered by expected payoff per risk; each has a flag and a parity test)

| Id | Lever | Attacks | Flag | Notes |
|---|---|---|---|---|
| L4 | Right-size permits x intra threads per workload | queueing, oversubscription | config only | decided by the tuning sweep of the parent plan, not by guess |
| L1 | libtorch execution options: inference-mode guard, load-time `optimize_for_inference` and freeze if tch exposes them, warm-up forwards at load, inter-op threads | forward pass | `exec_options` in config | outputs must stay within `T_PARITY`; W1 to W6 differential tests decide |
| L3 | Per-request path: `TCP_NODELAY`, fewer allocations in middleware and response building, preallocated JSON buffer, no per-request string formatting | HTTP and serialize | none (pure refactor, characterization tests) | keeps the 0060 allocation budgets, may tighten them |
| L2 | ONNX Runtime backend behind the existing `Runtime` port (`ort` crate, new `onnx` model format) | forward pass on compute-bound models | `backend = "onnx"` per model | needs `.onnx` assets with digests, contract and registry additions, an owner decision on the dependency |
| L5 | `mimalloc` global allocator | allocation-heavy paths | cargo feature | local experiment, never claimed as runner evidence; 0061 untouched |
| L6 | Opt-in micro-batching across concurrent requests | throughput at c = 8 and 32 | `inference_batching` | lane B only |

## Risks (each pinned by a test)

| Risk | Pinned by |
|---|---|
| A lever changes outputs | differential tests against the 0060 reference code and the benchmark parity gate (T-OPT-PAR-*) |
| A win in one cell costs another | regression guard `T_REGRESS`: no other cell may lose more than 3% of its campaign-1 median (T-OPT-REG-1) |
| Optimizing a stage the profile does not show | each round must cite a profile line before the change (review gate; T-OPT-PROF-1 checks the profile note exists) |
| A flag left on changes defaults | flags default off; a test starts the engine with defaults and compares to the 0060 baselines (T-OPT-DEF-1) |
| Gains are noise | rounds are re-measured with 3 interleaved runs and judged by the parent plan's beat rule |
| New dependency widens the artifact | binary size and idle RSS are recorded per lever (FR9) and reported |

## Requirements

- **FR-H1** Each round MUST start from a profile of the engine on the weakest cell and record the top cost with file and line.
- **FR-H2** Each lever MUST ship behind a flag that defaults off, with a characterization test written first.
- **FR-H3** Outputs MUST stay within the parent plan's `T_PARITY` on the full corpus for every route; bit-identical where the 0060 differential tests apply.
- **FR-H4** The ticket 0060 proofs (reactor poll, allocation budgets, copy budget, bounded pool) MUST stay green.
- **FR-H5** After a round, the affected cells MUST be re-measured with at least 3 interleaved runs under the same protocol, host gate and tuned configs.
- **FR-H6** The loop MUST stop when every required cell satisfies the parent beat rule, or after 4 rounds, or when two consecutive rounds improve the weakest cell by less than 2%.
- **NFR-H1** The engine crate keeps `unsafe_code = forbid`.

## Acceptance: hypotheses and proofs

Local ids H1..H7 belong to this plan; the parent plan's hypotheses are cited as P-H1..P-H8.

| Id | Hypothesis | Experiment | Deciding observable | Falsified when |
|---|---|---|---|---|
| H1 | The profile attributes at least 60% of the loss on each losing cell to one stage | profile the profiling build on the weakest cell | stage share in the profile note | no stage reaches 60%; then the next lever is chosen by the top two stages together |
| H2 | L1 closes part of the compute-bound gap without changing outputs | re-run W2 c = 8 and c = 32, parity gate | rps ratio vs rival and parity verdict | W2 ratio unchanged within the run spread, or parity rejects |
| H3 | L3 raises overhead-dominated cells (W1, W3) | re-run W1, W3 | rps ratio, allocations per request | ratio unchanged within spread |
| H4 | L2 (ORT) makes the engine competitive on W2, W4 | re-run W2, W4 with the ORT backend | rps ratio, parity verdict | still behind the fastest rival after tuning |
| H5 | After the loop every required cell satisfies the parent beat rule | final 5-run campaign | `verdict.beat` per cell | any cell without a beat is reported as not won, with its final profile |
| H6 | No other cell regressed | compare against campaign-1 medians | per-cell ratio to campaign 1 >= 1 - `T_REGRESS` | any cell below |
| H7 | Default behaviour is unchanged | start with defaults, run 0060 gates | all green, baselines equal | any 0060 proof fails |

**Thresholds** (frozen now): `T_REGRESS` = 3%; stop rule 4 rounds or two consecutive gains under 2%; everything else is inherited from the parent plan (`T_PARITY`, `T_MARGIN` = 1.05, `T_P` = 0.05, `N_RUNS` = 5).

**Fault-injection matrix** (edit exactly one input, expect a named phase, status, exit code):

| Id | Edit | Expected | Exit |
|---|---|---|---|
| OF1 | enable a lever and perturb its output by 1e-3 | parity gate rejects, lever named | 3 |
| OF2 | enable a lever that slows another cell by 10% | regression guard fails, cell named | 10 |
| OF3 | start with every flag at default | 0060 baselines equal | 0 |
| OF4 | remove the profile note for a round | round refuses to start | 11 |
| OF5 | enable the ORT backend with a wrong `.onnx` digest | load fails with the digest error, engine does not serve | 6 |

Principle: do not trust the instrument. Proofs share no code with the thing under test: expected outputs come from an independent `torch.jit` run.

## Execution contract: one shot, nothing left open

**Preflight gate** (print and stop if missing): campaign 1 results exist and name the fastest rival per cell; the host is quiet (parent host gate); the owner has approved a new dependency for any round that needs one (`ort`, `mimalloc`) and the new `onnx` model format (contract and registry change); a clean tree to branch from.

**Rules.** No stub, TODO, skip or deferred spike. A lever that cannot beat the noise is reverted in the same round and recorded with its measurements (a recorded negative result is an outcome). Thresholds are not edited. Done means proven: every hypothesis holds or is reported falsified on evidence, lint, typecheck and tests green. If a round fails partway, stop at the failing task, leave the tree clean, report the failing proof with its log. Out of scope for the run: merge, push, runner runs.

## Global constraints

No weakening of tests, thresholds or specs (GOV-06..10). No mocks. Rust builds `-j 2`, `nice -n 10`, one Cargo command at a time; macOS needs `nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib ...`. Benchmarks need the quiet host; do not run builds during a measurement.

## Review focus

1. Does each round cite a profile line before the change? 2. Is every lever behind a default-off flag with a parity test? 3. Could a win be an artifact of a different configuration for the engine than for the rivals? (Both go through the same tuning sweep.) 4. Did any other cell lose?

## Decisions (all settled)

- The headline lane is single-request, no batching anywhere; micro-batching is lane B and reported separately.
- Precision and quantization are off the table.
- The allocator experiment is local and never closes ticket 0061.
- Up to 4 rounds, with the stop rule above (owner: "I want this to win"; a win is only ever claimed through the parent beat rule).

## File structure (mirrored tests)

| Source | Test |
|---|---|
| `src/runtime/exec_options.rs` | `tests/unit/exec_options.rs` |
| `src/runtime/warmup.rs` | `tests/unit/warmup.rs` |
| `src/api/response.rs` (preallocated JSON writer) | `tests/unit/response_path.rs` |
| `src/runtime/onnx.rs` (feature `onnx`) | `tests/integration/test_onnx_backend.rs` |
| `src/batch.rs` (feature `batching`, lane B) | `tests/integration/test_batching.rs` |
| `torviello-bench/.../profile_notes.py` | `benchmarks/tests/test_profile_notes.py` |

## Tasks

### Task 0: Facts (spike; written answers Q1..Q4)

**Interfaces:** none. **Acceptance:** Q1 does tch 0.27 expose an inference-mode guard and `optimize_for_inference`? Q2 does axum 0.8 serve set `TCP_NODELAY` and how to set it? Q3 what does `ort` need (library discovery, size, license, macOS arm64)? Q4 the profile of campaign 1's weakest W1 and W2 cells, as stage shares. Answers are written into the ticket log with commands and versions (context7 for the library facts).

### Task 1: Spec rows and the profile gate

**Tests:** `T-OPT-PROF-1` a round refuses to start without a profile note (OF4). **Creates:** `profile_notes.py`; acceptance rows `AC-ENG-NN` for FR-H1..H6 in `specifications/`. Commit: `Specify the optimization loop and its profile gate (ticket 0065)`. **Acceptance:** H1, OF4.

### Task 2: L4 and L1 (config and libtorch options)

**Tests:** `T-OPT-PAR-1` differential tests of every route with `exec_options` on versus the 0060 reference; `T-OPT-DEF-1` defaults equal 0060 baselines (OF3). **Creates:** `exec_options.rs`, `warmup.rs`. **Interfaces:** `ExecOptions { inference_mode: bool, optimize: bool, warmup_runs: u32, inter_threads: u32 }`, `apply(&ExecOptions, &mut CModule)`.

- [ ] Tests, run, expect FAIL; implement; PASS. Mutation check (commit first, copy to scratchpad, mutate, restore from the copy): apply the option but skip warm-up, expect `T-OPT-WARM-1` to FAIL.
- [ ] Re-measure W1..W6 c = 8 and 32, 3 interleaved runs; record H2. Commit: `Add libtorch execution options behind a default-off flag (ticket 0065)`.

**Acceptance:** H2, H6, H7, OF1.

### Task 3: L3 (the per-request path)

**Tests:** characterization of current responses first (`T-OPT-RESP-0`), then `T-OPT-RESP-1` allocations per request below the 0060 budgets and identical bytes. **Creates:** `response.rs`; `TCP_NODELAY` per Q2. Commit: `Trim the per-request path and set TCP_NODELAY (ticket 0065)`. Re-measure W1, W3. **Acceptance:** H3, H6, H7.

### Task 4: L2 (ONNX Runtime backend) — only if Task 0 and the round-1 profile show a forward-bound loss on W2 or W4

**Tests:** `T-OPT-ONNX-1` outputs within `T_PARITY` of the TorchScript backend on the corpus; `T-OPT-ONNX-2` wrong digest refused (OF5); `T-OPT-ONNX-3` backend selection logged. **Creates:** `onnx.rs`, registry `format = "onnx"`, contract schema additions generated with `contracts.py generate`, ONNX assets with digests from the parent plan's exports. Needs the owner's approval for the dependency (Preflight). Commit: `Add an ONNX Runtime backend behind the Runtime port (ticket 0065)`. **Acceptance:** H4, OF5.

### Task 5: L5 (allocator experiment, local)

**Tests:** `T-OPT-ALLOC-1` the 0060 allocation budgets still hold with the feature on (the counter is the test crates' own). Commit: `Add an optional mimalloc feature (ticket 0065)`. Re-measure W1, W3, W4. Report as a local experiment; ticket 0061 stays blocked. **Acceptance:** H6.

### Task 6: Rounds and the final campaign

- [ ] After each task, the loop of the parent plan's Task 8 judges the affected cells; apply the stop rule of FR-H6.
- [ ] Run the final 5-run campaign with the best flag set; produce the verdict per cell. Hand `results.json` to the landing page sync.
- [ ] Gates: fmt, clippy `-D warnings` all features, workspace tests default and all features, contract check, status_tester, bench pytest, enforcer and docs pytest. Log evidence in 0065 and close with `--evidence`. **Acceptance:** H5, H6, H7.

### Task 7 (stretch, lane B): L6 micro-batching

Only after lane A is final. **Tests:** `T-OPT-BATCH-1` batched outputs within `T_PARITY` of single requests; `T-OPT-BATCH-2` a lone request waits at most `T_BATCH_WAIT` (frozen from the first run); `T-OPT-BATCH-3` p99 at concurrency 1 is not worse than lane A. The tuning sweep of every rival also enables its own batching in lane B. Reported separately. Commit: `Add opt-in micro-batching (ticket 0065)`.

## TDD plan

Characterization tests first for every refactor (L3), red, green, refactor; mutation checks with scratchpad copies; the differential corpus is the net; the test inventory uses the T-OPT-* ids above.

## Rollout and rollback

Every lever is a flag defaulting to off, so defaults are unchanged (H7). Observable rollback triggers: a parity-gate rejection, a 0060 proof failing, or `T_REGRESS` breached; any of them reverts that lever's commit. The `onnx` format and its contract additions are hand-offs to the owner for approval before Task 4 and are named in the Preflight.

## Part 2: test specification

**`tests/unit/exec_options.rs`**: T-OPT-PAR-1 (every route, flag on vs reference, within `T_PARITY`), T-OPT-WARM-1 (first request after load is not slower than the tenth by more than the run spread), events `exec_options`, `warmup_done`.
**`tests/unit/response_path.rs`**: T-OPT-RESP-0 characterization of response bytes; T-OPT-RESP-1 allocation count and byte equality.
**`tests/integration/test_onnx_backend.rs`**: T-OPT-ONNX-1..3 against a real `.onnx` and a real engine process.
**`tests/integration/test_batching.rs`**: T-OPT-BATCH-1..3 (lane B).
**`benchmarks/tests/test_profile_notes.py`**: T-OPT-PROF-1 (OF4); T-OPT-REG-1 compares two `results.json` and fails on a cell below `1 - T_REGRESS` (OF2).
