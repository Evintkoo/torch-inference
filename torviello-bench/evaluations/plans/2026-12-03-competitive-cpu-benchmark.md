# Competitive CPU Benchmark Implementation Plan

Part 1 is the plan and the spec deltas; Part 2 (test specification) is at the end.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use `- [ ]` checkboxes.

**Status:** 📋 PLANNED (tickets 0063, follow-up 0064). Nothing in this plan has been run; no number below is a result.

**Goal:** Measure the Torviello engine against the fastest rival serving stack on the same host, workload, model and thread budget, then make the engine beat that rival, or report exactly why it does not.

**Architecture:** One versioned harness (`torviello-bench/benchmarks/benchlib`, Python) drives every contender through a compiled load generator, interleaved over repeated runs, behind a host-quiet gate and an output-parity gate. A tuning sweep gives every rival its best configuration under an equal compute budget before the campaign, so "fastest rival" is not a straw man. The engine is optimized only after the first campaign names the target, and only from a profile.

**Tech Stack** (checked 2026-12-03 with `uv pip install --dry-run`; every pin is re-verified and frozen in Task 0): torch 2.15.0, libtorch 2.15.0 and tch 0.27.0 (engine, from `Cargo.lock`), torchserve 0.12.0, litserve 0.2.19, bentoml 1.4.40; onnxruntime, fastapi and uvicorn resolve in Task 0 (the dry run did not resolve onnxruntime for the system Python 3.9.6, so the contender venvs use a uv-managed Python). Load generator: `oha` (to be installed, see Preflight); `wrk` and `hey` are already on the host and serve as the cross-check generators.

**Spec:** `torviello-bench/specifications/` (RP-016, RP-017; AC-BENCH-01..07), `torviello-enforcer/performance/` (PERF-02), engine ENG-022. Deltas this plan adds are in "Spec deltas" and land in Task 1.

## What the operator does

1. Runs the Preflight check (one command); it prints anything missing and stops. Time: 1 min.
2. Plugs the Mac into AC power, quits heavy apps, runs `just bench-compete tune` (about 40 min) and then `just bench-compete campaign` (about 3 h for 5 runs; the harness `caffeinate`s itself).
3. Reads `torviello-bench/evaluations/reports/<date>-competitive-cpu/summary.md`: the ranking, the named fastest rival, and the verdict on H5.
4. Decides whether the engine optimization rounds (Task 10) continue after round 1. Nothing is merged or pushed without a go-ahead.

## Logging and debugging

The harness is a CLI; it writes JSON Lines to `<report>/harness.log` and a human line to stderr. Production (a release gate run) logs `info` only and every failure is diagnosable from `info`; dev logs `debug` with literal step names (`spawn`, `ready_probe`, `warmup`, `measure`, `teardown`). Redaction: never log request bodies, image bytes, tokens or env values; a contender's stdout and stderr go to its own file in the report, never into `harness.log`. Log size cap 5 MiB (rotate to `.1`). No debug toggle ships in the release gate.

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `host_gate` | info | `hostgate` | load1, load5, thermal, power, verdict | once per run |
| `contender_start` | info | `contenders.*` | name, version, config_id, port, pid | once per cell |
| `contender_ready` | info | `contenders.*` | name, ready_ms | once per cell |
| `parity_result` | info | `parity` | name, workload, max_abs_diff, top1_agree, verdict | once per cell |
| `load_result` | info | `loadgen` | name, workload, concurrency, rps, p50, p95, p99, errors, gen_cpu_pct | once per cell |
| `saturation_flag` | warn | `loadgen` | name, gen_cpu_pct, reason | on trigger |
| `contender_failed` | error | `contenders.*` | name, phase, exit_code, stderr_path | on failure |
| `run_complete` | info | `campaign` | run_id, order, cells_ok, cells_failed | once per run |
| `verdict` | info | `stats` | rival, ratio, p_value, beat | once per campaign |

Alert rule: any `contender_failed`, `saturation_flag` or `parity_result` with verdict `reject` makes the campaign exit non-zero. Runbook: read `harness.log` for the failing event, then the contender's own log path in the event. Each event has a test (Part 2, T-LOG-1..9).

