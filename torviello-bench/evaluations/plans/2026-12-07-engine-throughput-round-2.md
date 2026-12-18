# Engine Throughput Round 2 Implementation Plan

Part 1 (plan). Extends `2026-12-03-engine-performance-optimization.md` (ticket 0065): that plan owns L1..L7, this one adds L8 and fixes the build order, the thresholds and the stop rules for the four levers the owner approved on 2026-12-07 ("all of those").

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Raise engine throughput on the CPU serving path with four default-off levers (L8 decode before permit, L6 micro-batching, L2 ONNX Runtime backend, L5 allocator experiment) and extend the competitive benchmark to detect, stt and tts (ticket 0064), each judged by the unchanged beat rule.

**Architecture:** L8 moves decode and normalize off the inference permit onto a second, separately bounded blocking stage, so the permit holds only the forward pass. L6 builds on L8: prepared tensors enter a bounded batcher that runs one forward per batch. L2 adds an `onnx` format behind the existing `Runtime` port. L5 is a cargo feature. Every lever is a config flag or cargo feature defaulting to off, so the 0060 proofs hold unchanged.

**Tech Stack:** Rust (tokio 1.54.1, axum 0.8.9, tch 0.27.0 on libtorch 2.15.0), `ort` (version resolved and frozen in Task 0 from crates.io source, context7 was unusable on 2026-11-24), `mimalloc` (frozen in Task 0). Versions re-verified at Task 0, 2026-12-07 or later.

**Spec:** `2026-12-03-engine-performance-optimization.md` (FR-H1..H7, T_PARITY, T_REGRESS), `2026-12-04-resnet18-win-over-tuned-rivals.md` (beat rule), ticket 0060 acceptance H1..H5.

**Status:** 📋 PLANNED

## What the operator does

1. Confirms the preflight list below (about 2 min) and starts a quiet host: no other project's jobs (load1 below 5, the harness gate refuses otherwise).
2. Starts the unattended loop: per task, build, test, interleaved A/B campaign (burn-in plus 5 runs, about 25 min per lever per cell set), verdict table. Reviews `summary.md` per lever (about 5 min each).
3. Decides merge. Nothing is pushed or merged by the run.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `prepare_shed` | warn | prepare stage | route, slots | at most 1 per second |
| `prepare_done` | debug | prepare stage | route, bytes_in, tensor_len, micros | per request |
| `batch_formed` | debug | batcher | size, wait_us, reason (full, timeout) | per batch |
| `batch_shed` | warn | batcher | queue_len | at most 1 per second |
| `backend_selected` | info | loader | model_id, backend (`torchscript`, `onnx`) | per load |
| `stage_config` | info | startup | prepare_slots, batch_max, batch_wait_us | once |

Production is info only and every failure is diagnosable from info (`prepare_shed` and `batch_shed` are warn and carry counts, `backend_selected` names the backend). Debug events carry literal step names. Never log image bytes, filenames, raw decoder errors or tensor values. Metrics: `inference_shed_total{route}` (existing, label `stage` added: `prepare`, `permit`, `batch`), `batch_size` histogram. Runbook: a rising `prepare_shed` means raise `inference_prepare_slots` or lower client concurrency; a `batch_shed` means raise `inference_batch_queue`. Each event has a test (T-LOG-1..6). Log schema unchanged, record cap unchanged.

## Scope

In: classify first (the benchmarked cell), then the same stage for detect and stt where the code shares `Admission`; benchmark extension for detect, stt, tts in the harness. Out: precision changes, quantization, GPU, any change to default behaviour, runner timing (ticket 0061 stays blocked), merge and push.

## Stack and versions

| Item | Version | Source |
|---|---|---|
| tch / libtorch | 0.27.0 / 2.15.0 | `Cargo.lock` 2026-11-24 |
| tokio, axum | 1.54.1, 0.8.9 | `Cargo.lock` |
| `ort`, `mimalloc` | frozen in Task 0 | crates.io source |

