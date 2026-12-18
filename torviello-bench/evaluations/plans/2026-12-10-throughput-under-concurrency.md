# Throughput and Tail Latency Under Real Concurrency Implementation Plan

Part 1 is the plan; Part 2 is the test specification. This is plan 1 of 5 in the "next engine capabilities" series (plan 2 per-model queues and lifecycle, plan 3 Postgres/rate limiting/tenancy, plan 4 Kubernetes/scale-to-zero, plan 5 CUDA). Execution order is P1 -> P2 -> P3 -> P4 -> P5 (X1).

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or `superpowers:executing-plans`). Steps use `- [ ]` checkboxes.

**Goal:** On the single-node CPU benchmark host, the engine beats the fastest rival at 1, 2, 8, 32 and 128 clients under two pre-registered classes, over 7 paired runs, with zero failed and zero shed requests: compute-bound cells (ResNet-18 and the real models) at a median throughput ratio of at least 1.10 (every run at least 1.05) with median p99 no worse; overhead-bound cells (the demo models) at a median ratio of at least 5.0 (every run at least 4.0) with median p99 at most half the rival's. Batching, adaptive threads and the raw tensor field are adopted only where their own pre-registered proofs hold; "the default stays off for model M, proven" is a valid end state.

**Architecture:** One new harness lane (`benchlib/lane.py`) runs the existing contenders at five concurrencies and judges each cell by class over 7 paired runs, behind an A/A noise gate (the engine against itself must read within [0.97, 1.03] before any verdict is trusted). Engine levers are config-first and measured by the lane: micro-batching (a per-model hint under a global ceiling, flipped on per model only by the pre-registered rule), adaptive intra-op threads, OMP spin policy. One wire addition (`Tensor.data_le`, a raw little-endian `bytes` field) removes the float decode copy. A profile spike on real models decides which audio and decode functions get fixed.

**Tech Stack** (verified 2026-12-10): Rust 1.96.1 locally and 1.100.1 in CI; tch 0.27.0 on libtorch 2.15.0 (ticket 0065 log); prost 0.14.6 (plan 2026-12-09); axum 0.8; `oha` 1.17.0 (`oha --version`); Python 3.12 venv in `torviello-bench/benchmarks/contenders/_shared`; host Mac16,13, 10 logical CPUs, benchmark budget 2 cores per contender (`contenders/base.py:18` `BUDGET_CORES = 2`).

**Spec:** none; derived from this conversation (owner asked for a high, tight acceptance bar) and the reviewer's attack of 2026-12-10. Normative homes touched: RP-016 (benchmark), ENG-022 (performance), ENG-021 (wire, a new field), `contracts/proto/torviello/v1/inference.proto`.

**Status:** 🚧 WIP (ticket 0072)

## What the operator does

1. Plug in AC power, close other heavy work, run `caffeinate -dims` in a separate terminal (about 1 minute).
2. Preflight: `python -m benchlib.compete lane --preflight` from `torviello-bench/benchmarks` prints every missing item below and exits 2 (under 1 minute).
3. Final lane for w1..w6: `python -m benchlib.compete lane --runs 7` (about 6 hours: 30 cells x 6 contenders x at least 12 s x 7 runs, cells lengthened to reach 1,000 samples, plus the A/A gate and burn-in; the harness voids and repeats a round when load1 exceeds 5, up to 6 voids per round as in `campaign.py` `MAX_VOIDS`). Real-model lane: `python -m benchlib.compete lane --runs 7 --workloads w7,w8,w9` (about 11 hours: 15 cells x 6 contenders x at least 60 s x 7 runs, minus the cells listed as excluded before the run). Exit 0 = every hypothesis cell won; 1 = a cell lost or a check failed (the report names it); 2 = preflight or host refusal.
4. Read `evaluations/reports/<run date>-throughput-lane/report.md` (the verdict table, per-run numbers, spread, the A/A table, the proof log) (5 minutes).
5. Engine operators change nothing unless they want to: after Task 5 and Task 6 the shipped defaults are whatever those tasks proved (possibly unchanged), and `TORCH_BATCH_MAX`, `TORCH_BATCH_WAIT_US`, `TORCH_BATCH_QUEUE`, `TORCH_ADAPTIVE_THREADS`, `TORCH_INTRA_THREADS` remain overrides. To roll back a default flip: set `TORCH_BATCH_MAX=1` or `TORCH_ADAPTIVE_THREADS=false` and restart (under 1 minute).

## Logging and debugging

| Event / signal | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `batch_wait_seconds` histogram (new) | metric | `observability::batch_wait` | none (a seconds histogram of how long a row waited for company) | one per batched row |
| `tensor_payload_total` counter (new) | metric | `observability::tensor_payload` | `encoding` (json, float, raw) | one per `/infer` request |
| `batch_size` histogram (existing, `observability.rs` fn `batch_size`, line 84 at commit f32e9cd8 lineage, re-locate by symbol) | metric | batcher | rows | one per forward |
| `inference_shed_total` counter (existing, `observability.rs`, line 62 at the same lineage) | metric | pool and batcher | `route` | one per shed request; the zero-shed observable |
| `batch_shed` (existing, `batch.rs` fn `shed`, line 191 at the same lineage) | warn | batcher | `queue_len` | at most 1 per second |
| `stage_config` / `pool_config` (existing) | info | startup | gains `batch_max`, `batch_wait_us`, `batch_queue`, `adaptive_threads`, `prepare_slots` where missing | once per start |
| `batch_formed` (existing, `batch.rs` fn `flush`) | debug | batcher | `size`, `reason` (full, timeout) | one per batch, dev only |
| `lane_cell` | info | `benchlib.lane` | `workload`, `class` (compute, overhead), `contender`, `clients`, `run`, `rps`, `p99_ms`, `samples`, `ok`, `errors`, `shed`, `generator_busy` | one per measured cell |
| `lane_void` | warn | `benchlib.lane` | `reason` (host_busy, spread, generator_saturated, aa_gate), `load1` | one per voided round |
| `lane_aa` | info | `benchlib.lane` | `workload`, `clients`, `ratio_rps`, `ratio_p99`, `in_band` | one per A/A gate |
| `lane_verdict` | info | `benchlib.lane` | `workload`, `class`, `clients`, `ratio_median`, `ratio_min`, `p99_ratio_median`, `spread`, `won` | one per cell |
| `crosscheck_mismatch` | warn | `benchlib.crosscheck` | `workload`, `clients`, `oha_rps`, `independent_rps`, `delta` | one per disagreeing cell |

- Production runs at info and every failure must be diagnosable from info: a shed shows in `inference_shed_total{route}` and `batch_shed`; a slow tail shows in `batch_wait_seconds` against `batch_size`; a wire problem shows in `wire_requests_total{outcome="rejected"}` (existing). Dev and staging run at debug (`batch_formed`).
- Redaction: no body bytes, tensor values, transcripts, image or file names, or raw error strings are logged. `lane_*` lines carry numbers and ids only; real-model file paths are never written to a report (only the sha256 and the licence id).
- Alert rule (hand-off, not in repo): `rate(inference_shed_total[5m]) > 0` for more than 5 minutes means the queue limit is below the client count; `histogram_quantile(0.99, batch_wait_seconds) > 2 * TORCH_BATCH_WAIT_US` means the batcher waits longer than configured.
- Operator runbook (one paragraph in the report README): tail high and `batch_size` near 1 means the wait is wasted, lower `TORCH_BATCH_WAIT_US`; sheds with `batch_shed` means raise `TORCH_BATCH_QUEUE` to at least the client count; sheds on a 128-client run with the pool path (no `batch_shed`) means raise `INFERENCE_MAX_QUEUE_DEPTH` (waiters are capped by it) and `TORCH_INFERENCE_QUEUE_WAIT_MS`.
- Each signal has a test: T-OBS-01 (batch_wait), T-OBS-02 (tensor_payload), T-LANE-04 (lane lines carry no body or path), T-LANE-08 (`lane_aa` and the `aa_gate` void).
- Log schema and size cap: `lane_*` records are single-line JSON with at most 512 bytes each, one per cell (at most 45 x 7 x 6 lines per campaign, plus one `lane_aa` per gate).

## Scope

In (the five owner items):
1. A high-concurrency lane at 1, 2, 8, 32 and 128 clients for ResNet-18 (w2) and the demo models (w1, w3, w4, w5, w6) against the existing rivals (`compete.py:62` `RIVALS`: fastapi-torch, fastapi-ort, litserve, bentoml, torchserve).
2. Micro-batching decided per model by a pre-registered rule (`runtime/batch.rs`): on where it proves a gain, off where it does not.
3. The ResNet-18 c=2 p99 loss (engine 26.1 ms vs rival 22.7 ms in campaign 5, ticket 0067 log 2026-12-06).
4. `Tensor.data_le`, a raw little-endian bytes field, backward compatible.
5. Real detection and speech lanes (w7, w8, w9) and a profile-driven fix list.

Out (by design, with reasons; owned by other plans): per-model queues and model lifecycle (plan 2: this plan adds only a per-model batch hint, not a queue per model); Postgres, rate limiting, tenancy (plan 3); Kubernetes and scale-to-zero (plan 4); CUDA (plan 5), including the 1.5x-class batching gain that is expected on GPU (plan 5 owns it; on this CPU ticket 0065 log 2026-12-07 Q3 measured 0.91x). Not re-proposed because already measured: the ONNX backend (0.32x of TorchScript, ticket 0065 log 2026-12-07), freeze/`optimize_for_inference` on top of the channels_last asset (no 1.05x gain, ticket 0065 Task 3), preprocessing scratch reuse (latency neutral).

### Stack and versions

| Component | Version | Why |
|---|---|---|
| tch / libtorch | 0.27.0 / 2.15.0 | `Tensor::from_data_size` copies raw bytes straight into libtorch memory |
| prost | 0.14.6 | `bytes` fields decode as slices of the request buffer (`wire/mod.rs` comment, line 126 at commit f32e9cd8 lineage, re-locate by symbol) |
| `allocation_counter` | already a dev-dependency (used in `tests/unit/audio_perf.rs:9`) | counts decode allocations |
| oha | 1.17.0 | primary load generator (`loadgen.py`) |
| Python `http.client` + threads | stdlib | independent load generator for the cross-check |
| PyTorch / torchaudio / torchvision (venv `_shared`) | as pinned in `versions.lock.json` | the direct (outside the engine) forward for H13 and the export of the real models |

### Gaps this plan closes

1. The competitive benchmark runs only 1 and 2 clients (`report.py:20` `CONCURRENCIES = (1, 2)`; `campaign.py` `Protocol.concurrencies`); nothing is measured at 8, 32 or 128.
2. The batcher (`batch.rs`) is default off and refuses `batch_max > 1` without prepare slots; its throughput gain is UNMEASURED on the engine build (ticket 0065 log 2026-12-07 "Throughput H3/M7/S3 UNMEASURED"; the python-torch indication was 0.91x).
3. Its default queue is `batch_max * permits` (`config.rs` fn `load`, the `inference_batch_queue` default, lines 218-220 at commit f32e9cd8 lineage), far below 128 clients, and the pool's waiters are capped by `max_queue_depth` (default 32, `config.rs` line 201-203; `pool.rs` fn `from_config`), so 128 clients shed even with the batcher off unless the lane pins both.
4. ResNet-18 at c=2 loses p99 in the full campaign (26.1 vs 22.7 ms) and wins it in the focused run (22.6 vs 23.1 ms); per-run engine p99 spread was 21.8 to 28.8 ms (ticket 0067).
5. `/infer` carries the tensor as a `Vec<f32>`: `struct TensorValue` holds `data: Vec<f32>` (`api/tensor/mod.rs` line 36) and `fn decode` (lines 63-77) moves the protobuf `input.data`, which prost generates as `Vec<f32>` for a packed `repeated float`, into it; then `fn input_tensor` in `runtime/torchscript.rs` (line 264, re-locate by symbol) copies it again with `Tensor::from_slice`. Re-locate all lines by symbol.
6. `/detect`, `/stt`, `/tts` are timed only on tiny demo models (`registry.py` `DEMO_DETECTOR`, `DEMO_STT`, `DEMO_TTS`), so any cost in `audio::resample` (`audio.rs:147`), `audio::ctc_greedy` (`audio.rs:206`) or decode is invisible.