## Scope

In scope (first slice, ticket 0063): `POST /classify` on two models and `POST /infer` on one tensor model, CPU only, one host (Apple M4, this Mac), closed-loop at concurrency 1, 8 and 32 plus one open-loop fixed-rate latency run, and raw in-process runtimes without HTTP. Update 2026-12-03 (owner): ALL engine models are in scope, so `/detect`, `/stt` and `/tts` join the first slice (ticket 0064 is folded into 0063). Every Python rival runs one shared port of the engine's per-route pre/post-processing (`benchmarks/contenders/_shared/pipelines`), checked against the real engine's responses, so rivals differ only by serving stack and runtime. Out of scope, by design: GPU and Metal, cross-hardware claims, LLM token throughput (the engine has no generation path), Triton (see Q2 below), and the performance-cpu runner (owner decision 2026-12-03: this run is local-only). Standalone: the harness only reads the engine through its public HTTP contract and its release binary.

### Contenders (all CPU, same model files, same thread budget)

| Id | Stack | Why it is here |
|---|---|---|
| C0 | torviello-engine release (`--features torchscript`) | subject |
| C1 | FastAPI + uvicorn + `torch.jit.load` | the common hand-rolled baseline |
| C2 | TorchServe (JVM front end, Python worker) | the TorchScript-native incumbent |
| C3 | FastAPI + uvicorn + ONNX Runtime CPU | usually the fastest Python route on CPU |
| C4 | LitServe | claims a faster FastAPI |
| C5 | BentoML | popular batching server |
| R1 | libtorch forward, no HTTP (Rust, engine runtime) | isolates the model runtime |
| R2 | `torch.jit` forward, no HTTP | |
| R3 | ONNX Runtime forward, no HTTP | |

Excluded with reasons, recorded in the evidence (AC-BENCH-01): Triton Inference Server has no macOS build; under Docker it runs in a Linux VM, which is not the same execution environment, so it is listed as non-comparable and never ranked. Vendor numbers are cited only with a reconciliation run (feature scenario 5).

### Workloads and models

| Id | Route | Model | Input | Why |
|---|---|---|---|---|
| W1 | `/classify` | `engine-demo-torchscript` (180 B of weights) | 224x224 PNG | server overhead dominates; shows the HTTP, decode and queueing stack |
| W2 | `/classify` | ResNet-18, seeded random weights, TorchScript and ONNX exports | 224x224 PNG | compute dominates; shows the runtime and threading |
| W3 | `/infer` | `engine-demo-affine` | JSON tensor | tiny tensor path |
| W4 | `/detect` | `engine-demo-detector` | PNG | decode, forward, NMS postprocess |
| W5 | `/stt` | `engine-demo-stt` | 16 kHz WAV clip | audio decode, resample, forward |
| W6 | `/tts` | `engine-demo-tts` | short text | text to tokens, forward, PCM response |

The input is already at model size, so resize is the identity and every contender decodes the same PNG, scales by 1/255 and runs the same forward pass; this removes resize-filter differences from the comparison. Seeded random weights make the model reproducible without a download; parity is output equality across runtimes, not accuracy.

## Stack and versions

See Tech Stack. Task 0 writes `benchmarks/contenders/versions.lock.json` with exact versions, wheel hashes, the JVM version, the macOS build and the libtorch build; a missing field fails `T-PIN-1`.

## Gaps this plan closes

The existing harness (2026-10-22) measures only the engine, with a Python `http.client` thread pool as load generator, on a 180-byte model, with no rival and no claim. So it cannot say "fastest". The existing doc rule (BENCHMARKS.md, "Local results do not establish ... competitor claims") also forbids the comparison the owner now asks for; Task 1 amends it to allow a dated, qualified, same-host relative ranking and nothing wider.

## Alternatives considered

| Option | Rejected because |
|---|---|
| Compare only raw runtimes | ignores the HTTP layer, where most of the engine's work is; kept as R1..R3 for attribution |
| Compare only default configs of rivals | a straw man; "fastest rival" would mean "least tuned" |
| Python load generator (the old harness) | the generator saturates before a Rust server does; measured via H2 |
| Wait for the runner | the owner chose a local-only run now; the runner stays the route for 0061 |
| Optimize the engine first, then compare | optimizes blind; the first campaign names the target and the profile picks the lever |

