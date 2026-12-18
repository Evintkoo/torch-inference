# Custom Compute Optimization Implementation Plan

Part 1 (plan). Round 3 of ticket 0065, after round 2 (`2026-12-07-engine-throughput-round-2.md`). Round 2 measured that micro-batching (0.91x per image at batch 8) and ONNX Runtime (0.32x) cannot reach the stretch lines, and that decode removal caps at 131 rps (1.13x). The stretch lines S6 (150 rps, p99 20 ms at c=2) and S8 (1.20x over the fastest rival) therefore need a cheaper ResNet-18 forward pass. This plan lists the custom levers, orders them by evidence, and fixes the stop rules.

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development or executing-plans. Steps use `- [ ]`.

**Goal:** Cut the ResNet-18 CPU forward time (11.3 ms with the channels_last TorchScript asset, 2 threads) enough to reach S6 and S8, or prove with measurements which lines are not reachable and why.

**Architecture:** Spike first: one paired, interleaved, in-process measurement of every candidate forward variant on the same input, same threads, same libtorch build as the engine, with a parity gate per variant. Only variants that beat the baseline by T_SPIKE are built into the engine (as export-time assets or a separate FFI crate), each behind a flag defaulting to off, then judged by the campaign beat rule.

**Tech Stack:** libtorch 2.15.0 via tch 0.27.0 (re-verified in Task 0), TorchScript assets from the bench export, existing harness (`benchlib`).

**Spec:** `2026-12-07-engine-throughput-round-2.md` (S6, S8, T_KEEP, T_PARITY, T_REGRESS), `2026-12-04-resnet18-win-over-tuned-rivals.md` (owner direction 2026-12-04: frozen conv-bn-fused asset, then channels_last asset, then a native freeze shim as a separate crate with a recorded unsafe exception; main crate keeps `unsafe_code = forbid`).

**Status:** 📋 PLANNED

## What the operator does

Starts the lever launcher on a quiet host (`just bench-levers`, waits for load1 below 5 by itself), reads `lever-verdicts.json` and `summary.md` (about 5 min). Approves the unsafe exception text for the FFI crate if Task 3 is reached (the 2026-12-04 direction already covers the principle; the exact diff is shown first).

## Logging and debugging

New events: `asset_variant_selected` (info, loader: model_id, variant `plain|frozen|channels_last|fused`, digest prefix), `asset_digest_mismatch` (warn, loader: model_id, variant). Production info only; a wrong or missing variant must be diagnosable from `asset_variant_selected` alone. Never log weights, tensor values or file paths beyond the model id. Tests T-LOG-7, T-LOG-8.

## Scope

In: ResNet-18 forward (W1, W2 cells), exported assets, an optional FFI crate. Out: precision or quantization changes (owner: off the table), GPU, other models unless the same lever applies for free, merge, push, runner claims.

## Stack and versions

| Item | Version | Source |
|---|---|---|
| tch / libtorch | 0.27.0 / 2.15.0 | `Cargo.lock` 2026-11-24, re-verified in Task 0 |
| TorchScript asset | `resnet18.pt` sha256 2d2b38a8...da6d3 | `fixtures/models/manifest.json` |
| tokio / axum | 1.54.1 / 0.8.9 | `Cargo.lock` |
| Python harness | uv, Python 3.13 | `contenders/_shared` |

## Levers (ordered by expected payoff per risk; every one behind a default-off flag, every one gated by parity at T_PARITY = relative 5e-5)

| Id | Lever | Why it might pay | Risk |
|---|---|---|---|
| C1 | `torch.jit.freeze` + `optimize_for_inference` (conv-bn fusion, constant folding) applied at export time, channels_last | 0067 indicative: 1.02x to 1.09x frozen, 1.26x to 1.33x channels_last | none in the engine (asset only); must go to every torch rival (FR-4) |
| C2 | oneDNN / mkldnn conv path (`torch.backends.mkldnn`, mkldnn-converted weights) | different conv kernels on the CPU | export-time only if TorchScript keeps it |
| C3 | Thread layout: inter-op threads, `intra x permits` re-sweep with the faster forward, OMP spin policy (`KMP_BLOCKTIME`, found noise-level in the 2026-12-05 O1 profile, re-checked paired) | idle barrier time (1950 KMP spin samples in the profile) | config only |
| C4 | Warm shapes: freeze the executor with the exact input shape at load (profiling-executor passes paid at load, not on request 1..n) | first-request and burn-in effects | config + loader |
| C5 | Native shim crate calling `torch::jit::freeze`/`optimize_for_inference` at load time (tch 0.27 exposes neither: Task 0 of round 1, Q1) | same as C1 when assets cannot carry it | needs `unsafe` in a separate crate with a recorded exception; only if C1 fails to deliver at export time |
| C6 | Input path: skip normalize into f32 by decoding straight into the channels_last layout the model wants (saves one transpose copy per request) | about 0.1 to 0.3 ms of 8.6 ms | pure refactor, bit-identical output required |