## Alternatives considered

| Option | Verdict |
|---|---|
| Keep the Mann-Whitney beat rule | Rejected as the verdict: at 3 runs the minimum p-value is 1/20 = 0.05 and no cell could pass; at 7 runs it is 1/3432 but it carries no effect size. It stays in the report (`stats.py:mann_whitney_greater`) as a diagnostic, never as the verdict. |
| One flat bar (1.20x on every run of every cell) | Rejected on evidence: unreachable on compute-bound cells (ResNet-18 c=1/c=2 observed 1.107 / 0.933 / 1.204 / 1.225 across campaigns 3 and 5; ticket 0067 log 2026-12-05 says c=2 is at the shared compute ceiling) and far too loose on overhead-bound cells (the demo models won 7.0x to 12.1x at c=1,2 in `reports/2026-12-05-competitive-cpu/results.json` verdicts). |
| **Two pre-registered classes over 7 paired runs, median plus per-run floor** | **Chosen:** each cell's class is fixed in this plan by workload, before any run; the median bar and the per-run floor are both falsifiable, and the class bars cannot be traded against each other. |
| One global batch size | Rejected: the demo classifier and ResNet-18 amortize differently (ticket 0065 Task 0: batch 8 per-image 0.91x on ResNet-18). |
| **Global ceiling plus a per-model `batch_max` hint in the registry** | **Chosen:** smallest change that lets one model batch and another not (X4); plan 2 makes the batcher per loaded model, plan 5 places it on the model's GPU. |
| Engine-side core pinning (macOS) | Rejected pending Q4 and left as by-design limit ticket 0074: macOS exposes no hard CPU affinity and thread QoS needs `unsafe` FFI, which `unsafe_code = "forbid"` (`Cargo.toml:12`) refuses. Pinning is evaluated only as a harness-level cpuset applied equally to every contender on the Linux container lane. |
| Rewrite the raw tensor as `Vec<f32>` via `bytemuck` | Rejected: a new dependency and an alignment cast; `from_data_size` takes `&[u8]` and needs neither. |
| Open-source YOLO family detectors | Rejected as a default: AGPL licences conflict with a redistributable benchmark; the candidates named in the preflight avoid them. |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| Batching gains nothing on 2 CPU cores (per-image forward 11.08 ms at batch 1, 12.16 at b8, 42.58 at b16; ticket 0065 log 2026-12-07 Q3: "S3 NOT REACHABLE on this CPU") | Task 1 measures per-image forward on the engine build first; Task 5 decides each model by the pre-registered flip rule over 7 paired runs; the end state "default stays off for model M" is valid and evidenced; the 1.5x-class gain is expected on GPU and owned by plan 5 | H5, T-BATCH-D1 |
| Batching ON hurts a model it was not meant for (plumbing cost on hint-less models) | H5b: shipped default and a hint-less pass-through arm are both held to >= 0.97x throughput at 8/32/128 and p99 at 1 client <= 1.05x | H5b, T-BATCH-D1 |
| The class bars are not reachable on a cell | A lost cell is a FAILED hypothesis reported with its evidence and its profile; it never becomes a pass, and the plan is NOT done until it holds | H1, H12, T-LANE-01 |
| The load generator saturates at c=128 and the engine looks slower | `generator_busy` limit 0.85 (`loadgen.py:run_load`), generator threads scale with clients, independent cross-check at 3%, A/A gate | H11, T-LANE-05, T-LANE-08, T-LANE-11, F3 |
| The host is too noisy for a 3%-class claim | A/A gate (engine vs engine within [0.97, 1.03]) before every measurement block; outside the band the block is void and repeated, never waived | H11, T-LANE-08, F15 |
| Default queue sheds at 128 clients (batcher queue `batch_max * permits`, and waiters capped by `max_queue_depth` 32) | Lane pins `TORCH_INFERENCE_QUEUE_WAIT_MS=10000` and `INFERENCE_MAX_QUEUE_DEPTH=256`; default batch queue becomes at least 256 when batching is on; zero shed asserted on every run | H3, T-CFG-03, T-CFG-06 |
| A rival fails or times out at c=128 and "wins" by erroring | A rival cell with errors is reported as `rival_failed` and its ok-only throughput is used; the engine still must beat it | T-LANE-02 |
| Batched rows differ from single rows | Per-row parity against single-row forwards on real ResNet-18 weights | H6, T-BATCH-D2 |
| Raw and float paths diverge | Differential test, exact bit equality | H8, T-RAW-01 |
| Real models change fairness (rivals cannot load them) | Every rival loads the same TorchScript file and the same corpus bytes; a parity gate refuses a rival whose output differs | H9, T-REAL-02 |
| Real-model cells too slow to produce 1,000 samples or to queue within 10 s | The excluded cells are listed in `models.lock.json` BEFORE the run from the Task 8 spike; the lane refuses to measure or to omit a cell that is not on the list | H12, T-REAL-05 |
| Thermal throttling or battery during the long run | Existing `hostgate` refuses battery and throttled hosts and re-checks per round | T-LANE-12, F5 |
| A default flip of batching leaves `prepare_slots` at 0 and the engine refuses to start (`Config::validate`: `inference_batch_max > 1 && inference_prepare_slots == 0`) | Any flip also sets a valid `inference_prepare_slots` default; a test boots the shipped default config | H7, T-CFG-05, F16 |
| `config.rs` is 493 lines and `runtime.rs` 496; new code pushes them past the 500 limit (CQ-02) | Task 0 extracts both below 460 first, behind characterization tests | T-CFG-01, T-RUNTIME-01 |

### Risks pinned by tests

Each risk above maps to at least one test id (the `Pinned by` column lists the hypothesis and fault ids as well):

| Risk (short) | Test id(s) |
|---|---|
| Batching gains nothing on 2 cores | T-BATCH-D1 |
| Batching ON hurts a hint-less model | T-BATCH-D1, T-CFG-02 |
| Class bars not reachable on a cell | T-LANE-01 |
| Load generator saturates at c=128 | T-LANE-05 (F7), T-LANE-08, T-LANE-11 (F3, the saturation drill) |
| Host too noisy for a 3%-class claim | T-LANE-08, T-LANE-10 |
| Default queue sheds at 128 clients | T-CFG-03, T-CFG-06, T-BATCH-D3 |
| A rival errors at c=128 and "wins" | T-LANE-02 |
| Batched rows differ from single rows | T-BATCH-D2 |
| Raw and float paths diverge | T-RAW-01, T-RAW-05 |
| Real models change fairness | T-REAL-02 |
| Real-model cells too slow | T-REAL-05 |
| Thermal throttling or battery | T-LANE-12 (F5: a recorded battery host record is refused, exit 2, phase `preflight`) |
| Default flip leaves `prepare_slots` at 0 | T-CFG-05 |
| `config.rs` and `runtime.rs` pass 500 lines | T-CFG-01, T-RUNTIME-01 |
| Instrument risks (a check that cannot fail) | T-LANE-06, T-LANE-07, T-LANE-10 and the static `ast` check in `test_crosscheck.py` |

## Requirements