## Risks (each pinned by a test)

| Risk | Pinned by |
|---|---|
| Noisy shared host moves a ranking | host gate refuses a loaded host (F3); interleaved order; spread retained; rank needs a significance test (T-STAT-*) |
| Load generator is the bottleneck | saturation check on generator CPU and a second generator cross-check (F2, T-LOAD-2) |
| A rival is under-tuned | tuning sweep with a frozen grid and a frozen config file (T-TUNE-1) |
| Speedup bought with wrong outputs | parity gate (F1, F5, T-PAR-*) |
| Unequal compute budget | thread and worker settings recorded and asserted equal in total (T-BUDGET-1) |
| A rival crashes and is silently dropped | failed cells fail the campaign (F6, T-RUN-3) |
| "Fastest" claimed beyond the envelope | claim lint over docs and the summary (F7, T-CLAIM-1) |
| Thermal throttling mid-run | thermal state recorded per run; a throttled run is discarded and repeated, and the discard is logged |

## Requirements

- **FR1** Every contender MUST serve the same pinned model files (digests recorded) and the same request contract.
- **FR2** Every contender MUST receive the same total compute budget `B` (default 4 cores: threads x workers), tuned by the same sweep grid.
- **FR3** Every cell MUST pass the parity gate before its timings count: top-1 agreement 100% on the 64-image corpus and max absolute probability difference at most `T_PARITY`.
- **FR4** The harness MUST measure closed-loop rps, p50, p95, p99 at concurrency 1, 8, 32, and open-loop p99 at 70% of the engine's concurrency-8 rps, using a generator whose own CPU stays under `T_GEN_BUSY`.
- **FR5** The harness MUST refuse to start a run unless the 1-minute load average is at most `T_LOAD1`, the host is on AC power and not thermally throttled.
- **FR6** A campaign MUST contain at least `N_RUNS` = 5 runs, interleaving contenders in a rotated order each run.
- **FR7** A "beat" MUST require: median engine rps at least `T_MARGIN` x the fastest rival's median on the same workload and concurrency, one-sided Mann-Whitney p < `T_P`, and engine p99 median at most the rival's p99 median.
- **FR8** Reports MUST state hardware, OS, date, model digests, precision (fp32), batch (1), concurrency, versions and the LOCAL-ONLY label. A claim MUST be scoped to those.
- **FR9** The harness MUST record peak RSS, idle RSS, cold start and artifact size per contender (AC-BENCH-03).
- **NFR1** One failed cell MUST fail the campaign and be named; none is dropped.
- **NFR2** The harness MUST NOT write outside `torviello-bench/evaluations/reports/<date>-competitive-cpu/` and its own contender venvs.
- **NFR3** Optimization of the engine MUST keep every H4 output bit-identical from ticket 0060 unless a task states otherwise and the parity gate covers it.

## Acceptance: hypotheses and proofs

| Id | Hypothesis | Experiment | Deciding observable | Falsified when |
|---|---|---|---|---|
| H1 | Every contender serves the same model with the same outputs | parity gate on the 64-image corpus, every contender, W1/W2/W3 | `parity_result` verdict | any contender over `T_PARITY` or below 100% top-1 |
| H2 | The generator is not the bottleneck and the host is quiet | per-cell generator CPU and `host_gate` | gen CPU < `T_GEN_BUSY`; load1 <= `T_LOAD1` | either threshold crossed, or `wrk` and `oha` rps disagree by more than `T_XGEN` |
| H3 | The fastest rival is identifiable | 5 interleaved runs, all contenders, tuned configs | rank by median rps per (workload, concurrency); rival named | no rival separates at p < `T_P` from the next; then the report names a tie, not a winner |
| H4 | The engine beats the fastest rival | FR7 on W1, W2, W3 at concurrency 8 and 32 | `verdict.beat` per cell | any required cell fails FR7. A partial win is reported per cell, never as "fastest" |
| H5 | A speedup that fails quality is rejected | degrade the engine output (F5) and re-run a cell | gate rejects, cell not published | the degraded cell is published |
| H6 | Tuning gave rivals a fair chance | each rival's frozen config beats its default config on W2 c=8 | tuned rps >= default rps | a tuned rival is slower than its default |
| H7 | The result is reproducible | repeat run 1's cell for the named rival and the engine on a later day | rank unchanged, ratio within the recorded spread | rank flips |
| H8 | Raw runtimes attribute the gap | R1..R3 forward-only rps at B threads | engine HTTP overhead = server rps shortfall vs R1 | R1 is slower than the engine server (impossible by construction; flags a harness bug) |