## Alternatives considered

| Option | Verdict |
|---|---|
| Hand-written convolution kernels in Rust | Rejected: no path to beat oneDNN/Accelerate-backed libtorch kernels in this budget; parity risk high. |
| Apple Accelerate / Core ML / Metal | Rejected for this ticket: not CPU-budget-equal with rivals (the benchmark is a hard 2-core budget); would need an owner decision on the lane. |
| Quantization / fp16 | Rejected by the owner (precision off the table). |

## Risks (each pinned by a test)

| Risk | Test |
|---|---|
| A variant's outputs drift past T_PARITY | T-CUST-1 (per variant, 12-image corpus, relative error) |
| Win is a measurement artifact of one process or order | T-CUST-2 (paired, order-randomized, 40 iterations x 5 rounds, spread reported) |
| Engine gets an asset rivals do not | rule FR-4: every torch contender gets the same variant; harness test T-CUST-3 asserts the digest is identical across contenders |
| Wrong asset served silently | T-CUST-4 (digest mismatch refused, `asset_digest_mismatch` logged, F5-style) |
| FFI shim breaks `unsafe_code = forbid` in the main crate | T-CUST-5 (guard test: main crate has no `unsafe`, the shim crate lists exactly one exception file) |

## Requirements

- FR-C1 Every variant MUST be within T_PARITY of the plain model on the corpus or it is rejected before any timing is shown.
- FR-C2 A variant is kept only if the paired spike shows at least T_SPIKE = 1.05x on forward time (median of 5 rounds, spread non-overlapping) AND the campaign keep rule (T_KEEP 1.03, p < 0.05) holds.
- FR-C3 Flag off equals today's behaviour byte for byte; the 0060 and round-2 proofs stay green.
- FR-C4 The FFI crate (C5 only) MUST be a separate workspace member with its own `unsafe` exception recorded in the enforcer, no logic beyond the two calls, and a safe wrapper with a test.

## Acceptance: hypotheses and proofs (H1..H5, thresholds T_SPIKE 1.05, T_KEEP 1.03, T_PARITY 5e-5, T_REGRESS 0.97)

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | At least one of C1..C4 gives >= 1.05x forward time vs the shipped channels_last asset | paired in-process spike, libtorch same version as the engine, 2 threads | none reaches 1.05x (report negative result with the table) |
| H2 | The best variant reaches S6: c=2 >= 150 rps and p99 <= 20 ms | campaign, burn-in + 5 interleaved runs, quiet host | below, reported NOT ACHIEVED with its profile |
| H3 | S8: beats the fastest rival by >= 1.20x on every cell | same campaign | reported per cell |
| H4 | No other cell regresses over 3 percent | campaign verdict | any cell below 0.97x |
| H5 | Parity holds | parity gate on the real engine | any rejection |

The ceiling is stated before work: at c=2 the baseline is 8.6 ms per request; reaching 150 rps needs 6.7 ms per request, so decode removal (about 1.0 ms) plus a forward cut of about 0.9 ms (roughly 1.1x) is already enough on paper; the spike decides whether libtorch gives that.

### Fault-injection matrix (F1..F3: edit exactly one input, expect a named result)

| Id | Edit | Expect |
|---|---|---|
| F1 | perturb one weight in a variant | parity gate rejects, exit non-zero |
| F2 | serve the plain digest where `fused` is configured | `asset_digest_mismatch`, load refused |
| F3 | (C5) remove the shim library | flag off: plain asset, starts; flag on: exit 2 |

Detail: F1 perturb one weight in a variant: the parity gate rejects; F2 serve the plain digest where `fused` is configured: `asset_digest_mismatch`, load refused; F3 (C5) remove the shim library: engine starts on the plain asset with the flag off, refuses to start with the flag on (exit 2).

## Execution contract: one shot, nothing left open

**Preflight gate:** quiet host for any timing; libtorch present; owner direction 2026-12-04 and "execute" 2026-12-07 for the lever order including C5. Task 0 spike runs even on a busy host because it is paired in one process (relative claim only; absolute ms are never recorded as evidence). No stub, TODO, skip or deferred spike. A variant that fails FR-C2 is reverted in its task and recorded. Done means proven or reported NOT ACHIEVED with data. If a task fails: stop, leave the tree clean. Out of scope: merge, push, runner runs.

