# Engine Iteration 5 Implementation Plan: ResNet-18 on the Apple Neural Engine

Part 1 is the plan (a CoreML path for ONNX image classifiers, off by default); Part 2 is the test specification.
Iteration 6 (JPEG decode and resize) is scoped at the end and gets its own plan once this one is measured.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]`.

**Goal:** Serve ResNet-18 at least 2.5 times faster than today's engine on an Apple silicon Mac, with the same top prediction, without changing any result when the feature is off.

**Architecture:** The engine already runs ONNX models through ONNX Runtime, and the prebuilt library it links already contains the CoreML provider. This plan turns that provider on for image classifiers through the reserved `accelerators.coreml` key, reusing the planner, probe and fallback policy that Metal and Vulkan use.

**Tech Stack:** Rust 1.96 workspace, ort 2.0.0-rc.15 (`coreml` feature), macOS on Apple silicon, Python 3.12 harness. Versions read from the lock files on 2026-12-23.

**Spec:** ticket 0087; owner direction of 2026-12-23 ("dua-duanya": fix 2-client scaling and spike INT8, GPU and Neural Engine; "add one more iteration"). Evidence: `../reports/2026-12-23-resnet18-proofs/spikes/`.

**Status:** 🚧 WIP (owner approved on 2026-12-23 and accepted the three decisions in Preflight 1; Tasks 1 to 3 done, Task 4 partly: see the proofs README)

## Why this and not the 2-client fix

| Measured | Source | Meaning |
|---|---|---|
| Forward 8.0 ms of a 9.2 ms request; decode 0.56 ms; queue 3 us | process evaluation 3, stage row E52 | server work is about 7% of the request |
| Engine 148.4 and 154.5 req/s, raw torch 152.5 and 162.5 at 1 and 2 clients | 2026-12-17 competitive report | the engine is at 95% to 97% of torch with no server |
| Every contender gets 2 model cores | `benchlib/contenders/base.py:18` | the engine already uses both at 1 client, so a second client has no spare core to use |
| Batching gains nothing at 2, 4 or 8 | 2026-12-10 throughput lane, Q1 | batching is closed |
| INT8 changes the scores by up to 0.34 and the top class on 2 of 64 images | spike S2 | fails the 1e-2 limit; dropped |
| CoreML NeuralNetwork: 64 of 64 top classes, scores within 0.0046; 0.86 ms main partition | spike S2 (time is diagnostic only) | the one lead that can change the picture |

The 2-client fix is therefore closed as **not worth a change**: the budget leaves almost nothing to win. Whether two
one-thread forwards slow each other down was not measured.

## What the operator does

1. Build with `--features engine,onnx,coreml` on a Mac and set `accelerators.coreml = true` (2 minutes).
2. Load an ONNX classifier; the first load compiles it for CoreML, later loads use the cache.
3. Read `GET /health/ready`: `selected` is `coreml`, `precision` is `fp16`.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `coreml_session_ready` | info | `runtime/onnx.rs` | `model_id`, `cache_hit`, `load_ms`, `precision` | once per load |
| `coreml_session_failed` | warn | `runtime/onnx.rs` | `model_id`, `reason` (`provider_rejected`, `cache_unwritable`), `fallback` | once per load |
| `accelerator_fallback` (exists) | warn | planner | `requested`, `selected`, `reason` | once at start |

Production stays at info. Never logged: paths, image content, raw ONNX Runtime errors. Runbook: `selected` is `cpu` while
`coreml` was requested means read `accelerator_fallback.reason`; `coreml_session_failed` names the model that fell back.

## Scope

In: the `coreml` Cargo feature, config, probe, planner, session options, per-image loop, benchmark rows, docs, ADR.
Out: detection, speech and tensor models (they stay on the CPU), TorchScript on Metal, INT8, Linux and Windows, a release,
turning it on by default, merge.

### Stack and versions

| Item | Version | Source |
|---|---|---|
| ort | 2.0.0-rc.15, features `std`, `download-binaries`, `tls-rustls`, plus `coreml` | `services/engine/Cargo.toml:33`; the crate's own `Cargo.toml` lists `coreml` |
| CoreML model format | NeuralNetwork (macOS 10.15 or later) | `ort` source, `ep/coreml.rs` |
| Baseline engine | sha256 `0031d30b…`, TorchScript with libtorch 2.15.0 | 2026-12-17 reports |

### Gaps this plan closes

`accelerators.coreml` exists but is always refused (`config.rs:391`). The downloadable engine runs ResNet-18 only on ONNX
Runtime's CPU path, which the competitive report shows at about half of torch's speed (`ort-raw` 85.7 against 152.5 req/s).

## Alternatives considered

| Option | Verdict |
|---|---|
| INT8 on the CPU | rejected: fails parity, and the owner took precision changes on the CPU path off the table on 2026-12-07 |
| CoreML with the MLProgram format | rejected for now: scores are closer (3e-6) but the main partition took 4.5 to 6.6 ms, so little is gained |
| Metal through libtorch | rejected: the asset keeps its weights as constants and they stay on the CPU; also needs the 434 MB libtorch |
| CoreML through the linked ONNX Runtime | **chosen**: no new crate or download, and it helps the engine people actually install |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| Half precision changes a prediction | parity limit, off by default, `precision: fp16` reported | T-CML-3 |
| CoreML's cache is reused after the weights change | cache directory named by the asset's sha256 | T-CML-5 |
| Provider silently falls back to the CPU | registration errors are errors; the policy then decides | T-CML-2 |
| Requests with several images break a fixed batch of 1 | run one forward per image and join the rows | T-CML-4 |
| It is presented as a CPU win | separate rows, never in the CPU verdicts | T-CML-8 |

## Requirements

- FR-1 With the feature or the key off, every output MUST be byte-identical to today's.
- FR-2 With `accelerators.coreml = true`, an ONNX classifier MUST run through CoreML or follow `accelerator_fallback`; it MUST NOT fall back without an event.
- FR-3 Scores MUST stay within `T_PARITY_FP16` of the CPU path, and the top class MUST agree on every corpus image.
- FR-4 The CoreML cache MUST be keyed by the asset's sha256 and live under the engine's data directory.
- FR-5 Benchmark rows using CoreML MUST be labelled as Neural Engine, LOCAL-ONLY, and excluded from the CPU verdicts.
- FR-6 One rival (FastAPI with ONNX Runtime) MUST be measured with the same provider options, so the comparison is like for like.

## Acceptance: hypotheses and proofs

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | ResNet-18 throughput is at least `T_C1` times the current engine at 1 client and `T_C2` times at 2 | old and new interleaved, 3 runs each, same session | either ratio is lower, or any new run is slower than an old run |
| H2 | Scores and top classes hold | parity gate on the real engine, 64-image corpus | any score difference above `T_PARITY_FP16` or one different top class |
| H3 | Feature off changes nothing | differential test on output bytes; process evaluation old against new | one differing byte, or a separated SLOWER row after recheck |
| H4 | The engine beats FastAPI on the same CoreML provider by at least `T_RIVAL` | interleaved, 1 and 2 clients | lower at either |
| H5 | A cached reload takes at most `T_RELOAD` | 10 reloads after the first | median above it |

| Threshold | Value | Frozen |
|---|---|---|
| `T_C1`, `T_C2` | 2.5 and 2.0 | now |
| `T_PARITY_FP16` | 1e-2 absolute on log scores | now |
| `T_RIVAL` | 1.20 | now |
| `T_RELOAD` | 1.0 s | now |

### Fault-injection matrix

| Id | Edit exactly one input | Expect |
|---|---|---|
| F1 | build without `coreml`, key on, policy `cpu` | starts on the CPU, reason `not_compiled` |
| F2 | the same with policy `fail` | refuses to start, `accelerator_refused` |
| F3 | cache directory not writable | `coreml_session_failed`, reason `cache_unwritable`, follows the policy |
| F4 | same model id, different weights | new cache directory, new scores |
| F5 | shift one CoreML score by 0.02 in the parity input | parity gate rejects |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| feature off | classify | bytes equal today's | FR-1 | T-CML-1 |
| CoreML selected | 8 images in one request | 8 rows, equal to 8 single requests | FR-2 | T-CML-4 |
| provider refused, policy `fail` | load | load refused, event logged | FR-2 | T-CML-2 |

## Execution contract: one shot, nothing left open

**Preflight gate, needed before Task 1:**
1. Owner approval of this plan, which includes three decisions: (a) an exception to "dev machines never produce accelerator
   numbers" for reports labelled LOCAL-ONLY; (b) half precision for this path only; (c) a new ADR that adds CoreML after ADR 0005.
2. Spike S2 timing from one session: the CoreML NeuralNetwork arm at least 3 times faster per image than `fp32-torch` at 2
   threads. If it is not, stop: this plan is falsified before any engine code is written.
3. A host that passes the gate (load1 <= 20, CPU busy <= 60%). Battery is allowed for this iteration by the owner (2026-12-23).

**Rules:** no stub, TODO or skipped test; thresholds are never edited; done means every hypothesis has a verdict with run ids
in the proof log. On failure: stop at the failing task, leave the tree clean, report the log. Out of scope for the run: push,
merge, release, publishing to the landing page.

**By-design limits:** macOS does not say which chip CoreML used, so reports write "CoreML, Neural Engine requested". The
benchmark model has random weights, so agreement shows numeric closeness, not accuracy on real photos.

## Global constraints

The main crate keeps `unsafe_code = forbid`. Files stay under 500 lines. One Cargo command at a time, `-j 2`, `nice -n 10`.
Commits are local and carry no attribution lines.

## Review focus

Can anything run on the CPU while the engine reports `coreml`? Is the cache key complete? Is any CoreML row able to reach a CPU verdict?

## Decisions (settled once this plan is approved)

Off by default; classifiers only; NeuralNetwork format with CPU and Neural Engine units; one forward per image.

## File structure

| Source | Test |
|---|---|
| `services/engine/src/runtime/coreml.rs` (new: provider options, cache path) | `runtime/coreml_tests.rs` |
| `runtime/onnx.rs`, `loader.rs` | `runtime/onnx_tests.rs` |
| `runtime/device.rs`, `probe.rs`, `config.rs` | their existing tests, `tests/integration/test_hardware_fallback.rs` |
| `benchlib/contenders/engine.py`, `fastapi_server.py`, `report.py` | `benchmarks/tests/` |

## Tasks

### Task 1: Planner, probe and config accept CoreML

**Tests:** T-CML-1, T-CML-2, T-CML-6. **Modifies:** `Cargo.toml`, `config.rs`, `device.rs`, `probe.rs`. **Interfaces:** `Backend::Coreml`; `DeviceSupport.coreml`.

- [ ] Add the tests; run; expect FAIL. Implement; run; expect PASS. Mutate the fallback reason once and see T-CML-2 fail.
- [ ] Commit `feat(engine): let the planner select CoreML`

**Acceptance:** F1, F2.

### Task 2: Run ONNX classifiers on CoreML

**Tests:** T-CML-3, T-CML-4, T-CML-5, T-CML-7. **Creates:** `coreml.rs`. **Interfaces:** `coreml::provider(cache_root: &Path, sha256: &str) -> AppResult<ExecutionProviderDispatch>`; `onnx::load` also takes the `DeviceDecision`.

- [ ] Tests first; FAIL; implement; PASS. Mutate the cache key to the model id and see T-CML-5 fail.
- [ ] Commit `feat(engine): run ONNX classifiers on CoreML`

**Acceptance:** H2, F3, F4, F5.

### Task 3: Benchmark rows

**Tests:** T-CML-8. **Modifies:** the two contenders and the report.

- [ ] Tests first; FAIL; implement; PASS. Commit `feat(bench): add separate Neural Engine rows`

**Acceptance:** FR-5, FR-6.

### Task 4: Measure, compare, report

- [ ] Baseline: the binary with sha256 `0031d30b…`; save a copy as `~/.cache/torviello/baseline/torviello-engine-0031d30b`.
- [ ] Old and new interleaved three times; competitive rows for H1 and H4; reload runs for H5; recheck any SLOWER row.
- [ ] Gates: fmt, clippy (default, `torchscript`, all features), workspace tests, coverage at 99% or more, bench pytest.
- [ ] Reports A and B in the standard layout; ADR, `BACKEND_MATRIX.md`, `CONFIGURATION.md`, `SUPPORTED_PLATFORMS.md`.
- [ ] Commit `docs(bench): record iteration 5`

**Acceptance:** H1, H3, H4, H5.

## Rollout and rollback

The key defaults to off. Roll back a task's commit if parity rejects, H3 is falsified, or a start fails with the key off.

## Iteration 6: decode and resize (own plan after Task 4)

With a forward near 1 ms, reading the image becomes the largest stage: 11.9 ms of 21.8 ms for a 1024x1024 JPEG today
(evaluation 3, stage row E54). Its first step is a spike that splits decode from resize, then compares decoding straight to a smaller size
with today's path on speed and on score difference. Decoding at a reduced size changes pixels slightly and probably needs a
new dependency, so both will be asked before any code.

## Part 2: test specification

- **T-CML-1** `coreml_off_keeps_output_bytes`: same request before and after with the key off; bytes equal.
- **T-CML-2** `coreml_refusal_follows_the_policy`: not compiled gives `cpu` plus `not_compiled`, or a refusal under `fail`.
- **T-CML-3** `coreml_scores_match_the_cpu_path`: real session on macOS, corpus images; difference at most 1e-2, same top class.
- **T-CML-4** `several_images_equal_single_requests`: 8 images against 8 single calls.
- **T-CML-5** `new_weights_use_a_new_cache`: two assets with one graph and different weights give different directories and scores.
- **T-CML-6** `readiness_reports_fp16_on_coreml`: `selected`, `precision` and `driver_class` in `/health/ready`.
- **T-CML-7** `coreml_events_carry_no_paths`: both events have exactly the catalogued fields.
- **T-CML-8** `neural_engine_rows_never_reach_cpu_verdicts`: a report with a very fast CoreML row leaves the CPU verdicts unchanged.