**Thresholds** (frozen now unless marked "first run"; never edited after the first campaign):

| Name | Value | Basis |
|---|---|---|
| `B` | 4 cores | M4 has 10 cores; leaves headroom for the generator and the OS |
| `T_PARITY` | 1e-4 absolute on probabilities (W2 ONNX vs torch); 1e-6 elsewhere | float32 runtime differences; set now from reasoning, checked in Task 2 |
| `T_GEN_BUSY` | the generator's own CPU time stays at or below 85% of its 2 worker threads | chosen now; saturation falsifies H2 (implemented in `loadgen.py`) |
| `T_LOAD1` | 2.0 | 1-minute load average before each run |
| `T_XGEN` | 10% | cross-generator rps agreement |
| `N_RUNS` | 5 (extend to 7 if H3 is a tie) | MWU n=5 gives a minimum one-sided p of 0.004 |
| `T_MARGIN` | 1.05 | a beat needs at least 5% on the median, so noise alone cannot win |
| `T_P` | 0.05 | one-sided Mann-Whitney U |
| warm-up / measure | 10 s / 30 s per cell | frozen from the first dry run in Task 0 (first run) |

**Fault-injection matrix** (edit exactly one input, expect a named phase, status and exit code):

| Id | Edit | Expected phase | Status | Exit |
|---|---|---|---|---|
| F1 | flip one logit in a rival's response | parity | reject | 3 |
| F2 | run the generator on 1 thread against concurrency 32 on the engine | load | `saturation_flag` | 4 |
| F3 | run `yes > /dev/null` x6 during the gate | host_gate | refuse | 5 |
| F4 | change one byte of the model file | pin check | digest mismatch | 6 |
| F5 | engine returns fp16-rounded scores | parity | reject (AC-BENCH-06) | 3 |
| F6 | kill a rival mid-measure | run | `contender_failed` | 7 |
| F7 | add "the fastest inference server" to the summary with no verdict | claim lint | fail | 8 |
| F8 | give one rival 8 threads instead of 4 | budget | reject | 9 |

**Given/When/Then** (traced to requirement and test):

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| a pinned model and corpus | every contender answers the corpus | all pass parity | FR1, FR3 | T-PAR-1 |
| a loaded host | the campaign starts | it refuses with exit 5 | FR5 | T-HOST-2 |
| a finished campaign | the verdict is computed | each cell has ratio, p, beat | FR7 | T-STAT-2 |
| a degraded engine | a cell runs | the cell is rejected | FR3 | T-PAR-3 |
| the final summary | claim lint runs | every "fastest" has a verdict and scope | FR8 | T-CLAIM-1 |

Principle: do not trust the instrument. A gate that cannot fail proves nothing, so every gate above has a fault that trips it, run before the real campaign. The parity proof shares no code with the engine: expected outputs come from a standalone `torch.jit` run on the corpus.

## Execution contract: one shot, nothing left open

**Preflight gate.** Print this list and stop if anything is missing:

1. Approval to `brew install oha` (generator with latency correction) and to create per-contender uv venvs with network access.
2. JDK 17+ for TorchServe (`java -version`; the host has a JVM, version checked in Task 0).
3. Mac on AC power, Low Power Mode off, no other heavy process; about 4 h of unattended wall clock.
4. Docker is not required.
5. Confirmation that results are LOCAL-ONLY (already given 2026-12-03) and may not be used for ticket 0061.