- **FR-1** The harness MUST run every workload at 1, 2, 8, 32 and 128 clients, with `T_LANE_RUNS` = 7 independent runs (fresh processes, contender order rotated per run by `latin_square`), after one discarded burn-in round and after the A/A gate (FR-14).
- **FR-2** Cell classes are fixed by workload and MUST NOT be chosen or changed after a run: compute-bound = w2 (ResNet-18) and w7, w8, w9 (real models) at every concurrency; overhead-bound = w1, w3, w4, w5, w6 (demo models) at every concurrency. The fastest rival is fixed per cell by the median of its 7 runs; the per-run ratio is engine rps over that rival's rps in the same run. A compute-bound cell is `won` only if the median per-run ratio >= `T_RATIO_C`, every per-run ratio >= `T_RATIO_C_RUN`, and the engine median p99 <= `T_P99_C` x the rival median p99. An overhead-bound cell is `won` only if the median ratio >= `T_RATIO_O`, every run >= `T_RATIO_O_RUN`, and the engine median p99 <= `T_P99_O` x the rival median p99.
- **FR-3** The report MUST state, per cell and contender, the 7 run values, the median, and the spread `(max - min) / median`; an engine spread above `T_LANE_SPREAD` voids the round (repeated up to 6 times) and a cell that never stabilizes is `unstable`, which counts as not won. A lost or unstable cell is a FAILED hypothesis reported with its evidence; it is never reclassified, relaxed or dropped.
- **FR-4** Every measured run MUST record failed requests (non-2xx plus transport errors), shed requests (`inference_shed_total` delta plus HTTP 429s) and generator saturation; a cell with any failed or shed engine request MUST fail. There is no exemption set.
- **FR-5** The queue limit MUST be pinned as numbers in the lane configuration for the engine arm: `TORCH_INFERENCE_QUEUE_WAIT_MS=10000` (the maximum `Config::validate` accepts, `MAX_QUEUE_WAIT_MS` `config.rs:22` and the check at line 373 at commit f32e9cd8 lineage; the reviewer's proposed 15000 is refused at startup, see F17) and `INFERENCE_MAX_QUEUE_DEPTH=256` (the waiter cap; the default 32 cannot hold 128 clients, `pool.rs` fn `from_config`); with batching on also `TORCH_BATCH_QUEUE` of at least 256. The above-the-limit set `T_LIMIT` is the EMPTY set: every cell must show zero 429 and zero non-2xx.
- **FR-6** Micro-batching MUST be on by default for a model only if Task 5's pre-registered flip rule holds for that model (FR-6a); the effective rows per forward MUST be `min(global ceiling, model hint)`; a model without a hint, or whose effective rows are 1, MUST behave exactly as today and MUST NOT wait for company. FR-6a: on/off throughput at 32 clients, median of 7 paired runs >= `T_FLIP`, every run >= `T_FLIP_RUN`, A/A gate passed.
- **FR-6b** Independent of any flip, batching ON MUST never hurt: for the shipped default and for a hint-less pass-through arm, throughput at 8, 32 and 128 clients >= `T_NOHARM` (median of 7 paired runs, every run >= `T_NOHARM_RUN`) and p99 at 1 client <= `T_BATCH_C1` (7 paired runs, A/A gate, at least `T_SAMPLES` samples behind the p99).
- **FR-6c** A flip of any batching default MUST also set a valid `inference_prepare_slots` default (X5): `Config::validate` rejects `inference_batch_max > 1` with `inference_prepare_slots == 0`; the shipped default configuration MUST validate and the engine MUST start with it.
- **FR-7** Batched answers MUST equal single-row answers (same labels, scores within `T_BATCH_PARITY`).
- **FR-8** `Tensor` MUST gain `bytes data_le = 4`; the old `repeated float data = 3` MUST still be accepted; a request with both set, a length that is not a multiple of 4, a length that disagrees with `shape`, or a non-finite value MUST be 400 `invalid_input`; an `InferResponse` MUST mirror the request's encoding.
- **FR-9** Decoding and validating a raw tensor MUST allocate at most `T_RAW_ALLOC` bytes for the tensor payload.
- **FR-10** `Runtime` MUST gain `infer_raw(&self, bytes: &[u8], shape: &[i64])` with a portable default and a TorchScript override that makes exactly one copy (`from_data_size`); big-endian targets MUST use the default.
- **FR-11** Real detection, STT and TTS models MUST be benchmarked as w7, w8, w9 under FR-1 to FR-5, with a parity gate that rejects any contender whose output differs from the reference corpus answer. Each real-model cell lasts `max(60 s, the time the slowest contender needs for T_SAMPLES samples)`; cells that cannot produce 1,000 samples in `T_CELL_MAX_REAL` (600 s), or whose Little's-law queue time at the pinned wait (clients / saturated rps) exceeds 10 s, are listed as excluded in `models.lock.json` before the run (FR-13) and are by-design limit ticket 0073.
- **FR-12** The profile spike MUST account for at least `T_PROFILE_COVER` of server-side request time per real-model route, and every stage at or above `T_STAGE_SHARE` MUST either be reduced by `T_FIX` or be declared model-bound by the mechanical rule `direct_forward_ms / engine_stage_ms >= T_MODEL_BOUND`, where `direct_forward_ms` is the same forward on the same file measured outside the engine with PyTorch/libtorch directly (median of 40 after 10 warm-up, same thread count).
- **FR-13** Thresholds frozen from a measurement MUST be written once to `evaluations/reports/<run date>-throughput-lane/frozen.json` (X8) together with their pre-registered absolute ceiling or floor from this plan, and a test MUST fail if a later run edits the file or if a frozen value breaches its ceiling. The frozen values are: the per-cell durations (ceiling `T_CELL_MAX` 120 s for w1..w6; beyond it the cell reports p95 and says so), `T_RAW_LAT` (ceiling 0.95), the graded-slowdown arm, and the excluded real-model cells.
- **FR-14** Every latency-ratio claim tighter than 1.25x MUST be preceded by an A/A gate (same arm against itself, median ratio and median p99 ratio within [`T_AA_LO`, `T_AA_HI`] = [0.97, 1.03] over at least 7 paired runs); outside the band the measurement is void and repeated, never waived; every p99 MUST rest on at least `T_SAMPLES` = 1,000 samples (cells are lengthened; otherwise p95 is used and labelled).
- **NFR-1** Every Rust source file at most 500 lines (CQ-02); every Python source file at most 500 lines; one test file per source file; each file this plan grows is at most 460 lines after Task 0 (X1).
- **NFR-2** Line coverage at least 99% on Rust 1.96.1; clippy `-D warnings` clean on 1.96.1 and 1.100.1; fmt clean.
- **NFR-3** Production logs info only; no content, file names or raw errors in logs or reports.
- **NFR-4** Default behaviour for every route and config key not named here MUST be unchanged (the ticket 0060 allocation budgets in `tests/support/alloc_budget.rs` stay unedited).

## Acceptance: hypotheses and proofs

Named thresholds (frozen when the plan is approved unless marked "first run"; "first run" values also carry a ceiling written now, X8). Names are prefixed or specific so they stay unique across plans (X7).

| Name | Value | Meaning |
|---|---|---|
| `T_RATIO_C` | 1.10 | compute-bound cells: median per-run ratio (engine rps over fastest rival rps), at least |
| `T_RATIO_C_RUN` | 1.05 | compute-bound cells: every per-run ratio, at least |
| `T_P99_C` | 1.00 | compute-bound cells: engine median p99 over rival median p99, at most |
| `T_RATIO_O` | 5.0 | overhead-bound cells: median per-run ratio, at least (demo models won 7.0x to 12.1x at c=1,2 in campaign 3, `results.json` verdicts) |
| `T_RATIO_O_RUN` | 4.0 | overhead-bound cells: every per-run ratio, at least |
| `T_P99_O` | 0.5 | overhead-bound cells: engine median p99 over rival median p99, at most |
| `T_LANE_RUNS` | 7 | paired runs per cell |
| `T_LANE_SPREAD` | 0.10 | engine rps (max - min) / median per cell, at most |
| `T_LANE_SPREAD_TAIL` | 0.15 | engine p99 spread at ResNet-18 c=2, at most (campaign 5 was 0.27) |
| `T_TAIL_RATIO` | 0.95 | H2: engine median p99 over rival median p99 at ResNet-18 c=2, at most |
| `T_SAMPLES` | 1000 | samples behind every p99 (otherwise p95, labelled) |
| `T_AA_LO`, `T_AA_HI` | 0.97, 1.03 | A/A gate band for the median ratio (rps and p99) of an arm against itself |
| `T_LANE_ZERO` | 0 | failed requests and shed requests per measured run |
| `T_LIMIT` | empty set | no cell is exempt from `T_LANE_ZERO` (FR-5); the lane pins `TORCH_INFERENCE_QUEUE_WAIT_MS=10000`, `INFERENCE_MAX_QUEUE_DEPTH=256` |
| `T_FLIP` | 1.10 | batching on over off, 32 clients, median of 7 paired runs, at least (flip rule) |
| `T_FLIP_RUN` | 1.03 | same, every single run, at least |
| `T_NOHARM` | 0.97 | batching ON over off at 8, 32, 128 clients, median of 7 paired runs, at least |
| `T_NOHARM_RUN` | 0.94 | same, every single run, at least (two A/A half-widths) |
| `T_BATCH_C1` | 1.05 | batching on over off, 1 client, p99, at most (7 paired runs, A/A gate) |
| `T_BATCH_PARITY` | 1e-5 | max relative score difference batched vs single |
| `T_ARM_P99` | 0.90 | H4: the chosen arm's p99 over baseline's, in each of 7 confirmation rounds, at most (at least 10% lower) |
| `T_RAW_ALLOC` | 4096 bytes | allocated by decode+validate of a 1,048,576-float raw tensor (4 MiB payload) |
| `T_RAW_LAT` | first run, formula `min(0.95, max(0.85, 1 - 0.75 x S))`, ceiling 0.95 | raw p50 over `repeated float` p50, 1,048,576 floats, 1 client, at most; S is the request-time share the Task 7 micro-benchmark shows the float decode and copy to take; frozen once |
| `T_XCHECK` | 0.03 | independent generator rps vs oha rps, relative difference of the median of 7, at most |
| `T_SLOW_GROSS` | 0.80 | the grossly slowed engine's ratio at ResNet-18 c=8, at most |
| `T_SLOW_GRADED` | 1.15 (+-0.03) | the graded slowed engine is 1.15x slower than the tuned engine, config-only; must be reported a loss |
| `T_STAGE_SHARE` | 0.10 | a stage at or above this share of server request time needs a fix or a model-bound proof |
| `T_FIX` | 0.70 | stage time after over before, at most |
| `T_PROFILE_COVER` | 0.95 | stage times over server request time, at least |
| `T_MODEL_BOUND` | 0.90 | direct forward over engine stage time, at least, to call a stage model-bound |
| `T_CELL_MAX` / `T_CELL_MAX_REAL` | 120 s / 600 s | ceilings for a frozen cell duration (w1..w6 / real models) |
| `T_LINE_COV` | 99% | line coverage |
| `T_BITS_EQUAL` | exact | bit equality of floats |

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | Every cell of w1..w6 at c = 1, 2, 8, 32, 128 (30 cells: w2 compute-bound, the five demo workloads overhead-bound) meets its class bar (FR-2) | final lane, 7 paired runs, after the A/A gate, cells lengthened to `T_SAMPLES` | `lane_verdict.won` per cell; per-run ratios, median ratio, median p99 ratio, spread table | in any of the 30 cells: median ratio < the class median bar, any run < the class run floor, median p99 ratio > the class p99 bar, or spread > `T_LANE_SPREAD` |
| H2 | The ResNet-18 c=2 p99 loss is closed | cell w2 c=2 only, 30 s cells (about 3,000 samples), 7 paired runs, A/A gate | engine median p99 / rival median p99; engine p99 spread | ratio > `T_TAIL_RATIO`, or spread > `T_LANE_SPREAD_TAIL`, or the A/A gate is out of band and not repeated into band |
| H3 | No failed and no shed engine request in any cell | `ok`, `errors`, `inference_shed_total` delta, 429 count per run, all cells of H1 and H12, with the pinned queue limit (FR-5) | all equal `T_LANE_ZERO` | any engine run in any cell has a non-2xx, a transport error or a shed request |
| H4 | The tail fix is a real effect, not noise | Task 6: ONE arm chosen by the selection rounds (5 interleaved rounds per arm at ResNet-18 c=2: baseline, adaptive threads, OMP, intra 1, intra 2) BEFORE confirmation; then 7 fresh paired rounds, arm vs baseline, A/A gate, at least `T_SAMPLES` samples per p99 | per-round p99 arm / baseline | the arm's per-round ratio exceeds `T_ARM_P99` in any of the 7 confirmation rounds, or the confirmation reused a selection round |
| H5 | Per model, the batching default is decided by the pre-registered flip rule, and the decision matches the evidence | Task 1 forward-per-image spike on the engine build (batch 1/2/4/8), then Task 5: each candidate model (w1 demo classifier, w2 ResNet-18) on/off at 32 clients, arm picked from a selection set, confirmed on 7 fresh paired runs, A/A gate | per model: median on/off ratio, minimum run ratio, A/A table; the shipped default | a default is flipped on for a model whose median ratio < `T_FLIP` or any run < `T_FLIP_RUN`, or a default stays off without the 7-run table and A/A gate on file. A model that stays off with the rule failing is a PASS of H5 (the recorded end state "default stays off for M, proven"). |
| H5b | Batching ON never hurts | 7 paired runs, A/A gate: (a) shipped default vs `TORCH_BATCH_MAX=1` for each model at 1, 8, 32, 128 clients; (b) a hint-less pass-through arm (ceiling 8, wait 2000 us, no hint on ResNet-18) vs ceiling 1 at the same concurrencies | rps ratio at 8/32/128; p99 ratio at 1 client | median rps ratio < `T_NOHARM`, any run < `T_NOHARM_RUN`, or p99 ratio at 1 client > `T_BATCH_C1` in either arm |
| H6 | Batched rows equal single rows | T-BATCH-D2 on real ResNet-18 weights | max relative score difference and label equality | difference > `T_BATCH_PARITY` or any label differs |
| H7 | Defaults flipped only where proven, and the shipped default config validates and boots | T-CFG-02, T-CFG-05, T-BATCH-D1 | a model without a hint has effective rows 1 and does not wait; the shipped default config passes `Config::validate` and the engine serves a classify request; with `batch_max > 1` the default `prepare_slots` is valid | any model gains batching without a H5 table proving the flip rule, or the shipped default fails to validate or start |
| H8 | Raw and float paths are bit-identical and the old field still works | T-RAW-01 (real traced affine model, 1,048,576 floats and small shapes) and T-RAW-02 (hand-encoded field 3 and field 4) | output floats `T_BITS_EQUAL`; both requests return 200 | any output float differs, or an old-field request is rejected |
| H9 | Raw decode allocates no payload | T-RAW-03 with `allocation_counter::measure` around decode+validate | bytes allocated <= `T_RAW_ALLOC` | more than `T_RAW_ALLOC` bytes allocated |
| H10 | Raw cuts request time by the pre-registered bar | Task 7: micro-benchmark first (sets S and `T_RAW_LAT`, frozen); then T-RAW-04 against a real engine, oha, 1 client, 1,048,576 floats, 7 interleaved paired runs, A/A gate (float vs float) | median p50 raw / p50 float | median ratio > frozen `T_RAW_LAT`, or the frozen value breaches its 0.95 ceiling or was computed from anything but the recorded S |
| H11 | The instrument can fail and shares no code with the subject | (a) T-LANE-05 independent `http.client` generator vs oha on ResNet-18 at c = 1, 2, 8, 32, median of 7; (b) T-LANE-10 A/A control, engine vs engine at ResNet-18 c = 2, 8, 32; (c) T-LANE-06 the grossly slowed engine (F1) and the graded slowed engine (F14) | (a) relative rps difference; (b) median ratio (rps and p99); (c) `won` and ratio | (a) any difference > `T_XCHECK`; (b) any ratio outside [`T_AA_LO`, `T_AA_HI`]; (c) the gross arm is `won` or its ratio > `T_SLOW_GROSS`, or the graded arm (`T_SLOW_GRADED`, 1.15x +-0.03 slower) is reported `won` |
| H12 | Real-model cells (w7, w8, w9 at 5 concurrencies, minus the cells listed as excluded before the run) meet the compute-bound bar | final real-model lane, 7 paired runs, cell duration `max(60 s, time for T_SAMPLES samples)`, A/A gate at c=8 per workload | same observables as H1 with the compute-bound class | any non-excluded cell misses the bar, any parity gate failure, a cell measured or omitted that the pre-registered list does not allow, or a cell excluded without its row in `models.lock.json` |
| H13 | The profile accounts for the request and the fixes pay | Task 9 profile + T-REAL-04 | stage sum / server time >= `T_PROFILE_COVER`; fixed stage after/before <= `T_FIX`; a model-bound stage satisfies `direct / engine >= T_MODEL_BOUND` | coverage < `T_PROFILE_COVER`, a stage >= `T_STAGE_SHARE` unaddressed, a fix with ratio > `T_FIX`, or a "model-bound" stage with `direct / engine < T_MODEL_BOUND` |
| H14 | Nothing else regressed | existing suites, ticket 0060 budgets, coverage, clippy both toolchains, CI | exit codes and gate outputs | any existing test fails, coverage < `T_LINE_COV`, or CI is red |

**Fault-injection matrix** (edit exactly one input, expect a named phase, status and exit code):

| F | Edit | Expected |
|---|---|---|
| F1 | engine started with `TORCH_INFERENCE_PERMITS=1 TORCH_INTRA_THREADS=1` (config only) at ResNet-18 c=8 | lane verdict `won=false`, ratio <= `T_SLOW_GROSS`, exit 1, phase `verdict` |
| F2 | `TORCH_BATCH_QUEUE=4` at c=32 with a hinted model and `TORCH_BATCH_MAX=8` | `inference_shed_total` delta > 0, run fails zero-shed, exit 1, phase `check_shed` |
| F3 | `generator_threads=1` at c=128 | `GeneratorSaturated`, round voided, exit 1 after 6 voids, phase `measure` |
| F4 | `data_le` length 4N - 1 | 400 `invalid_input` |
| F5 | host on battery (`allow_battery` false) | `HostBusy`, exit 2, phase `preflight` |
| F6 | batcher forward replaced by one that reverses row order (`Batcher::with_forward`) | T-BATCH-D2 fails: row k answers row n-1-k |
| F7 | an `oha` result with rps doubled fed to the cross-check | `crosscheck_mismatch`, cell voided, exit 1, phase `crosscheck` |
| F8 | the real-model sha256 in `models.lock.json` differs from the file | preflight refuses, exit 2, phase `preflight` |
| F9 | both `data` and `data_le` set | 400 `invalid_input` |
| F10 | `data_le` carrying a NaN (`0x7FC00000`) | 400 `invalid_input` |
| F11 | `data_le` length 4N with `shape` product N + 1 | 400 `invalid_input` |
| F12 | a rival returns a wrong label on one image (corpus edited in the rival only) | parity gate refuses that rival, exit 1, phase `parity` |
| F13 | a later run rewrites `frozen.json` | T-LANE-07 fails (hash mismatch), exit 1, phase `freeze` |
| F14 | the graded slowed arm (config-only, calibrated in Task 3 to 1.15x +-0.03 slower than the tuned engine at w2 c=2) | lane verdict `won=false`, exit 1, phase `verdict`; a lane that reports it `won` fails H11 |
| F15 | A/A gate with one arm started with `TORCH_INTRA_THREADS=1` | `lane_aa.in_band=false`, round voided, exit 1, phase `aa_gate` |
| F16 | `TORCH_BATCH_MAX=8 TORCH_PREPARE_SLOTS=0` | engine refuses to start (`Config::validate`), `invalid_config`, exit non-zero, phase `startup` |
| F17 | `TORCH_INFERENCE_QUEUE_WAIT_MS=15000` | engine refuses to start (`MAX_QUEUE_WAIT_MS` 10,000), phase `startup` |
| F18 | the lane asked to measure a real-model cell that `models.lock.json` lists as excluded, or to skip one it does not | `refused`, exit 2, phase `preflight` |

**Given/When/Then** (traced to requirement and test):

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| a quiet host on AC power, all contenders tuned, A/A gate in band | the lane runs ResNet-18 at 32 clients 7 times | median ratio >= 1.10, every run >= 1.05, median p99 <= rival; the report shows 7 values and the spread | FR-1, FR-2, FR-3, FR-14 | T-LANE-01 |
| a demo model (overhead-bound) | the lane runs it at any concurrency 7 times | median ratio >= 5.0, every run >= 4.0, median p99 <= 0.5 x rival | FR-2 | T-LANE-01 |
| the pinned lane config (wait 10000, depth 256, batch queue >= 256) | 128 clients post `/classify` for 12 s | zero 429 and zero errors; `inference_shed_total` delta 0 | FR-4, FR-5 | T-BATCH-D3, T-CFG-06 |
| a model with no `batch_max` hint | the engine starts with the shipped defaults | the batcher does not wait for it and its answers are unchanged | FR-6 | T-CFG-02, T-BATCH-D1 |
| the shipped default config | the engine starts | `Config::validate` passes and a classify request returns 200 | FR-6c | T-CFG-05 |
| a client sends `InferRequest` with `Tensor.data_le` | the engine runs the affine model | 200, `InferResponse` carries `data_le`, floats equal the `repeated float` request | FR-8 | T-RAW-01 |
| an old client sends `Tensor.data` (field 3) | the same model | 200 as before | FR-8, NFR-4 | T-RAW-02 |
| real STT, detect, TTS models and the same corpus bytes for every contender | the lane runs w7, w8, w9 | each contender's output equals the reference answer or the contender is refused | FR-11 | T-REAL-02 |
| an engine arm and an identical engine arm | the A/A gate runs 7 paired runs | median ratio and p99 ratio inside [0.97, 1.03], otherwise the block is void | FR-14 | T-LANE-08, T-LANE-10 |

## Execution contract: one shot, nothing left open

- **Preflight gate.** Everything needed from Evint is listed here. If any item is missing, `lane --preflight` prints the list and exits 2; nothing is built on a guess.
  1. AC power and a quiet host for the whole run (load1 <= 5 and CPU busy <= 40%, `hostgate.py` limits). Earlier campaigns were voided by other users' `bun` jobs (ticket 0067 log 2026-12-05); close them.
  2. Approval to use this laptop (Mac16,13) as the benchmark host, and a window of about 26 hours of host time across sessions (tuning, spikes and A/A gates about 8 hours, the w1..w6 lane about 6 hours, the real-model lane about 11 hours, repeats for voided rounds).
  3. Three real models as TorchScript in the engine's adapter contracts (`detect/mod.rs:2-8` rows `[1, N, 5 + K]`; `stt/mod.rs:2-6` CTC logits `[1, frames, vocab]`; `tts/mod.rs:127-141` token ids in, waveform out), each named with source, licence and permission to run locally and to publish only the sha256 and the licence id. Named candidates (licence ids to be confirmed by the owner against the upstream files at preflight; a mismatch with the lock file is a preflight stop): detector: torchvision `ssdlite320_mobilenet_v3_large` COCO weights wrapped to the row format (torchvision code BSD-3-Clause; COCO annotations CC-BY-4.0); speech recognizer: torchaudio `WAV2VEC2_ASR_BASE_960H` (fairseq wav2vec 2.0 base, MIT; torchaudio BSD-2-Clause; LibriSpeech CC-BY-4.0); synthesizer: torchaudio `TACOTRON2_WAVERNN_CHAR_LJSPEECH` wrapped as token ids in, waveform out (torchaudio BSD-2-Clause; LJ Speech public domain). Excluded on licence: AGPL detectors and non-commercial voices (for example CC-BY-NC MMS-TTS). The Task 8 export script produces the three files from these upstream weights.
  4. Disk for the models under `~/.cache/torviello/bench-models/` (not committed; `models.lock.json` in the repo carries name, sha256, licence, size).
  5. Approval of the wire change (field number 4 in `Tensor`) and of the default flips Tasks 5 and 6 are allowed to make (each only if its own proof holds).
  6. libtorch at `~/.cache/torviello/libtorch/torch` and a working `oha` (verified: 1.17.0).
  7. The by-design limit tickets exist before execution starts: `ticket 0073` (real-model cells excluded by the 1,000-sample rule or the 10 s queue-wait ceiling, which is a product decision) and `ticket 0074` (no engine-side core pinning on macOS, `unsafe_code = "forbid"`).
- No stub, TODO, skip, xfail, placeholder or "decide later". The Task 1, Task 5, Task 6, Task 7 (micro-benchmark), Task 8 and Task 9 spikes end in written answers (Q1..Qn) that fix later decisions inside rules written in this plan; a spike ends in a working, tested procedure. A spike that proves a goal impossible stops the run and the plan is NOT done; it never ends in a deferred item. No "next sprint": minors are finished in the same run.
- By-design limits are stated with a reason and a ticket (BLOCKED in reports): ticket 0073 (excluded real-model cells, FR-11) and ticket 0074 (no engine-side pinning). Nothing else is excluded.
- Thresholds that need a measurement are frozen ONCE from the first real run into `frozen.json` and never edited, and each carries its pre-registered ceiling above (X8): cell durations, `T_RAW_LAT`, the graded-slowdown arm, the excluded cells. The first run is judged against the ceiling.
- Done means proven: H1 to H14 hold on evidence (run ids in a proof log `evaluations/reports/<run date>-throughput-lane/proof.md`), fmt, clippy (1.96.1 and 1.100.1), enforcer, Python lint and tests, and every test binary pass. A hypothesis whose recorded end state is "default stays off for model M, proven" (H5) counts as held.
- Local limits: Rust builds and tests use `nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib cargo ... -j 2` from `torviello-engine/` with `export LIBTORCH=$HOME/.cache/torviello/libtorch/torch LIBTORCH_BYPASS_VERSION_CHECK=1`; never overlap Cargo commands (the harness already refuses a second cargo, `levers.py:_cargo_running`); a build has a 10-minute incremental and 20-minute clean wall-clock limit; check load before each Cargo run and stop and report on timeout or excessive load; never kill Docker, editor, Node or other user processes. Benchmark runs happen only on AC power, on a quiet host, never concurrently with Cargo.
- If it fails partway: stop at the failing task, leave the tree and host clean, report the failing proof with its log. The run stops and the plan is NOT done; a falsified H4 or H10 (or any other falsified H) is a failed hypothesis reported with its evidence, never an accepted completion; later independent tasks are not started without Evint's decision.
- Out of scope for the run: merge (needs Evint's go-ahead), any push without approval, production runs, later recurring runs. After any approved push, CI must be green (`gh pr checks`), fixed until green.

## Global Constraints

`-j 2`, `nice -n 10`, no overlapping Cargo; no mocks (real router, real traced models, real contenders; `Batcher::with_forward` is an existing fault-injection seam, not a fake service); Rust 1.96.1 coverage gate 99%; clippy `-D warnings` on 1.96.1 and 1.100.1; files at most 500 lines (at most 460 after Task 0 for files this plan grows); Python tooling already in the harness (no new shell scripts; infra automation is Python).

## Review Focus

1. That the per-cell verdict cannot pass on a lucky median: look at `lane.verdict` for the per-run floor and for any path that averages across runs or classes, and that the class of a cell is read from a table in the plan, not from the results.
2. That the A/A gate really voids a noisy block (F15) and cannot be waived by a flag.
3. That `frozen.json` cannot be widened later (hash, F13) and each frozen value is checked against its written ceiling.
4. That the lane's queue pins (wait 10000, depth 256) leave no cell able to shed, and that the shipped defaults of those keys are unchanged (NFR-4).
5. That `infer_raw` validates finiteness on bytes without allocating and cannot read past the buffer.
6. That the independent cross-check really shares no code with `loadgen.py`.
7. That every rival receives the same real model bytes and the same corpus bytes.
8. That a batching flip cannot happen without the 7-run table, and the shipped default config boots (T-CFG-05).

## Decisions (all settled)

- Verdict rule: two pre-registered classes over 7 paired runs (FR-2). Compute-bound: median ratio >= 1.10, every run >= 1.05, median p99 <= rival's. Overhead-bound: median ratio >= 5.0, every run >= 4.0, median p99 <= 0.5 x rival's. Replaces the flat 1.20x on every run of 3 runs. Evidence: 1.20x was unreachable on compute cells (ResNet-18 observed 1.107 / 0.933 / 1.204 / 1.225; ticket 0067 log 2026-12-05 "at c=2 compute is the shared ceiling") and meaningless on demo cells (7.0x to 12.1x in `reports/2026-12-05-competitive-cpu/results.json`). Neither class is looser than what the evidence shows is reachable.
- Replaced numbers and why (one line each): The old batching-gain bar 1.50 -> flip rule `T_FLIP` 1.10 median / `T_FLIP_RUN` 1.03 every run, because ticket 0065 log 2026-12-07 Q3 measured per-image forward 11.08 ms (b1), 12.16 (b8), 42.58 (b16) and "S3 NOT REACHABLE on this CPU", so 1.50 on CPU can never hold; the GPU-class gain belongs to plan 5. Runs 3 -> 7 everywhere, because 3 runs cannot support a tail claim. `T_XCHECK` 0.08 -> 0.03, because a 3% gate is the measurement noise floor the A/A band uses. Spread of the tail 0.15 is kept but now with 30 s cells, 7 runs and the A/A gate. H4 5-of-5 rounds -> 7-of-7 on fresh rounds with at least 10% lower p99, because 5 rounds with a selection among 4 arms picks noise.
- Queue wait is pinned in the lane at 10000 ms, not the reviewer's 15000: `Config::validate` rejects `inference_queue_wait_ms > MAX_QUEUE_WAIT_MS` (10,000, `config.rs:22` and the check at line 373 at commit f32e9cd8 lineage), so 15000 cannot start (F17). The criterion stays at least as tight: the set `T_LIMIT` is empty and every cell must show zero 429 and zero non-2xx. The waiter cap `INFERENCE_MAX_QUEUE_DEPTH` (default 32, `config.rs:201-203`; `pool.rs` fn `from_config` passes it as `max_waiters`) is pinned to 256, otherwise 128 clients shed regardless of the wait. Shipped defaults of both keys are unchanged (default wait 0 sheds immediately, `pool.rs` fn `admit_wait`), so production behaviour is unchanged (NFR-4).
- "Fastest rival" = the rival with the highest median rps over the 7 runs, fixed per cell; each run compares against that rival's value in the same run.
- A rival that errors at c=128 is `rival_failed`; its ok-only throughput is compared.
- Batching default: a global ceiling `inference_batch_max` plus a per-model registry hint `batch_max` (default 1, validated against the model's device row ceiling: CPU 64 = existing `MAX_BATCH_ROWS`, `config.rs:24`; CUDA 256 is added by plan 5); the effective value is the minimum. A model gets a hint, and the ceiling and `inference_batch_wait_us`/`inference_batch_queue` leave their current values, only if the flip rule (FR-6a) holds for that model; if it holds for none, no default changes and that is the recorded end state. When the ceiling default is raised, the default queue is at least 256 and `inference_prepare_slots` gets a valid default chosen by Task 5 Q5 (at least 1, at most `4 x permits`, the check at `config.rs` fn `validate`).
- A hint-less model while the ceiling is above 1: it passes through with effective rows 1 and waits for nobody (FR-6).
- `inference_adaptive_threads` default flips to true only if Task 6 confirms H4 for that arm AND no existing cell regresses by more than 3% (median of 7, O6 of ticket 0065); otherwise it stays off and the lane arm uses it per cell as configuration.
- `OMP_WAIT_POLICY=ACTIVE` is a harness arm for every torch contender or none (fairness); it is never set by the engine process itself (no `unsafe` env mutation).
- Core pinning: engine-side pinning is not built (ticket 0074); a harness cpuset applies equally to all contenders on the Linux container lane only.
- Raw field: `bytes data_le = 4` in `Tensor`; response mirrors the request; both fields set is 400.
- Cross-check generator: stdlib threads and `http.client`, ResNet-18 only (about 100 rps, within what Python threads can drive); demo models are excluded because the Python generator would be the bottleneck.
- The deliberately slowed builds are config-only: gross (`permits=1`, `intra=1`) and graded (a grid over `TORCH_INFERENCE_PERMITS` and `TORCH_INTRA_THREADS` calibrated in Task 3 to 1.15x +-0.03 slower than the tuned engine at w2 c=2; if the tuned engine's median ratio there exceeds 1.265 the target slowdown is `ratio / 1.05` so the graded arm lands at 1.05x of the rival, below the 1.10 bar); no slow code path is ever committed. If no grid point lands inside the tolerance the instrument cannot be calibrated and H11 is falsified.
- `T_RAW_LAT`: 0.85 is kept only if the Task 7 micro-benchmark supports it; otherwise the bar comes from the formula in the table (never above 0.95, written now), frozen once.
- "Model-bound" is mechanical (FR-12): `direct_forward_ms / engine_stage_ms >= 0.90`. The reviewer's wording "stage time >= 0.90 x the direct forward" is satisfied by any slow stage and so proves nothing; the ratio is taken the other way so an engine stage more than about 11% slower than the direct forward must be fixed.
- The TTS decode loop: the engine runs one forward and then `resample` and `to_pcm16` (`tts/mod.rs:127-147`); any autoregressive loop is inside the model, so engine fixes are limited to those two functions and the stream chunking.

### Cross-plan decisions (X1..X10)

- **X1** Execution order is P1 -> P2 -> P3 -> P4 -> P5; this plan is first and is written against the tree at commit f32e9cd8 lineage. Task 0 is "make room": re-measure the files this plan grows with `wc -l` (`config.rs` 493, `runtime.rs` 496, `runtime/batch.rs` 384, `api/tensor/mod.rs` 220, `observability.rs` 371) and extract until each is at most 460 lines before adding code. Code citations name the symbol first and give the line as "(line N at commit f32e9cd8 lineage, re-locate by symbol)".
- **X2** `config.rs` keeps the struct and `validate`; this plan's keys live in `config/perf.rs` only. No plan edits another plan's config file.
- **X3** Admission has one owner (plan 2) and one order: global rate limit -> authentication -> tenant rate quota -> tenant concurrency permit -> priority-class shed -> per-model admission (one pool, its queue and permits are one stage) -> device permit (CUDA only) -> the model's batcher -> forward. This plan adds no admission stage; the batcher is stage 8 and the lane pins only existing keys (`inference_queue_wait_ms`, `max_queue_depth`) of stage 6.
- **X4** This plan keeps the existing single `Batcher` and adds the per-model registry hint `batch_max`, validated against the model's device ceiling (CPU 64, CUDA 256 added by plan 5). Plan 2 makes the batcher per loaded model; plan 5 places each model's batcher on that model's GPU behind the device permit and creates no per-GPU batcher.
- **X5** `Config::validate` rejects `inference_batch_max > 1` with `inference_prepare_slots == 0`. Therefore any batching flip here also sets a valid `inference_prepare_slots` default and T-CFG-05 proves the shipped default config validates and the engine starts. Plan 2 makes prepare slots per model and runs its isolation proof with the defaults this plan leaves.
- **X6** Readiness is one table owned by plan 2. This plan adds no readiness row.
- **X7** Threshold names are unique across plans: generic names here are prefixed (`T_LANE_RUNS`, `T_LANE_SPREAD`, `T_LANE_ZERO`, `T_LINE_COV`, `T_BITS_EQUAL`, `T_SLOW_GROSS`); plan 2's `T_COLD` and plan 4's `T_COLD_K8S` are not used here.
- **X8** Every threshold frozen from the first real run carries an absolute ceiling written in this plan now (cell durations 120 s / 600 s, `T_RAW_LAT` 0.95) and the first run is judged against it; no `k x worst observed` formula is used.
- **X9** Every latency-ratio criterion tighter than 1.25x has an A/A gate first (ratio within [0.97, 1.03], otherwise the block is void and repeated, never waived), at least 7 paired runs, and at least 1,000 samples behind every p99 (cells lengthened, otherwise p95 and labelled): H1, H2, H4, H5, H5b, H10, H11, H12 (FR-14).
- **X10** Nothing is left for the owner to open: the two by-design limits carry `ticket 0073` and `ticket 0074` in the preflight.

## File Structure

| Source | Test |
|---|---|
| `services/engine/src/config/perf.rs` (new: batch, thread, permit keys moved out of `config.rs`, plus the prepare-slot default rule) | `services/engine/src/config/perf_tests.rs` (T-CFG-01..06) |
| `services/engine/src/runtime/types.rs` (new: task and format constants, `ImageSpec`, `TensorInput`, `TensorOutput` moved out of `runtime.rs`, re-exported so no caller changes) | `services/engine/src/runtime/types_tests.rs` (T-RUNTIME-01 characterization) |
| `services/engine/src/runtime/batch.rs` (per-model cap, pass-through for effective rows 1, `batch_wait`) | `services/engine/src/runtime/batch_tests.rs` (T-BATCH-D1..D3 added) |
| `services/engine/src/model.rs` + `config/model-registry.toml` (`batch_max` hint) | `services/engine/tests/contract/test_model_lifecycle.rs` (T-CFG-02) |
| `services/engine/src/observability.rs` (`batch_wait`, `tensor_payload`) | `services/engine/tests/contract/test_metrics.rs` (T-OBS-01, T-OBS-02) |
| `contracts/proto/torviello/v1/inference.proto` | `services/engine/tests/contract/test_protobuf.rs` (T-RAW-02) |
| `services/engine/src/api/tensor/mod.rs` and `src/api/tensor/raw.rs` (new, raw decode and validate) | `services/engine/tests/contract/test_tensor.rs` (T-RAW-01, T-RAW-04, F4, F9..F11) and `tests/unit/raw_alloc.rs` (T-RAW-03) |
| `services/engine/src/runtime.rs` (`infer_raw` on `trait Runtime`) and `runtime/torchscript.rs` | `services/engine/src/runtime/torchscript_tests.rs` (T-RAW-05) |
| `services/engine/src/audio.rs` (only if Task 9 says so) | `services/engine/tests/unit/audio_perf.rs` (T-REAL-04) |
| `benchmarks/benchlib/lane.py` | `benchmarks/tests/test_lane.py` (T-LANE-01..04, 07..09, 11, 12) |
| `benchmarks/benchlib/crosscheck.py` | `benchmarks/tests/test_crosscheck.py` (T-LANE-05, 06, 10) |
| `benchmarks/benchlib/real_models.py` (lock file, sha256, parity corpus, excluded cells) and `benchmarks/models/export_real.py` (exports the three named candidates) | `benchmarks/tests/test_real_models.py` (T-REAL-01..03, 05) |
| `benchmarks/models.lock.json` (data) | checked by `test_real_models.py` |

A guard test (`tests/unit/test_security.rs` style already exists in the repo for tree rules; the enforcer's one-test-per-source rule covers the 1:1 mapping) fails if a new source file has no test file.

## Tasks

### Task 0: Make room, then move the performance keys out of `config.rs` (characterization first)
- **Tests:** `src/config/perf_tests.rs` T-CFG-01 `perf_keys_parse_exactly_as_before`: every key (`inference_permits`, `inference_queue_wait_ms`, `inference_prepare_slots`, `inference_batch_max`, `inference_batch_wait_us`, `inference_batch_queue`, `inference_intra_threads`, `inference_adaptive_threads`) from env and from file, defaults 1 (permits default is `default_permits`; the T-CFG-01 table records the real value), 0, 0, 1, 0, `max * permits`, 0, false. `src/runtime/types_tests.rs` T-RUNTIME-01 `moved_runtime_types_keep_their_public_paths`: `crate::runtime::{TensorInput, TensorOutput, ImageSpec, TASK_CLASSIFICATION, ...}` still resolve and the constants keep their values.
- **Creates:** `src/config/perf.rs`, `src/runtime/types.rs`. **Modifies:** `src/config.rs` (493 lines, must shrink), `src/runtime.rs` (496 lines, must shrink), `tests/contract/test_config_schema.rs` only if the schema changes (it must not).
- **Interfaces:** `pub struct PerfConfig { pub permits: usize, pub queue_wait_ms: u64, pub prepare_slots: usize, pub batch_max: usize, pub batch_wait_us: u64, pub batch_queue: usize, pub intra_threads: usize, pub adaptive_threads: bool }`; `pub fn load(file: &FilePerf) -> AppResult<PerfConfig>`. `Config` keeps its public field names (no caller changes). `runtime.rs` re-exports the moved items with `pub use types::*`-style explicit names.
- [ ] Re-measure with `wc -l` every file this plan grows: `config.rs`, `runtime.rs`, `runtime/batch.rs`, `api/tensor/mod.rs`, `observability.rs`; write the numbers to `proof.md`.
- [ ] Write T-CFG-01 and T-RUNTIME-01 against the current code (they pass today: this is the characterization) and run them, expect PASS.
- [ ] Move the config code to `config/perf.rs` and the type block to `runtime/types.rs` (if the types alone do not reach 460 lines, also move the `Slot`/`SlotInner` block); re-run both and the existing `engine_config` tests, expect PASS; `wc -l src/config.rs src/runtime.rs` both at most 460.
- [ ] Commit `refactor(engine): move the performance settings and runtime types out of the two largest files`.
- **Acceptance:** H14 (no behaviour change), NFR-1, X1.

### Task 1: Batch-forward spike on the engine build (no code)
- **Tests:** none (answers go to `proof.md`; the numbers are reused as the Task 5 pre-registered candidates).
- **Creates:** none. **Modifies:** none.
- [ ] On the engine build (not python torch) with the ResNet-18 channels_last asset and the demo classifier: start the engine with `TORCH_BATCH_MAX=b TORCH_BATCH_WAIT_US=5000 TORCH_PREPARE_SLOTS=2 TORCH_INFERENCE_PERMITS=2` for b in {1, 2, 4, 8} (a valid config, F16), drive exactly b closed-loop clients, require `batch_size` mean within 0.1 of b, record the forward stage time per image (median of 40 after 10 warm-up, host load below 5).
- [ ] Write answers: Q1 per-image forward at b = 1/2/4/8 for ResNet-18; Q2 the same for the demo classifier; Q3 the per-image gain `t(1) / t(b)` per b (ticket 0065 python-torch indication: 11.08, 10.55, 11.33, 12.16 ms, i.e. no gain); Q4 the candidate list for the Task 5 sweep: only b with Q3 >= 1.0 enter the sweep; if none does, Task 5 runs only the confirmation arms b in {2, 4, 8} at 32 clients to evidence "stays off". The 1.5x-class gain is expected on GPU and owned by plan 5; it is not a goal here.
- **Acceptance:** input to H5.

### Task 2: The concurrency lane, the class verdict and the A/A gate (test-first)
- **Tests:** `benchmarks/tests/test_lane.py` T-LANE-01..04, 08, 09, 11, 12 (T-LANE-11 is the F3 saturation drill, T-LANE-12 the F5 battery refusal; both belong to this task because `lane.py` owns the void and preflight paths they exercise).
- **Creates:** `benchlib/lane.py`. **Modifies:** `benchlib/compete.py` (one `lane` subparser line), `benchlib/loadgen.py` only to scale `generator_threads` with clients (1 for c <= 2, 2 for c = 8, 4 for c >= 32); `benchlib/hostgate.py` unchanged.
- **Interfaces:**
  - `LANE_CONCURRENCIES = (1, 2, 8, 32, 128)`; `LANE_RUNS = 7`; `CELL_CLASS: Mapping[str, str]` (`w2`, `w7`, `w8`, `w9` -> `compute`; `w1`, `w3`, `w4`, `w5`, `w6` -> `overhead`; a literal table, never derived from results).
  - `@dataclass(frozen=True) class CellVerdict: cls: str; ratio_median: float; ratio_min: float; p99_ratio_median: float; engine_spread: float; won: bool; fastest_rival: str; rival_failed: bool`.
  - `def lane_verdict(cls: str, engine: Sequence[RunCell], rivals: Mapping[str, Sequence[RunCell]]) -> CellVerdict` (FR-2; raises `ValueError` unless every series has exactly `T_LANE_RUNS` entries or `cls` is unknown).
  - `def zero_check(cell: RunCell, shed_delta: int) -> list[str]` (FR-4, names every violation, no exemption).
  - `def aa_gate(a: Sequence[RunCell], b: Sequence[RunCell]) -> AaResult` (FR-14: 7 paired runs, median rps ratio and median p99 ratio within [0.97, 1.03]; `in_band`).
  - `def cell_seconds(rival_rps: Sequence[float], cap: int) -> tuple[int, bool]` (at least 12 s, enough for `T_SAMPLES` samples of the slowest contender; the bool is True when the cap forces p95).
  - `def cmd_lane(args: argparse.Namespace) -> None`; the lane sets the engine arm environment from FR-5.
- [ ] Add T-LANE-01..04, 08, 09, 11, 12 (Part 2) -> run `python -m pytest tests/test_lane.py` -> expect FAIL (module missing).
- [ ] Implement `lane.py` -> expect PASS.
- [ ] `ruff`, `pyright`/the repo's Python checks, `wc -l benchlib/lane.py` at most 500; commit `feat(bench): add the 1/2/8/32/128 client lane with class verdicts and an A/A gate`.
- **Acceptance:** H1 (rule), H3 (check), F2, F3 (T-LANE-11), F5 (T-LANE-12), F15.

### Task 3: The independent cross-check, the A/A control and the slowed-build proofs (test-first)
- **Tests:** `benchmarks/tests/test_crosscheck.py` T-LANE-05, T-LANE-06, T-LANE-10; `test_lane.py` T-LANE-07.
- **Creates:** `benchlib/crosscheck.py` (stdlib `http.client` plus `threading`, imports nothing from `loadgen`). **Modifies:** `lane.py` (calls the cross-check at ResNet-18 c = 1, 2, 8, 32; writes and hash-checks `frozen.json`; calibrates and records the graded arm).
- **Interfaces:** `def independent_rps(url: str, body: bytes, content_type: str, clients: int, seconds: int) -> float`; `def agree(oha_rps: float, other_rps: float, limit: float = T_XCHECK) -> bool`; `def calibrate_graded(tuned: Sequence[RunCell], grid: Sequence[ArmConfig]) -> ArmConfig` (picks the config whose measured slowdown is `max(1.15, r_tuned / 1.05)` +-0.03, raises if none).
- [ ] Tests -> FAIL -> implement -> PASS (T-LANE-05 drives a real engine, median of 7; T-LANE-06 starts the engine with `TORCH_INFERENCE_PERMITS=1 TORCH_INTRA_THREADS=1` and requires `won=false` and ratio <= `T_SLOW_GROSS`, then the graded arm and requires `won=false`; T-LANE-10 runs engine against engine at ResNet-18 c = 2, 8, 32 and requires the ratios in [0.97, 1.03]).
- [ ] Commit `feat(bench): cross-check the load generator and prove the lane can fail by 15 percent`.
- **Acceptance:** H11, F1, F7, F13, F14.

### Task 4: Baseline run and the frozen cell durations
- **Creates:** `evaluations/reports/<run date>-throughput-lane-baseline/` (state, results, `frozen.json`, `proof.md`).
- [ ] Preflight (`lane --preflight`), tune all contenders (existing median-of-3 tuning, `tuning.py`), run the lane for w1..w6 with the pinned FR-5 config, 3 runs (informational, no verdict), no engine changes.
- [ ] Write `frozen.json`: per-cell durations from `cell_seconds` (ceiling `T_CELL_MAX` 120 s; the cells that hit the ceiling are marked p95); a hash of the file goes into `proof.md`. There is no `T_LIMIT` to freeze (it is the empty set); the file is never edited.
- [ ] Write the baseline margin table (every cell: class, ratio median and min, p99 ratio, spread, shed count) and the list of cells below their class bar: it chooses where Tasks 5 and 6 spend effort. Any shed in this run means the FR-5 pins are wrong and the run stops with the plan NOT done.
- [ ] Commit `docs(bench): record the concurrency baseline and freeze the cell durations`.
- **Acceptance:** FR-5, FR-13, input to H1.

### Task 5: Batching decision per model (test-first)
- **Tests:** `runtime/batch_tests.rs` T-BATCH-D1..D3, `config/perf_tests.rs` T-CFG-02, T-CFG-03, T-CFG-05, T-CFG-06, `test_metrics.rs` T-OBS-01.
- **Creates:** none. **Modifies:** `runtime/batch.rs` (per-row cap: `select(rows, max)` uses `min(max, row.guard.batch_hint())`; a row with effective rows 1 is forwarded without waiting; `batch_wait` metric), `model.rs` and `config/model-registry.toml` (`batch_max` hint, validated 1 to the device row ceiling: CPU 64; whether the registry rejects unknown fields is checked in step 1), `observability.rs` (`batch_wait`), `config/perf.rs` (default queue `max(batch_max * permits, 256)` when `batch_max > 1`; default `prepare_slots` valid whenever `batch_max > 1`), `benchlib/levers.py` (lane arms `engine-batch` with the decided values).
- **Interfaces:** `ModelGuard::batch_hint(&self) -> usize` (1 when absent); `pub fn batch_wait(seconds: f64)` in `observability`; `pub fn device_row_ceiling(device: &Device) -> usize` (64 for CPU; plan 5 adds CUDA 256).
- [ ] Write T-BATCH-D1, D2 (plus the reversed-row mutation F6), D3, T-CFG-02, T-CFG-03, T-CFG-05, T-CFG-06, T-OBS-01 -> run, expect FAIL -> implement the plumbing (hint, pass-through, queue default, prepare-slot default rule) -> expect PASS. These tests use a registry fixture that sets a hint explicitly, so they do not depend on the flip outcome.
- [ ] Sweep (the lane, same tuned permits and threads, only batch config differs): per candidate model (w1 demo classifier, w2 ResNet-18) the arms from Task 1 Q4 over `batch_wait_us` in {0, 500, 2000, 5000}, c in {1, 8, 32, 128}, 3 selection runs each, one arm per model pre-registered by the best 32-client median. Q1 the chosen arm per model; Q2 smallest queue with zero sheds at c=128; Q3 the smallest `prepare_slots` in {permits, 2 x permits, 4 x permits} within 2% of the best throughput (the default `prepare_slots` rule); Q4 the A/A table (off vs off, 7 runs).
- [ ] Decide per model by the flip rule on 7 fresh paired runs (not the selection runs), A/A gate first: on/off at 32 clients, median >= `T_FLIP`, every run >= `T_FLIP_RUN` -> FLIP (hint set, ceiling and wait from Q1, default queue and prepare slots from Q2/Q3); otherwise STAY OFF: write the 7-run table, the A/A table and the Task 1 forward numbers to `proof.md`, flip nothing, edit no threshold. Both outcomes are valid end states of H5.
- [ ] H5b on the shipped result: arm (a) shipped default vs `TORCH_BATCH_MAX=1` and arm (b) hint-less pass-through (ceiling 8, wait 2000 us, no hint) vs ceiling 1, at 1/8/32/128 clients, 7 paired runs, A/A gate. Any miss of `T_NOHARM`, `T_NOHARM_RUN` or `T_BATCH_C1` falsifies H5b and the plan is NOT done.
- [ ] Commit `feat(engine): decide batching per model, on only where the flip rule proves it` (the body states each model's outcome and the median ratio).
- **Acceptance:** H5, H5b, H6, H7, H3 (at c=128), F2, F6, F16, F17.

### Task 6: Close the ResNet-18 c=2 p99 loss (test-first where code changes)
- **Tests:** `config/perf_tests.rs` T-CFG-04 (default of `adaptive_threads` matches the confirmed arm), lane arm tests in `test_lane.py`.
- **Modifies:** `config/perf.rs` default for `adaptive_threads` only if its arm is confirmed; `benchlib/levers.py` arms `engine-adaptive`, `engine-omp`, `engine-intra{1,2}` already exist or are added (the OMP arm is `levers.py:62`).
- [ ] Selection (5 interleaved rounds per arm on a quiet host, same asset for every contender, cells of at least `T_SAMPLES` samples): Q1 baseline p99 and spread; Q2 adaptive threads (ticket 0067 says it was used in the focused run, flag default off); Q3 `OMP_WAIT_POLICY=ACTIVE` (spike 2026-12-07 read 1.13x, inconclusive under load; ticket 0065 log 2026-12-05 saw no gain from KMP_BLOCKTIME and PASSIVE); Q4 intra threads 1 versus 2 and the pinning question (the macOS API surface is verified by reading Apple's `thread_policy_set` docs before concluding; an unverified claim is reported as unverified, never assumed). The arm with the lowest median p99 is the ONE pre-registered arm and is written to `proof.md` before the next step.
- [ ] Confirmation on 7 fresh paired rounds (never reusing a selection round), A/A gate first: the arm's p99 over baseline's must be at most `T_ARM_P99` in each of the 7 rounds, and the engine p99 spread at most `T_LANE_SPREAD_TAIL`. If it is not, H4 is falsified, no default changes, the run stops and the plan is NOT done; the four answers and the confirmation log go to `proof.md`.
- [ ] If the confirmed arm is `adaptive_threads`: write T-CFG-04 (FAIL), flip the default (PASS), then require no cell below 0.97x of its Task 4 baseline (O6, median of 7) on a full lane rerun; if any is, keep the flag off, the lane uses it per cell, and the report says so. If the confirmed arm is another, it is applied as lane configuration and the engine default is unchanged.
- [ ] Commit `perf(engine): fix the ResNet-18 two-client p99 tail`.
- **Acceptance:** H2, H4, H1 at the w2 cells.

### Task 7: Raw little-endian tensor field (micro-benchmark first, then test-first)
- **Tests:** `test_tensor.rs` T-RAW-01 and F4, F9..F11; `test_protobuf.rs` T-RAW-02; `tests/unit/raw_alloc.rs` T-RAW-03; `test_metrics.rs` T-OBS-02; `torchscript_tests.rs` T-RAW-05; `tests/contract/test_tensor.rs` T-RAW-04 (latency, real engine, oha); `test_lane.py` T-LANE-07 (frozen `T_RAW_LAT`).
- **Creates:** `src/api/tensor/raw.rs`. **Modifies:** `inference.proto` (`bytes data_le = 4;`), `api/tensor/mod.rs` (a `TensorPayload` enum `Floats(Vec<f32>)` or `Raw(Bytes)`; JSON keeps `Floats`), `runtime.rs` (one trait method, room made in Task 0), `runtime/torchscript.rs`, `observability.rs`, OpenAPI and `contracts.py generate/check`, ENG-021 text, the API inventory "Wire encodings" bullet, the contracts README.
- **Interfaces:**
  - `pub fn validate_raw(shape: &[i64], bytes: &[u8]) -> AppResult<usize>` (length multiple of 4, equals the element count, every 4-byte group a finite `f32::from_le_bytes`, no allocation).
  - `fn infer_raw(&self, bytes: &[u8], shape: &[i64]) -> AppResult<TensorOutput>` default in `trait Runtime`: converts with `f32::from_le_bytes` and calls `infer`; `TorchScriptRuntime` overrides under `#[cfg(target_endian = "little")]` with `Tensor::from_data_size(bytes, shape, Kind::Float)` (one copy, no `unsafe`).
  - `pub fn tensor_payload(encoding: &'static str)` in `observability`.
- [ ] Micro-benchmark (before any implementation, throwaway timer harness using the existing float path and a local `from_data_size` call, median of 200, 1,048,576 floats): record the time of float decode plus `from_slice` and of the bytes-only path, and the float-path request p50 through oha at 1 client (7 runs). S = (float path - bytes path) / float request p50. Compute `T_RAW_LAT = min(0.95, max(0.85, 1 - 0.75 x S))`, write S and the result to `frozen.json` once (ceiling 0.95; the file is checked by T-LANE-07).
- [ ] Add every test above -> run `nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib cargo test -j 2 -p torviello-engine --all-features` for those binaries -> expect FAIL.
- [ ] Implement; re-run -> expect PASS. T-RAW-03 asserts `measure(|| validate_raw(...)).bytes_total <= T_RAW_ALLOC` for a 4 MiB payload and, in the same test, that the float path allocates at least 4 MiB (so the counter can fail).
- [ ] T-RAW-04: A/A gate (float against float), then 7 interleaved paired runs (float, raw) at 1 client, 1,048,576 floats (a cell of at least `T_SAMPLES` samples); the median p50 ratio must be at most the frozen `T_RAW_LAT`. If it is not, H10 is falsified and the plan is NOT done; the bar is not lowered.
- [ ] `contracts.py generate` and `check`, enforcer, fmt, clippy on 1.96.1 and 1.100.1; commit `feat(engine): accept raw little-endian tensor bytes on the protobuf wire`.
- **Acceptance:** H8, H9, H10, H14, F4, F9, F10, F11, F13.

### Task 8: Real-model lanes w7, w8, w9
- **Tests:** `benchmarks/tests/test_real_models.py` T-REAL-01..03, 05.
- **Creates:** `benchlib/real_models.py`, `benchmarks/models/export_real.py`, `benchmarks/models.lock.json`. **Modifies:** `benchlib/workloads.py` (three workloads with ids `w7-detect-real`, `w8-stt-real`, `w9-tts-real`; the file is 2.1K, well within limits), `contenders/_shared/pipelines/registry.py` (model ids, read from the lock file), `config/model-registry.toml` (three entries with the licence ids confirmed at preflight).
- **Interfaces:** `def verify_lock(path: Path) -> list[str]` (sha256 per file, F8); `def reference_answer(workload: Workload) -> bytes` (the checked-in expected answer produced once by the reference runtime and stored in `benchmarks/fixtures/`, so the gate shares no code with the engine); `def excluded_cells(lock: Mapping) -> frozenset[tuple[str, int]]` and `def check_cell_plan(lock: Mapping, planned: Sequence[tuple[str, int]]) -> list[str]` (names any excluded cell planned or any non-excluded cell omitted, F18).
- [ ] Run `export_real.py` for the three named candidates; record sha256, size and licence ids in the lock file.
- [ ] Single-client spike (before the lane): per real model, single-client latency and saturated rps (the engine, 20 requests after 5 warm-up); write the exclusion list into `models.lock.json` BEFORE the lane: a cell is excluded if the slowest contender cannot produce `T_SAMPLES` samples in `T_CELL_MAX_REAL` (600 s), or clients / saturated rps exceeds 10 s (the pinned queue wait); each row names the cell and the reason, and is by-design limit ticket 0073. Cell duration for all others: `max(60 s, time for T_SAMPLES samples)`, ceiling 600 s, frozen.
- [ ] Tests -> FAIL -> implement -> PASS. T-REAL-02 runs every contender on the corpus request and refuses any whose output differs (F12).
- [ ] Run the lane for w7, w8, w9 at the five concurrencies minus the excluded cells, 3 runs, to record the baseline margins (informational); the final 7-run lane is Task 10.
- [ ] Commit `feat(bench): benchmark real detection and speech models`.
- **Acceptance:** FR-11, F8, F12, F18, input to H12 and H13.

### Task 9: Profile spike on real models and the fix list
- **Tests:** `tests/unit/audio_perf.rs` T-REAL-04 (the existing reference-vs-new bit-exact comparison against `tests/support/reference_audio.rs`, extended for `ctc_greedy` and for any changed `resample`).
- **Modifies (only the functions the spike names):** `src/audio.rs` (`resample`, `ctc_greedy`, `to_pcm16`), `src/api/tts/mod.rs` (stream chunking), `src/api/detect/mod.rs` (decode and NMS), `src/api/stt/mod.rs`.
- [ ] Profile each real-model route at c=1 and c=8 with the macOS `sample` tool (ticket 0065 O1 method) and the existing stage timers; measure the direct forward of each model with PyTorch on the same file and thread count (median of 40 after 10 warm-up); write the stage table (stage, share of server time, direct forward ms, `direct / engine`) to `proof.md`. Answers: Q1 the stage shares and their sum against `T_PROFILE_COVER`; Q2 which stages are at or above `T_STAGE_SHARE`; Q3 for each such stage, model-bound (`direct / engine >= T_MODEL_BOUND`) or engine-bound (below it); Q4 the fix per engine-bound stage chosen from this closed list: (a) `resample`: hoist `ratio` arithmetic out of the per-sample loop and compute the interpolation in f32 where the reference test proves bit equality or a stated tolerance; (b) `ctc_greedy`: precompute a per-label class table (blank, space, skip, text) once per model so the per-frame loop does no string comparison; (c) `to_pcm16` and `stream_chunks`: avoid the second buffer; (d) detect decode: reuse the per-request normalize buffer. A stage not on this list is added to the plan only by Evint's decision and is reported as BLOCKED.
- [ ] For each chosen fix: add the bit-exact test against `reference_audio.rs` (FAIL on the mutated implementation), implement (PASS), measure the stage with an `allocation_counter`/timer harness: after/before must be at most `T_FIX`. A stage declared model-bound carries its profile and the `direct / engine` ratio in `proof.md`.
- [ ] Commit per fix: `perf(engine): <function> ...` with the measured ratio in the body.
- **Acceptance:** H13, H12 (input), FR-12.

### Task 10: The final campaign, proof log and gates
- [ ] Preflight; A/A gates; full lane over w1..w6 (30 cells, 7 runs) and the real-model lane (the non-excluded cells of w7..w9, 7 runs), all engine changes in; report to `evaluations/reports/<run date>-throughput-lane/` with the verdict table, per-run values, spreads, A/A table, cross-check, gross and graded slowed-build results, and the proof log naming every run id.
- [ ] H1, H2, H3, H11, H12 evaluated from the report by `lane.py report` (exit 1 if any fails). A failing cell is a FAILED hypothesis: the report shows its profile and its evidence, no threshold is edited, no cell is reclassified or dropped, and the plan is NOT done.
- [ ] Gates: fmt, clippy `-D warnings` on 1.96.1 and 1.100.1, every test binary with `--all-features`, enforcer, `contracts.py check`, the Python checks, coverage at least `T_LINE_COV` with the failing uncovered lines listed by the CI coverage job (`460b0ffa` added the listing).
- [ ] Update the landing-page claims only through the existing evidence tie (`0071`): any new numbers on the page cite the run id (a hand-off, not part of this run).
- [ ] Commit `docs(bench): record the throughput lane evidence`. Do not push or merge; if Evint approves a push, watch `gh pr checks` until green and fix red runs immediately.
- **Acceptance:** H1, H2, H3, H4, H5, H5b, H6, H7, H8, H9, H10, H11, H12, H13, H14; F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18.

## Rollout and rollback

Each lever has a flag. Batching: `TORCH_BATCH_MAX=1` disables it for every model (the hint is clamped by the ceiling); adaptive threads: `TORCH_ADAPTIVE_THREADS=false`; raw tensor: purely additive and opt-in per request (clients choose field 4), rollback is a revert of its commit. Observable rollback triggers: `rate(inference_shed_total[5m]) > 0` after a default flip, or `histogram_quantile(0.99, batch_wait_seconds)` above twice the configured wait. Hand-offs outside the repo: client teams get `inference.proto` with `data_le` (owner: Evint; exact content: the one-line field comment and the little-endian rule); the Prometheus alert expressions in the Logging section go to whoever owns dashboards.

---

# Part 2: test specification

## `benchmarks/tests/test_lane.py` (python, real engine where noted)

- `T-LANE-01 a_cell_is_won_only_if_its_class_bar_holds_in_median_and_in_every_run`: table of 7-run series for engine and rivals. Compute class: won rows (median ratio 1.12, minimum 1.06, p99 median at or below the rival's) and lost rows (median 1.09; a median of 1.15 hiding one 1.04 run; median p99 1 ms above); overhead class: won (median 6.0, minimum 4.5, p99 ratio 0.4) and lost (median 4.9; minimum 3.9; p99 ratio 0.51); asserts `won` equals the expected value, `ratio_min` is the minimum and `ratio_median` the median; `ValueError` for 6 or 8 runs and for an unknown class; `CELL_CLASS` literal table equals the plan's classes (w2, w7, w8, w9 compute; w1, w3, w4, w5, w6 overhead) and no function reads a class from results.
- `T-LANE-02 the_fastest_rival_is_fixed_by_median_and_a_failing_rival_is_flagged`: rivals with different medians; a rival with `errors > 0` at c=128 sets `rival_failed` and uses ok-only rps.
- `T-LANE-03 zero_check_names_every_violation_and_exempts_nothing`: failed requests, 429s and a nonzero `inference_shed_total` delta each add a named violation; all zero returns `[]`; there is no exemption parameter and `frozen.json` contains no `T_LIMIT` key; the lane's engine environment contains `TORCH_INFERENCE_QUEUE_WAIT_MS=10000` and `INFERENCE_MAX_QUEUE_DEPTH=256`.
- `T-LANE-04 lane_lines_carry_no_body_or_path`: run the lane's log formatter on a real cell; assert the JSON line is at most 512 bytes and contains none of the corpus bytes, model file paths or an error string.
- `T-LANE-07 frozen_json_cannot_be_rewritten_or_breach_its_ceiling`: writing `frozen.json` twice raises; changing its content after the first write fails the hash check (F13); a cell duration above `T_CELL_MAX` (or 600 s real) or a `T_RAW_LAT` above 0.95 or different from `min(0.95, max(0.85, 1 - 0.75 x S))` of the recorded S is rejected.
- `T-LANE-08 the_aa_gate_voids_a_noisy_block`: `aa_gate` on two identical series (ratios 0.99 to 1.01) is `in_band`; on series with a 5% offset or a 4% p99 offset it is not and `lane_void{reason="aa_gate"}` is logged (F15); there is no flag that waives it (static check of the CLI parser).
- `T-LANE-11 a_saturated_generator_voids_the_round_and_the_lane_stops` (F3): the one edited input is `generator_threads=1` at c=128 against the real engine (ResNet-18, real `run_load`, no stand-in): `loadgen.run_load` raises `GeneratorSaturated` (`generator_busy` above 0.85), the lane logs `lane_void{reason="generator_saturated"}` and voids the round, and after 6 voids the lane stops with exit 1 in phase `measure`; no `lane_cell` line is written for the voided rounds; the control (`generator_threads` from the FR-5 scaling table, 4 at c >= 32) does not raise.
- `T-LANE-12 a_battery_host_is_refused_before_any_measurement` (F5): the one edited input is the host record: `hostgate.check(HostLimits(allow_battery=False), record)` with a host record whose `power` is `battery` (its `power` field comes from `parse_power` applied to the verbatim `pmset -g batt` text of a battery host, `Now drawing from 'Battery Power'`, a literal in the test, so the real parser runs and nothing is stubbed) raises `HostBusy` naming power, `lane --preflight` exits 2 in phase `preflight` and starts no engine; the control record with `power: ac` passes.
- `T-LANE-09 every_p99_rests_on_one_thousand_samples`: `cell_seconds` returns at least 12 s and enough seconds for 1,000 samples of the slowest contender; above the cap it returns the p95 flag and the verdict labels the cell p95.

## `benchmarks/tests/test_crosscheck.py`

- `T-LANE-05 the_independent_generator_agrees_with_oha`: start the real engine with ResNet-18, drive c = 1, 2, 8, 32 with `independent_rps` and with `loadgen.run_load`, 7 repeats each; the relative difference of the medians is at most `T_XCHECK` (0.03) for each. A second case feeds `agree` an oha result with rps doubled (F7) and asserts `False` and a `crosscheck_mismatch` record.
- `T-LANE-06 a_slowed_engine_is_reported_as_a_loss`: (a) gross arm `TORCH_INFERENCE_PERMITS=1 TORCH_INTRA_THREADS=1`, ResNet-18 c=8, 7 runs against `fastapi-torch`; asserts `won` is False and the ratio at most `T_SLOW_GROSS`; (b) the graded arm from `calibrate_graded` (measured 1.15x +-0.03 slower than the tuned engine at w2 c=2) is reported `won=False` (F14); `calibrate_graded` raises when no grid point lands in tolerance; the unslowed arm is not reported a loss for the reasons of the slowdown (ratio at least 1.25x of the gross arm's).
- `T-LANE-10 an_engine_against_itself_is_inside_the_band`: two identical engine arms at ResNet-18 c = 2, 8, 32, 7 paired runs; median rps ratio and median p99 ratio in [0.97, 1.03]; the same test with one arm on `TORCH_INTRA_THREADS=1` (F15) asserts out of band.
- Static check: `crosscheck.py` has no import of `loadgen` (parsed with `ast`).

## `benchmarks/tests/test_real_models.py`

- `T-REAL-01 the_lock_file_matches_the_files`: sha256 and size per entry; a missing file or a different hash returns a named error (F8).
- `T-REAL-02 every_contender_matches_the_reference_answer_or_is_refused`: corpus request for w7, w8, w9 sent to each contender; output compared with `fixtures/` answers; a corpus edited for one rival only (F12) is refused with exit 1.
- `T-REAL-03 reports_name_models_by_hash_not_path`: the report contains the sha256 and licence id and no filesystem path.
- `T-REAL-05 the_excluded_cells_are_fixed_before_the_run`: `check_cell_plan` returns a named error for a planned cell that the lock lists as excluded and for a non-excluded cell omitted (F18); every exclusion row carries a reason of `samples` or `queue_wait` and the numbers behind it; the lock file's exclusion list is older (by git commit order in the test fixture) than any lane result for those workloads.

## `src/config/perf_tests.rs` (inline `#[cfg(test)]`)

- `T-CFG-01 perf_keys_parse_exactly_as_before` (Task 0).
- `T-CFG-02 a_model_without_a_hint_does_not_batch`: effective rows = `min(ceiling, hint)`, hint absent = 1; a hint above the device ceiling (64 on CPU) is rejected by the registry.
- `T-CFG-03 the_default_queue_is_at_least_256_when_batching_is_on`: ceiling 8, permits 2 gives 256; ceiling 1 keeps `max * permits`.
- `T-CFG-04 adaptive_threads_default_matches_the_confirmed_arm` (value written by Task 6, only when the arm is `adaptive_threads`; otherwise the test asserts the default is still false).
- `T-CFG-05 the_shipped_default_config_validates_and_boots`: no env, no file: `Config::validate` passes and a real router serves a classify request; with `TORCH_BATCH_MAX=8` and nothing else the derived `prepare_slots` default is at least 1 and at most `4 x permits` and validation passes; `TORCH_BATCH_MAX=8 TORCH_PREPARE_SLOTS=0` is refused (F16).
- `T-CFG-06 the_lane_config_is_accepted_by_validate`: `TORCH_INFERENCE_QUEUE_WAIT_MS=10000`, `INFERENCE_MAX_QUEUE_DEPTH=256`, `TORCH_BATCH_QUEUE=256` validate; `TORCH_INFERENCE_QUEUE_WAIT_MS=15000` is refused (F17).

## `src/runtime/types_tests.rs`

- `T-RUNTIME-01 moved_runtime_types_keep_their_public_paths` (Task 0).

## `src/runtime/batch_tests.rs`

- `T-BATCH-D1 a_model_without_a_hint_never_batches_or_waits`: a lone request and a burst of 8 on a hint-less model give batch size 1 in `batch_size`; with ceiling 8 and `batch_wait_us` 2000 a lone hint-less request is not delayed by the wait (latency within forward + 1 ms).
- `T-BATCH-D2 batched_rows_equal_single_rows_on_resnet18`: 8 distinct images batched; each row's labels equal the single-row labels and max relative score difference at most `T_BATCH_PARITY`; mutation F6 (`with_forward` reversing rows) must FAIL this test.
- `T-BATCH-D3 no_shed_at_128_clients_below_the_queue_limit`: 128 concurrent tokio tasks against a real engine with a hinted model, queue 256, wait 10000, depth 256; every answer is 200 and `inference_shed_total` is unchanged; with queue 4 (F2) at least one 429 and the counter rises.

## `tests/contract/test_tensor.rs` and `test_protobuf.rs`

- `T-RAW-01 raw_and_float_requests_return_identical_floats`: affine model, shapes `[1,1]`, `[1000]`, `[1,1048576]`; request once with `data` and once with `data_le`; output floats compared with `to_bits()`; the raw response carries `data_le`.
- `T-RAW-02 a_hand_encoded_old_client_request_still_works`: a local varint encoder (no `prost`) writes field 3 for the old request and field 4 for the new, from the numbers in the `.proto`; both give 200.
- Faults: F4 (length 4N - 1), F9 (both fields), F10 (NaN), F11 (length and shape disagree) each assert 400 and `code = "invalid_input"` and the problem+json content type.
- `T-OBS-02 tensor_payload_counts_each_encoding`: scrape `/metrics` before and after one request per encoding (json, float, raw).

## `tests/unit/raw_alloc.rs`

- `T-RAW-03 raw_validation_allocates_no_payload`: `allocation_counter::measure` around `validate_raw` on a 4 MiB payload: `bytes_total <= T_RAW_ALLOC` (4096); the float path in the same test allocates at least 4,194,304 bytes.

## `src/runtime/torchscript_tests.rs`

- `T-RAW-05 infer_raw_equals_infer_bit_for_bit`: the real traced affine model; `infer_raw(bytes)` against `infer(&floats)` with `to_bits()` equality; the default (non-override) implementation is exercised by a runtime that does not override it.

## `tests/contract/test_tensor.rs` (latency, real engine)

- `T-RAW-04 raw_cuts_one_mebi_float_request_time`: A/A gate (float against float, ratio in [0.97, 1.03]), then 7 interleaved paired runs float vs raw with oha at 1 client, each cell at least `T_SAMPLES` samples; asserts the median p50 ratio is at most the frozen `T_RAW_LAT` read from `frozen.json` and zero errors.

## `tests/contract/test_metrics.rs`

- `T-OBS-01 batch_wait_seconds_counts_each_batched_row`: after 8 batched requests the histogram count rises by 8.

## `tests/unit/audio_perf.rs`

- `T-REAL-04 audio_fixes_are_bit_exact_and_faster`: for each function Task 9 changes, run the new and the reference (`tests/support/reference_audio.rs`) on noise inputs and compare bit for bit (or the stated tolerance recorded in the Task 9 answers); a mutated implementation (one sample off) must FAIL; time after over before at most `T_FIX` on a 30-second, 16 kHz signal.