## Gaps this plan closes

O1 profile line (2026-12-05) shows decode about 9 percent of ResNet-18 time inside the permit and 1 permit x 2 threads idle while a client uploads or decodes; micro-batching and ONNX were planned but not ordered; detect, stt and tts have no rival evidence.

## Alternatives considered

| Option | Verdict |
|---|---|
| Decode in an unbounded `spawn_blocking` before the permit | Rejected: decode may allocate 256 MB per image (`MAX_DECODE_ALLOC_BYTES`); unbounded concurrency is a memory DoS. |
| Decode on the reactor | Rejected: ticket 0060 H1. |
| Batch without L8 | Rejected: the batcher would decode inside the batch and serialize decode. |
| ONNX before batching | Kept last among engine levers: biggest change (new dependency, new model format, assets) and only worth it if the profile after L8 and L6 is still forward-bound. |

## Risks (each pinned by a test)

| Risk | Test |
|---|---|
| Prepare stage lets concurrency exceed its bound | T-PREP-2 |
| A cancelled request leaks a slot or tensor | T-PREP-4 |
| L8 changes outputs | T-PREP-1 (bit-identical to the 0060 path) |
| Batched forward differs from single beyond tolerance | T-BATCH-1 |
| A lone request waits too long for a batch | T-BATCH-2 |
| Batcher panic strands requests | T-BATCH-4 |
| Wrong `.onnx` digest accepted | T-ONNX-2 (OF5) |
| A lever regresses another cell over 3 percent | campaign verdict (T_REGRESS) |

## Requirements