**Rules.** No stub, TODO, skip, xfail, placeholder or deferred spike. A spike ends in a working, tested procedure; if a contender cannot run on this host, the run stops and reports it as excluded with the reason (a recorded exclusion is an outcome, not an open item). By-design limits are stated above with ticket 0064. Thresholds marked "first run" are frozen once from the Task 0 dry run and never edited afterwards. Done means proven: every hypothesis holds on evidence (run ids in a proof log), lint, typecheck and tests green. If the engine does not beat the fastest rival after the bounded optimization rounds, that is a complete outcome: H4 is falsified, the report says so with the profile, and no "fastest" claim is made. On a mid-run failure: stop at the failing task, leave the tree and host clean (no stray servers: the harness kills its children and verifies no listener remains), report the failing proof with its log. Out of scope for the run: merge, push, runner runs, recurring runs.

## Global constraints

Never weaken a threshold, test or spec to pass (GOV-06..10, HPA-4). No mocks: real servers, real faults. Load limits apply to builds (`-j 2`, `nice -n 10`, one Cargo command at a time); the campaign deliberately uses `B` cores and the gate keeps the rest quiet. macOS: set `DYLD_LIBRARY_PATH` after `nice` (`nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib ...`). Infra automation is Python, no new shell scripts.

## Review focus

1. Is each rival tuned fairly (the sweep grid, equal `B`)? 2. Can the generator or the host explain the ranking? 3. Does the parity gate really fail on F1 and F5? 4. Is the beat rule (FR7) free of cherry-picking: all required cells, all runs, no dropped outliers?

## Decisions (all settled)

- The engine cannot disable auth by design (`TORCH_AUTH_ENABLED=false` is refused). The head-to-head runs the engine with its documented open-instance setting (`access_control.default_public = true`, no token verified per request) against rivals that have no auth; the engine with JWT on is measured as an extra labelled row (`engine-auth`) and never used for a beat verdict. (2026-12-03)
- Rivals are ranked by median rps per cell; the single fastest rival per cell is the target (owner, 2026-12-03: "find the fastest one and beat that").
- Local-only, this Mac (owner, 2026-12-03). It is relative ranking on one host, never a runner or cross-hardware claim; ticket 0061 still needs the runner.
- The raw-runtime comparison and the HTTP-stack comparison are both in scope (owner chose both).
- Triton is excluded as non-comparable on macOS.
- Output parity outranks speed (AC-BENCH-06).

## File structure (one source file, one test file)

| Source | Test |
|---|---|
| `benchmarks/benchlib/hostgate.py` | `benchmarks/tests/test_hostgate.py` |
| `benchmarks/benchlib/loadgen.py` | `benchmarks/tests/test_loadgen.py` |
| `benchmarks/benchlib/stats.py` | `benchmarks/tests/test_stats.py` |
| `benchmarks/benchlib/tuning.py` | `benchmarks/tests/test_tuning.py` |
| `benchmarks/benchlib/campaign.py` | `benchmarks/tests/test_campaign.py` |
| `benchmarks/benchlib/claims.py` | `benchmarks/tests/test_claims.py` |
| `benchmarks/benchlib/workloads.py` | `benchmarks/tests/test_workloads.py` |
| `benchmarks/benchlib/contenders/{engine,fastapi_torch,torchserve,fastapi_onnx,litserve,bentoml}.py` | `benchmarks/tests/test_contenders.py` (one real server per contender) |
| `benchmarks/benchlib/parity.py` (extend) | `benchmarks/tests/test_parity.py` (extend) |
| `benchmarks/contenders/<name>/pyproject.toml` | covered by `test_contenders.py` |

A guard test checks the one-to-one mapping.

## Tasks

### Task 0: Facts and dry run (spike; ends in written answers)

**Tests:** `T-PIN-1` version lock complete. **Creates:** `benchmarks/contenders/versions.lock.json`, `evaluations/reports/<date>-competitive-cpu/task0.md`. **Interfaces:** none.