## Global constraints

No weakening of tests or thresholds. No mocks. Rust builds `-j 2`, `nice -n 10`, one Cargo command at a time. Assets live under `torviello-bench/benchmarks/fixtures/models/` with digests in `manifest.json`. Source files under 500 lines. One writer at a time on shared files.

## Review focus

1. Same variant for every torch rival? 2. Parity per variant on a corpus that includes ties and saturated inputs? 3. Paired spike order randomized, warm-up excluded? 4. No `unsafe` outside the one recorded exception?

## Decisions (all settled)

Order: Task 0 spike, then C1/C2/C4/C3 by spike result, C6 always (cheap, bit-identical), C5 only if C1 cannot carry the variant. Precision stays off.

## File structure (mirrored tests)

| Source | Test |
|---|---|
| `torviello-bench/benchmarks/benchlib/variants.py` (variant builders, digests) | `benchmarks/tests/test_variants.py` |
| `torviello-bench/benchmarks/benchlib/spike.py` (paired in-process timer) | `benchmarks/tests/test_spike.py` |
| `src/api/classify/prepared.rs` (C6 layout) | `tests/unit/prepared_path.rs` (extended) |
| `torviello-engine/crates/freeze-shim/` (C5 only) | its own `tests/` |

## Tasks

### Task 0: Paired spike (C1..C4, C6 estimate)

**Tests:** `T-CUST-1` parity per variant, `T-CUST-2` the timer: a variant known to be slower (extra copy) is reported slower, a clone of the baseline is reported 1.00 within spread (the instrument can fail). **Creates:** `spike.py`, `variants.py`. Run on the real `resnet18.pt` with the engine's libtorch version (record it), 2 threads, 40 iterations x 5 rounds, randomized order. Write the table into ticket 0065 with Q1..Q3: which variants clear 1.05x, what C3 settings help, what C6 saves. Commit: `Add a paired forward-time spike for ResNet-18 variants (ticket 0065)`. **Acceptance:** H1.

### Task 1: Build the winning asset variants for every torch contender (C1, C2, C4)

Only variants that cleared T_SPIKE. **Tests:** `T-CUST-3`, `T-CUST-4`, `T-LOG-7,8`. **Creates/Modifies:** export tool, `manifest.json` digests, engine loader `asset_variant_selected`, config `model_variant` default `plain`. Commit: `Serve the fastest verified ResNet-18 asset variant (ticket 0065)`. **Acceptance:** H5, F1, F2.

### Task 2: C6 input layout and C3 thread re-sweep

C6 is bit-identical (differential test against round-2 output bits). C3 is a config sweep through the existing tuner. Commit: `Write classify input in the layout the model wants (ticket 0065)`. **Acceptance:** H5.

### Task 3: C5 FFI crate (only if Task 0 shows the gain exists only through freeze/optimize at load)

**Tests:** `T-CUST-5`, F3. Separate workspace member, recorded exception, safe wrapper. Commit: `Add a freeze shim crate with a recorded unsafe exception (ticket 0065)`. **Acceptance:** H1, FR-C4.

### Task 4: Campaign and gates

- [ ] `just bench-levers` with the kept variants as arms, burn-in + 5 interleaved runs on a quiet host
- [ ] Verdict per cell for H2, H3, H4; NOT ACHIEVED lines reported with profile
- [ ] Gates: fmt, clippy `-D warnings` all features, workspace tests default and all features, contract check, bench pytest, enforcer
- [ ] Log run ids in 0065 and the landing sync input; state the final status of every S-line
- [ ] Commit: `Record the custom compute optimization campaign (ticket 0065)`

**Acceptance:** H2, H3, H4.

## Rollout and rollback

All flags default off. Rollback triggers: parity rejection, a 0060 or round-2 proof failing, T_REGRESS breached: revert that task's commit.

## Part 2: test specification

- `test_spike.py`: `T-CUST-2` helper `paired_time(variants: dict[str, Callable], x, rounds=5, iters=40) -> dict[str, Stats]`; assertion: a variant with an added `.clone()` per call is slower than baseline beyond spread, a baseline clone is within spread.
- `test_variants.py`: `T-CUST-1` `max_rel_err(variant_logits, plain_logits) <= 5e-5` for each variant on the corpus; `T-CUST-3` every torch contender's resolved asset sha256 is identical.
- engine unit tests: `T-CUST-4` configured digest differs from the file: load fails with `asset_digest_mismatch` and no `asset_variant_selected`.