- FR-8.1 With `inference_prepare_slots > 0`, decode and normalize MUST run in a blocking task bounded by that many slots, outside the inference permit; excess requests MUST be shed with 429 `rate_limited` after the existing `inference_queue_wait_ms`.
- FR-8.2 With `inference_prepare_slots = 0` (default) the request path MUST be byte-for-byte the 0060 path.
- FR-6.1 With `inference_batch_max > 1`, concurrent classify requests for the same model MAY share one forward pass; a request MUST wait at most `inference_batch_wait_us` for company; `inference_batch_max = 1` (default) MUST bypass the batcher.
- FR-6.2 Batched outputs MUST be within T_PARITY (relative 5e-5, the parity gate) of the single-request outputs; default path stays bit-identical (0060 H4).
- FR-2.1 Backend `onnx` MUST verify the asset digest at load and MUST refuse a mismatch; the TorchScript path is untouched.
- FR-5.1 The allocator feature MUST keep `unsafe_code = forbid` in the engine crate (the allocator is a dependency's static) or the lever is dropped.
- NFR-1 No lever is kept unless it passes its keep rule (H1..H4); a failed lever is reverted in the same task and its measurements recorded.

## Acceptance: hypotheses and proofs

Thresholds (frozen now, never edited): T_PARITY = relative 5e-5 (existing); T_POLL = 10 ms thread CPU (0060); T_KEEP = 1.03 (a lever is kept only if its interleaved median throughput ratio vs the same engine with the flag off is at least 1.03 with p below 0.05 on the unchanged beat test and p99 not worse by more than 3 percent); T_BATCH_GAIN = 1.20 at concurrency 8 (lane B); T_BATCH_LONE = a lone request's added latency at most `inference_batch_wait_us` plus 1 ms; T_REGRESS = 3 percent.

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | L8 raises ResNet-18 throughput at 2 clients | interleaved A/B, burn-in + 5 runs, flag on vs off, same tuned config | ratio < T_KEEP or p99 worse > 3 percent |
| H2 | L8 keeps every 0060 proof | 0060 test set with flag on | any 0060 test fails |
| H3 | L6 reaches T_BATCH_GAIN at c=8 and does not hurt c=1 | lane B campaign; lane A c=1 p99 with flag off vs on at `batch_max=1` | ratio < T_BATCH_GAIN, or c=1 p99 worse than T_REGRESS |
| H4 | L2 (ONNX) beats TorchScript on at least one compute-bound cell | same-model A/B, parity gate first | parity fails, or ratio < T_KEEP |
| H5 | L5 mimalloc helps allocation-heavy cells | A/B local experiment | ratio < T_KEEP (reverted, 0061 untouched) |
| H6 | Every route has parity and a fair rival set | harness parity gate per route | any route lacks a parity check or a contender |
| H7 | Defaults unchanged | 0060 gates with all flags off | any default-path test or budget moves |
| H8 | No other cell regresses over T_REGRESS | campaign verdict table | any cell below -3 percent |

### Measured targets (units)

Baseline = engine in `2026-12-06-competitive-cpu-resnet18-focus`, ResNet-18, channels_last asset, 1 permit x 2 intra threads, tuned config frozen in that report's `tuned.json`: c=1 **82.8 rps**, p99 **12.6 ms**; c=2 **115.8 rps**, p99 **22.6 ms**; forward **11.3 ms**; decode about **1.0 ms** (9 percent, O1 profile). Pass lines below are the baseline times T_KEEP (1.03) or T_REGRESS (0.97), rounded in the unfavourable direction. The A/B decides (flag on vs flag off in the SAME interleaved campaign); the absolute column is the minimum the on-arm must also show on a quiet host (load1 below 5), otherwise the run is void and repeated, not accepted.

| Id | Metric (unit) | Pass line | Measured by |
|---|---|---|---|
| M1 | L8 ResNet-18 c=2 throughput (rps), on-arm median of 5 | at least **119.3** and at least 1.03x the off-arm median | campaign `results.json` |
| M2 | L8 c=2 p99 (ms) | at most **23.3** and at most 1.03x the off-arm | campaign |
| M3 | L8 c=1 throughput (rps) / p99 (ms) | at least **85.3** / at most **13.0** | campaign |
| M4 | L8 permit hold per request (ms, median over 200 requests) | at most off-arm minus **0.8 ms** (decode leaves the permit) | `T-PREP-6`: histogram `inference_permit_hold_ms` read from `/metrics`, real engine process |
| M5 | L8 prepare stage queueing (ms, p99) at c=2 | at most **2.0 ms** | `T-PREP-7` same source, histogram `prepare_wait_ms` |
| M6 | L8 peak RSS (MiB) with `prepare_slots = permits` on 8 concurrent 4000x4000 PNGs | at most baseline RSS + `slots` x 256 MiB | `T-PREP-8`, `/proc` or `ps` sample, real process |
| M7 | L6 c=8 throughput (rps) | at least **1.20x** the lane A engine c=8 median measured in the same campaign (absolute frozen from the first run, never edited) | lane B campaign |
| M8 | L6 added latency of a lone request (ms) | at most `inference_batch_wait_us / 1000 + 1.0` | `T-BATCH-2` (default `wait_us = 2000`, so at most **3.0 ms**) |
| M9 | L6 c=1 p99 (ms), `batch_max = 1` | at most **13.0** | campaign |
| M10 | L6 batch of 8 vs 8 singles, wall time (ms) | batch at most 8 x single forward (**90.4 ms** at 11.3 ms each); the keep line is whatever `T-BATCH-6` measures first, frozen once | `T-BATCH-6` |
| M11 | L2/L5 per cell (rps, ms) | at least 1.03x TorchScript or system allocator, p99 not worse than 1.03x | A/B campaign |
| M12 | Every cell not touched by a lever (rps, ms) | at least 0.97x of its campaign 5 value for throughput, at most 1.03x for p99 | campaign verdict |
| M13 | Request path CPU per poll (ms of thread CPU) | at most **10.0** (T_POLL) | `T-REACT-1..4` with each flag on |
| M14 | Parity (relative error) | at most **5e-5** per logit | parity gate |
| M15 | Per-request allocations, flag off | exactly the frozen 0060 numbers (request_finished 0, authenticate 10, health 359, authenticated /models 521; default build) | `request_path` test |

#### Stretch tier (owner 2026-12-07: "very very high")

Two tiers per metric. **Keep line** (above) decides whether a lever stays in the code. **Stretch line** (below) is the goal of the round; a missed stretch line is reported as NOT ACHIEVED with its profile, never lowered. Stretch lines are frozen now. Ceilings are derived from the O1 profile: the c=2 baseline is 8.6 ms per request (1000 / 115.8), of which about 1.0 ms is decode, so removing decode alone caps at 1000 / 7.6 = **131 rps (1.13x)**; anything above that needs a cheaper forward (L6, L2).

| Id | Stretch line | What must be true to reach it |
|---|---|---|
| S1 | L8 c=2 at least **127 rps** (1.10x), p99 at most **21.0 ms**; c=1 at least **90 rps**, p99 at most **11.5 ms** | decode fully overlaps the forward; near the 131 rps ceiling |
| S2 | L8 permit hold at most off-arm minus **1.0 ms** | all decode and normalize leave the permit |
| S3 | L6 c=8 at least **1.50x** lane A c=8 (frozen from the first run in rps), c=32 at least **1.60x** | batched conv kernels run more efficiently per image; Q3 of Task 0 measures the single-vs-batch-8 per-image ratio, and if it is below 1.3x the stretch is reported as unreachable on this CPU before any code is written |
| S4 | L6 lone-request added latency at most **1.0 ms** at the default wait; c=1 p99 unchanged (at most **12.6 ms**, the baseline) | adaptive wait: no wait when the queue is empty |
| S5 | L2 ONNX at least **1.25x** TorchScript on ResNet-18 c=1 and c=2, parity at most **5e-5** | ORT conv fusion beats the channels_last TorchScript asset |
| S6 | Combined best flag set: ResNet-18 c=2 at least **150 rps** (1.30x) and p99 at most **20.0 ms** in lane A (batching off), at least **200 rps** in lane B at c=8 | L8 + L2 together; L6 only for lane B |
| S7 | Every other cell at least **1.00x** (no regression at all) | levers do not touch their paths |
| S8 | Beat the fastest rival on every cell by at least **1.20x** throughput (keep rule stays 1.03x with p < 0.05) | engine, not a tuning artifact |

Rule for M4, M5, M8, M10: they run on the real engine with the real model and the real clock, with generous margins in the assertion (the unit is ms, the failing case is a wrong order of magnitude, not 5 percent noise). The 5-percent-level claims (M1, M2, M7, M11, M12) are only ever made by the interleaved campaign and the beat test, never by a single timing.

Fault-injection matrix (edit one input, expect a named result):

| Id | Edit | Expect |
|---|---|---|
| F1 | `inference_prepare_slots` above `inference_permits * 4` | startup refused, exit 2, phase `config` |
| F2 | `inference_batch_max = 0` | startup refused, exit 2 |
| F3 | mutate the prepare stage to skip its slot | T-PREP-2 FAILS |
| F4 | mutate the batcher to reorder rows | T-BATCH-1 FAILS |
| F5 | corrupt one byte of the `.onnx` asset | load fails, `backend_selected` absent, T-ONNX-2 passes |
| F6 | flip one logit in a batched response | the parity gate rejects it |
| F7 | kill a request mid-prepare | slot and tensor released (T-PREP-4) |

Given/When/Then rows trace to FR and test ids in Part 2. The instruments can fail: T-PREP-2 and T-BATCH-1 are first run against a deliberately broken variant (F3, F4) before the real code.

## Execution contract: one shot, nothing left open

**Preflight gate** (print and stop if missing): quiet host (load1 below 5); at least 25 GiB free is NOT needed (no container lane here); `ort` and `mimalloc` versions and licences resolved and recorded in Task 0; owner approval of the dependencies and the `onnx` model format (given 2026-12-07 by "all of those", recorded in ticket 0065); the three ONNX assets exported with digests (Task 4 step 1); a clean commit to branch from. The working tree currently holds a large uncommitted restructure: the run starts from a commit that contains it, or from a worktree at `<repo>/.claude/worktrees/round2` created from local main (not stale origin).

No stub, TODO, skip, placeholder or deferred spike. A lever that cannot reach T_KEEP is reverted in its own task and recorded with measurements. Thresholds that need a measurement are frozen once from the first real run. Done means proven: every hypothesis holds or is reported falsified, with run ids in the proof log; fmt, clippy `-D warnings` and tests green. If a task fails: stop, leave tree and host clean, report the failing proof with its log. Out of scope: merge, push, runner runs.

## Global constraints

No weakening of tests, thresholds or specs (GOV-06..10). No mocks. Rust builds `-j 2`, `nice -n 10`, one Cargo command at a time, 10 minute incremental and 20 minute clean wall clock; macOS needs `nice -n 10 env DYLD_LIBRARY_PATH=$LIBTORCH/lib ...`. One writer at a time: L8, L6, L2 touch the same files (`pool.rs`, `classify/mod.rs`, `config.rs`), so tasks run in sequence, and measurement never overlaps a build. Source files stay under 500 lines. Local-only numbers (owner 2026-12-03), never evidence for 0061.

## Review focus

1. Is the prepare stage bounded under N+k concurrent oversized uploads (memory)? 2. Does a cancelled request leak a slot, permit, model reference or batch row? 3. Do batched and single outputs agree on ties and on a batch of one? 4. Is the A/B fair: rivals get the same tuning sweep and the same channels_last asset? 5. Do defaults stay bit-identical?

## Decisions (all settled)

- Order: Task 0 facts, Task 1 L8, Task 2 L6, Task 3 L2 (only if the profile after Task 2 is forward-bound), Task 4 L5, Task 5 benchmark extension (0064), Task 6 final campaign and gates.
- L6 is lane B only and reported separately; the headline lane stays single-request.
- Prepare slots default when enabled: equal to `inference_permits`.
- Precision and quantization stay off the table.

## File structure (mirrored tests)

| Source | Test |
|---|---|
| `src/runtime/prepare.rs` (slots, bounded blocking stage) | `tests/unit/prepare.rs` |
| `src/api/classify/prepared.rs` (decode and normalize to tensor) | `tests/unit/prepared_path.rs` |
| `src/runtime/batch.rs` (batcher) | `tests/integration/test_batching.rs` |
| `src/runtime/onnx.rs` (feature `onnx`) | `tests/integration/test_onnx_backend.rs` |
| `src/config.rs`, `src/config/envvars.rs` | `src/config/tests.rs` |
| benchmark route adapters | `benchmarks/tests/test_routes_detect_stt_tts.py` |

A guard test checks the 1:1 mapping.

## Tasks

### Task 0: Facts (spike, written answers Q1..Q4)

Q1 `ort` version, licence and macOS arm64 build requirements (read from crates.io source). Q2 `mimalloc` version and whether it needs `unsafe` in our crate (expected: no, `#[global_allocator]` of a dependency's static needs none beyond the dependency). Q3 does batching change libtorch results beyond T_PARITY on ResNet-18 (measure on a corpus of 64 images, batch 1 vs 8). Q4 current campaign 5 per-cell numbers as the baseline. Answers go in ticket 0065. **Acceptance:** Q1..Q4 written. Commit: `Record round 2 facts in ticket 0065`.

### Task 1: L8 decode before permit

**Tests:** `T-PREP-1` outputs bit-identical (f32 bits) to the 0060 path on the 12-image corpus x 18 specs; `T-PREP-2` with `prepare_slots=2` and 2+k concurrent slow decodes exactly k are shed 429 and in-flight prepare never exceeds 2; `T-PREP-3` the reactor probe (T-REACT-1 fixture) still has longest poll below T_POLL with the flag on; `T-PREP-4` a dropped request frees slot, permit and model reference; `T-PREP-5` flag off equals 0060 (allocation budgets frozen in `tests/support/alloc_budget.rs` unchanged); `T-LOG-1,2`.
**Creates/Modifies:** `src/runtime/prepare.rs`, `src/api/classify/prepared.rs`, `src/api/classify/mod.rs`, `src/config.rs` (`inference_prepare_slots: usize`, env `TORCH_PREPARE_SLOTS`, default 0, validated at most `inference_permits * 4`), schema, default.toml, 20 test Config literals.
**Interfaces:** `pub struct PrepareStage { fn new(slots: usize, wait: Duration) -> AppResult<Self>; async fn run<T, F: FnOnce() -> AppResult<T> + Send + 'static>(&self, route: &'static str, work: F) -> AppResult<T>; fn in_flight(&self) -> usize }`; `pub(crate) fn prepare_images(guard: &ModelGuard, images: &[Bytes]) -> AppResult<Prepared>` where `Prepared { data: Vec<f32>, shape: [i64; 4], rows: usize }`; `pub(crate) fn infer_prepared(guard: &ModelGuard, p: &Prepared, top_k: u32) -> AppResult<Vec<Classification>>`. `classify_images` becomes `prepare_images` then `infer_prepared`, so both modes share one code path.
- [ ] Add T-PREP-1..5 (and F3 broken-variant run); run, expect FAIL (does not compile)
- [ ] Implement `PrepareStage`, split `classify_images`, wire the flag; run, expect PASS
- [ ] Run the 0060 tests with flag on and off; fmt, clippy, workspace tests
- [ ] A/B campaign on ResNet-18 c=1,2 (interleaved, burn-in + 5); keep only at T_KEEP, else revert this task's commit and record
- [ ] Commit: `Decode and normalize classify images before taking the inference permit (ticket 0065)`

**Acceptance:** H1, H2, F1, F3, F7.

### Task 2: L6 micro-batching (lane B)

**Tests:** `T-BATCH-1` batched rows within T_PARITY of single, in request order, on ties and a batch of one; `T-BATCH-2` lone request added latency within T_BATCH_LONE; `T-BATCH-3` `batch_max=1` bypasses the batcher (0060 budgets hold); `T-BATCH-4` a panicking forward answers every row's request with 500 and releases permits and references; `T-BATCH-5` a full queue sheds 429; `T-LOG-3,4`.
**Creates/Modifies:** `src/runtime/batch.rs`, `src/api/classify/mod.rs`, config keys `inference_batch_max` (default 1), `inference_batch_wait_us` (default 0, max 50 000), `inference_batch_queue` (default `batch_max * permits`).
**Interfaces:** `pub struct Batcher { fn new(max: usize, wait: Duration, queue: usize) -> AppResult<Self>; async fn submit(&self, guard: ModelGuard, prepared: Prepared, top_k: u32) -> AppResult<Vec<Classification>> }`. Requests batch only with the same model and `top_k` may differ (ranking is per row). Requires Task 1.
- [ ] Tests first, F4 broken variant, run, FAIL; implement; PASS; gates
- [ ] Lane B campaign at c=8 and 32 (rivals tuned with their own batching, per parent plan); keep at T_BATCH_GAIN, else revert
- [ ] Commit: `Add opt-in micro-batching for classify (ticket 0065)`

**Acceptance:** H3, F2, F4, F6.

### Task 3: L2 ONNX Runtime backend (only if the profile after Task 2 is forward-bound)

Profile line first (macOS `sample`, as in the 0065 log). **Tests:** `T-ONNX-1` outputs within T_PARITY of TorchScript on the corpus; `T-ONNX-2` wrong digest refused (F5); `T-ONNX-3` `backend_selected` logged with `onnx`; `T-ONNX-4` default build has no `ort` in the dependency tree. **Creates:** `src/runtime/onnx.rs` behind cargo feature `onnx`, registry `format = "onnx"`, contract schemas via `contracts.py generate`, `.onnx` assets with digests. Commit: `Add an ONNX Runtime backend behind the Runtime port (ticket 0065)`. **Acceptance:** H4, F5. If the profile is not forward-bound, record that and skip with the profile as the reason (an outcome, not a deferral).

### Task 4: L5 allocator experiment

**Tests:** `T-ALLOC-1` the 0060 allocation budgets hold with the feature on (counter lives in test crates). Cargo feature `mimalloc`, default off. A/B on classify cells; local experiment, ticket 0061 stays blocked. Commit: `Add an optional mimalloc feature (ticket 0065)`. **Acceptance:** H5.

### Task 5: Extend the competitive benchmark to detect, stt, tts (ticket 0064)

**Tests:** `test_routes_detect_stt_tts.py`: each route has a pinned equivalent model on every contender and a parity check that rejects a perturbed output (F6 pattern). **Modifies:** harness adapters and fixtures under `torviello-bench/benchmarks/`; spec rows AC-BENCH. Run the 5-run campaign for the new cells and record the verdict per cell; if the engine loses a cell, log its profile and open a follow-up ticket with the profile (a recorded result, not an open item). Commit: `Extend the competitive benchmark to detect, stt and tts (ticket 0064)`. **Acceptance:** H6.

### Task 6: Final campaign and gates

- [ ] Final 5-run campaign with the best flag set (kept levers only); verdict table; H7, H8 checked against campaign 5 baseline
- [ ] Gates: fmt, clippy `-D warnings` all features, workspace tests default and all features, contract check, status_tester, bench pytest, enforcer and docs pytest
- [ ] Log run ids in 0065 and 0064, set statuses, hand `results.json` to the landing sync
- [ ] Commit: `Record the round 2 throughput campaign (ticket 0065)`

**Acceptance:** H7, H8.

## Rollout and rollback

Every lever is off by default (H7). Observable rollback triggers: a parity-gate rejection, a 0060 proof failing, T_REGRESS breached, or a lever below T_KEEP: revert that task's commit. The `onnx` format and `ort` dependency are recorded as approved by the owner on 2026-12-07 in ticket 0065.

## Part 2: test specification

One section per test file; each lists test ids, helper signatures and the deciding assertion.

- `tests/unit/prepare.rs`: `T-PREP-2` helper `slow_png(dim: u32) -> Bytes`; assert `shed == k` and `max_in_flight <= slots` via `PrepareStage::in_flight` sampled after each admit; `T-PREP-4` drop the request future mid-prepare, assert `in_flight() == 0` and model references 0.
- `tests/unit/prepared_path.rs`: `T-PREP-1` compare `f32::to_bits` of `infer_prepared(prepare_images(..))` with the frozen reference in `tests/support/reference_preprocess.rs`; `T-PREP-5` allocation counts equal the frozen `alloc_budget.rs` numbers.
- `tests/integration/test_batching.rs`: `T-BATCH-1` 8 concurrent requests, each row relative error at most 5e-5 vs the single path, order preserved; `T-BATCH-2` one request, latency minus single-path latency at most wait + 1 ms measured in thread CPU plus timer, not wall clock evidence; `T-BATCH-4` forward that panics, all 8 requests 500, `pool.in_flight() == 0`.
- `tests/integration/test_onnx_backend.rs` (feature `onnx`): `T-ONNX-1..3` as above; digest mutation F5.
- `benchmarks/tests/test_routes_detect_stt_tts.py`: per route, `parity_gate(reference, perturbed)` must raise.