- [ ] Resolve every version with context7 or the package index; record wheel hashes, JVM, macOS and libtorch builds.
- [ ] Install `oha`; confirm it sends a multipart POST from a body file and reports latency-corrected percentiles.
- [ ] Start each contender once with the demo model; answer in writing: Q1 does TorchServe 0.12 run on this JVM and Python (and is it still maintained)? Q2 is Triton comparable (expected no)? Q3 does ONNX Runtime run the ResNet-18 export with 4 threads? Q4 what do idle RSS and cold start look like? Q5 what are the dry-run rps numbers (used only to size warm-up and measure windows, never as results)?
- [ ] Freeze the "first run" thresholds from the dry run. Commit: `Record contender versions and dry-run facts for the competitive benchmark (ticket 0063)`.

**Acceptance:** Q1..Q5 answered; `T-PIN-1` green.

### Task 1: Spec deltas

**Tests:** `T-SPEC-1` the new checks exist and trace to RP-016; `T-DOC-1` BENCHMARKS.md carries the amended local rule. **Modifies:** `specifications/acceptance-criteria.md`, new `specifications/checks/AC-BENCH-08.md`, `AC-BENCH-09.md`, the `.feature` file, `torviello-docs/docs/BENCHMARKS.md`, `benchmarks/README.md`.

- [ ] Add the tests; run, expect FAIL.
- [ ] Write the spec deltas below; run, expect PASS. Commit: `Specify the same-host competitive ranking and beat rule (ticket 0063)`.

**Spec deltas** (text to land):

- **AC-BENCH-08** (RP-016, Automated): a competitive result run on one developer host is valid only as a same-host relative ranking, carries the LOCAL-ONLY label, the host manifest and a quiet-host record, and is never cited as runner or cross-hardware evidence.
- **AC-BENCH-09** (RP-016, Automated): a "beat" requires the median margin `T_MARGIN`, one-sided Mann-Whitney p below `T_P` over at least `N_RUNS` interleaved runs, and a p99 no worse; each rival ran its frozen tuned configuration under an equal compute budget.
- **Feature scenario 6:** "Rank on one host only as a qualified relative result" with Given/When/Then for the label and the host record.
- **BENCHMARKS.md:** replace "Local results do not establish cross-hardware or competitor claims" with: a competitor claim is allowed only as a dated same-host relative ranking under AC-BENCH-08 and 09; it never establishes a cross-hardware or runner claim.

**Acceptance:** supports every H.

### Task 2: Workloads, models, corpus, golden outputs

**Tests:** `test_workloads.py` (`T-WL-1` digests stable across two exports; `T-WL-2` the 64-image corpus decodes identically in torch and in the engine; `T-WL-3` golden outputs match a second independent `torch.jit` run). **Creates:** `benchlib/workloads.py`, `benchmarks/fixtures/resnet18/` (TorchScript, ONNX, manifest). **Interfaces:** `export_resnet18(seed) -> Paths`, `corpus() -> list[bytes]`, `golden(model_id) -> list[list[float]]`.

- [ ] Tests, run, FAIL; implement; PASS. Check `T_PARITY` against ONNX vs torch and record the observed difference. Commit: `Add the ResNet-18 workload, corpus and golden outputs (ticket 0063)`.

**Acceptance:** H1 groundwork, F4.

### Task 3: Host gate and environment record

**Tests:** `test_hostgate.py` (`T-HOST-1` quiet host passes, load/thermal/power fields recorded; `T-HOST-2` six busy loops make it refuse with exit 5, F3). **Creates:** `benchlib/hostgate.py`. **Interfaces:** `check(limit_load1) -> HostRecord`, raises `HostBusy`.

- [ ] Tests, FAIL; implement (`os.getloadavg`, `pmset -g batt`, `pmset -g therm`); PASS. Commit: `Refuse to benchmark on a busy or throttled host (ticket 0063)`.

**Acceptance:** H2, F3.

### Task 4: Load generator driver

**Tests:** `test_loadgen.py` (`T-LOAD-1` parses real `oha` JSON from a real local server; `T-LOAD-2` one-thread generator at concurrency 32 raises `saturation_flag`, F2; `T-LOAD-3` `wrk` and `oha` agree within `T_XGEN` on a fixed server). **Creates:** `benchlib/loadgen.py`. **Interfaces:** `run(url, body, concurrency, rate=None, warmup_s, measure_s) -> LoadResult`.

- [ ] Tests, FAIL; implement; PASS. Commit: `Drive load with oha and detect a saturated generator (ticket 0063)`.

**Acceptance:** H2, F2.

### Task 5: Contender adapters

**Tests:** `test_contenders.py` (`T-CON-1..6` each adapter starts a real server, answers one corpus request, reports idle RSS and ready time, and leaves no listener after `stop()`; `T-BUDGET-1` total threads x workers equals `B` for each; F8 asserts a violating config is rejected). **Creates:** `benchlib/contenders/*.py`, `benchmarks/contenders/<name>/pyproject.toml` with locks. **Interfaces:** `class Contender: start(config) -> Handle; url; request(image) -> (headers, body); stop()`.

- [ ] Tests, FAIL; implement each adapter against its real server; PASS. A contender that cannot run on this host stops the task with a written exclusion (Q1/Q3). Commit per contender: `Add the <name> contender adapter (ticket 0063)`.

**Acceptance:** H1, F6 (kill test), F8.

### Task 6: Parity gate

**Tests:** extend `test_parity.py` (`T-PAR-1` all contenders pass on the corpus; `T-PAR-2` F1 one flipped logit rejects with exit 3; `T-PAR-3` F5 fp16-rounded engine output rejects). **Modifies:** `benchlib/parity.py`. **Interfaces:** `gate(contender, workload) -> ParityResult`.

- [ ] Tests, FAIL; implement; PASS. Mutation check: loosen `T_PARITY` x1000 in a scratchpad copy; `T-PAR-2` and `T-PAR-3` must fail; restore. Commit: `Reject any contender whose outputs differ from the golden outputs (ticket 0063)`.

**Acceptance:** H1, H5, F1, F5.

### Task 7: Tuning sweep

**Tests:** `test_tuning.py` (`T-TUNE-1` the sweep emits a frozen `configs.json` with one config per contender and workload, every config within `B`; `T-TUNE-2` the chosen config's rps is at least the default's, H6). **Creates:** `benchlib/tuning.py`, the grid: workers {1,2,4} x intra-op threads {1,2,4} subject to `B`, plus each server's batching and worker knobs. For the engine the grid covers `inference_permits` and `inference_intra_threads`.

- [ ] Tests, FAIL; implement; run the sweep once on the host (about 40 min); commit the frozen configs: `Freeze the tuned configuration of every contender (ticket 0063)`.

**Acceptance:** H6.

### Task 8: Campaign runner and statistics

**Tests:** `test_stats.py` (`T-STAT-1` Mann-Whitney one-sided on known distributions gives the known p; `T-STAT-2` identical samples never produce `beat`; `T-STAT-3` a shifted sample with margin below `T_MARGIN` does not beat); `test_campaign.py` (`T-RUN-1` rotated order is a Latin square; `T-RUN-2` a throttled run is discarded and repeated and logged; `T-RUN-3` F6 failed cell fails the campaign naming it). **Creates:** `benchlib/stats.py`, `benchlib/campaign.py`, `just bench-compete`.

- [ ] Tests, FAIL; implement; PASS. Commit: `Run the interleaved campaign and decide a beat from medians and a rank test (ticket 0063)`.

**Acceptance:** H3, H4 machinery, F6.

### Task 9: Campaign 1 and the named target

- [ ] Run the fault matrix F1..F8 once and record each result (every fault must trip its gate before any real number is trusted).
- [ ] Run `just bench-compete campaign` (5 runs, extend to 7 on a tie). Write `<date>-competitive-cpu/{results.json,summary.md,analysis.md}`: the ranking, the named fastest rival per cell, the engine's ratio and p, and the H4 verdict. Run claim lint (`T-CLAIM-1`, F7). Commit: `Record campaign 1 of the competitive CPU benchmark (ticket 0063)`.

**Acceptance:** H1, H2, H3, H5, H8.

### Task 10: Beat the target (bounded: at most 2 rounds)

Only if H4 is falsified in campaign 1. Per round: profile the engine with `cargo build --profile profiling` and Instruments or samply on the losing cell; name the top cost with file and line; pick one lever from this list, in this order of expected payoff and with its own parity test: (a) tune libtorch, i.e. freeze and `optimize_for_inference` at load, intra-op threads, inference mode; (b) HTTP path: TCP_NODELAY, response serialization, connection reuse; (c) opt-in dynamic micro-batching across concurrent requests (the lever rival servers use) behind a flag, with the parity gate covering batched outputs; (d) a different runtime backend (ONNX Runtime) behind the same `Backend` port. Each lever is test-first (characterization test, parity test, then the change), keeps the allocation and reactor proofs of ticket 0060 green, and ends with a re-run of the affected cells (3 runs, same protocol). Round 2 only if round 1 closed part of the gap and the profile names a next cost. Commit per lever: `<what> (ticket 0063)`.

- [ ] After round 2 (or the first round that wins), run the full 5-run campaign again and apply FR7 unchanged.

**Acceptance:** H4 holds, or H4 is falsified with the final profile and a recorded per-cell gap.

### Task 11: Report, docs, close

- [ ] Update `torviello-docs/docs/BENCHMARKS.md`, `benchmarks/README.md`, `torviello-bench/README.md` status, the engine README performance section. Claim wording is scoped: "On an Apple M4 (this host), <date>, fp32, batch 1, concurrency N, LOCAL-ONLY ..." and nothing wider.
- [ ] Run the gates: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features --locked -j 2 -D warnings`, `cargo test --workspace --locked -j 2 --all-features`, bench pytest, enforcer and docs pytest, contract check. Log evidence in ticket 0063 and close it with `--evidence`.

**Acceptance:** all H, all F.

## TDD plan and test inventory

Characterization first for every engine change in Task 10 (the 0060 differential, allocation and reactor tests are the net). Red, then green, then refactor. Mutation checks: commit first, copy the file to the scratchpad, mutate, run, restore from the copy, never `git checkout` after a mutation. Differential test: the engine against `torch.jit` on the corpus (shares no code with the engine). IDs: T-PIN, T-SPEC, T-DOC, T-WL, T-HOST, T-LOAD, T-CON, T-BUDGET, T-PAR, T-TUNE, T-STAT, T-RUN, T-CLAIM, T-LOG.

## Rollout and rollback

The harness is additive (`just bench-compete`); rollback is deleting it. Engine levers in Task 10 ship behind flags (`inference_batching`, `backend`) default off, so default behaviour and all 0060 proofs are unchanged. Observable rollback trigger: any parity-gate or 0060 proof failure reverts the lever's commit. No hand-offs outside the repo.

## Part 2: test specification

One section per test file; helpers named, key assertions listed. All tests use real servers and real faults.

**`test_hostgate.py`** helpers `spin_load(n)` (real busy loops). T-HOST-1 fields present and numeric; T-HOST-2 `check(2.0)` raises `HostBusy` under 6 loops; T-LOG-1 `host_gate` event fields.
**`test_loadgen.py`** helpers `echo_server()` (a real local HTTP server). T-LOAD-1 rps within 5% of the server's own counter; T-LOAD-2 `saturation_flag` raised; T-LOAD-3 `wrk` vs `oha` within `T_XGEN`; T-LOG-5/6.
**`test_stats.py`** pure functions. T-STAT-1 U and p equal reference values from `scipy.stats.mannwhitneyu` on fixed samples; T-STAT-2, T-STAT-3 as above.
**`test_contenders.py`** helpers `serve(name)`. T-CON-1..6 one request answered correctly; `stop()` leaves no listener (`lsof`); T-BUDGET-1; T-LOG-3/4/7.
**`test_parity.py`** T-PAR-1..3 and T-LOG-4.
**`test_tuning.py`** T-TUNE-1, T-TUNE-2.
**`test_campaign.py`** T-RUN-1..3, T-LOG-8/9.
**`test_claims.py`** T-CLAIM-1: every sentence with "fastest", "faster" or "beats" in the report and docs has a verdict id and a scope; F7 fails it.
**`test_workloads.py`** T-WL-1..3.
