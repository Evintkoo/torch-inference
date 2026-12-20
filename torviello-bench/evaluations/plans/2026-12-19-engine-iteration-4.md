# Engine Iteration 4 Implementation Plan

Part 1 is the plan (one engine, real inference in the shipped file, an allocator decision from runner evidence); Part 2 is the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]`.

**Goal:** Make the engine one self-contained artifact that runs real models and is small, prove it on the three release platforms, and decide the global allocator from same-runner evidence.

**Architecture:** One engine, configuration chooses the backend. The `engine` release profile gains the `onnx` feature (ONNX Runtime linked statically, 32.3 MB on macOS arm64, no non-system library). TorchScript stays a configuration (`torchscript`, needs libtorch) and is what the competitive benchmark measures; every benchmark row names the configuration it measured. The allocator is chosen by a manual same-runner A/B workflow (`allocator-ab`) built on `benchlib.ab_report`.

**Tech Stack:** Rust 1.96 workspace, ort 2.0.0-rc.15 (static), mimalloc 0.1, GitHub Actions, Python 3.12 harness. Verified 2026-12-19.

**Spec:** ticket 0080 (this iteration), ticket 0061 (allocator rule), `torviello-landing/specifications/landing-rules.md` (LP-20, LP-23). Evidence: `2026-12-19-engine-iteration-4-proofs/spikes/S1-size.md`.

**Status:** 🚧 WIP (owner approved on 2026-12-19: "approve and do the rest")

## What the operator does

1. Dispatch `release` (dry run) from the branch: three builds, MSI, checksums; about 25 minutes.
2. Dispatch `allocator-ab` with `pairs=3`; read the summary table; about 45 minutes.
3. Record both run ids in ticket 0080 and 0061.

## Logging and debugging

No engine event changes in this iteration. The build script prints `cargo::warning=` when clang is missing on macOS with `onnx`.
`allocator-ab` writes every result file and `report.md` as the `allocator-ab` artifact and the table to the job summary.
Nothing logs request content.

## Scope

In: the macOS link fix in `build.rs`; the `engine` profile with `onnx`; the A/B workflow and `ab_report`; the allocator decision;
the landing claims made true (agent PR `landing-truth`). Out of scope for this iteration: ONNX adapters for detect, speech to
text and text to speech (iteration 5, needs an export check of the three demo models); a libtorch custom build; merge of a
plan change without the owner.

### Gaps this plan closes

The release shipped a 13 MB binary that loads only the `reference` test format while the page said it classifies, detects and
transcribes; the benchmark's 455 MB "size on disk" is the TorchScript build plus 434 MB libtorch, not the download.

## Alternatives considered

| Option | Why not |
|---|---|
| Ship TorchScript + libtorch (455 MB, 40 MB zstd) | Works for all six workloads but is 14x larger; kept as a configuration |
| Strip libtorch (404 MB, 361 MB stripped) | Saves 14%; does not change the class of the problem |
| Custom selective libtorch build | Hours of CPU, op coverage unknown; not now |
| ONNX only in `engine` (chosen) | 32.3 MB, one file; covers classification today |

## Requirements

- FR1: the `engine` profile binary MUST link on macOS arm64, Linux x86_64 and Windows x86_64 with `onnx` enabled.
- FR2: the `engine` profile binary MUST NOT depend on a non-system dynamic library (macOS `otool -L`, Linux `ldd`).
- FR3: the allocator MUST change only if the A/B table calls p99 and throughput better and the other limits below hold.
- FR4: every public statement of what the download does MUST match the profile's features (test in the landing).

## Acceptance: hypotheses and proofs

| ID | Hypothesis | Experiment | Deciding observable | Falsified when |
|---|---|---|---|---|
| H1 | The `engine` profile is a single file of at most 36 MB on macOS arm64 | `build --profile engine`, `stat` | binary bytes <= T_SIZE | larger |
| H2 | It has no non-system dynamic dependency on macOS and Linux | `otool -L`, `ldd` | empty list | any other library |
| H3 | It links and packages on all three platforms | `release` workflow_dispatch dry run | three build jobs green | any red |
| H4 | mimalloc improves p99 and throughput on the same runner | `allocator-ab` pairs=3 | `ab_report` verdict better on both | overlap or worse |
| H5 | mimalloc costs at most T_RSS peak memory and T_BIN binary size | same | the two rows | exceeds |
| H6 | The page states only what the download does | landing test on wording vs features | green | mismatch |

Thresholds: T_SIZE = 36,000,000 B (measured 32,286,336 B plus 11%); T_RSS = +25%; T_BIN = +1 MiB. Latency and throughput thresholds are
not numbers: the A/B verdict rule (all runs of one arm beyond all of the other) is the threshold. Frozen on 2026-12-19, not edited after data.

### Fault matrix

| ID | Edit one input | Expect |
|---|---|---|
| F1 | build on macOS with clang hidden from PATH | `cargo::warning=clang not found`, link error names `clang_rt.osx` |
| F2 | feed `ab_report` two identical arms | every row `overlap: no claim` (tested) |
| F3 | feed `ab_report` an empty arm | `ValueError` (tested) |

## Execution contract: one shot, nothing left open

- **Preflight:** a quiet host for the local checks (`uptime` load1 <= 20); `gh` access to dispatch workflows on `Evintkoo/torch-inference`; owner approval recorded (this plan's status line).
- No stub or deferred work: ONNX adapters for detect, speech to text and text to speech are an explicit iteration 5 with its own ticket, not a silent gap.
- Done means proven: H1 to H6 hold on evidence (run ids in the proof log), fmt, clippy, tests green.
- If a platform build fails (Windows static CRT against ONNX Runtime is the known risk), stop at that task, report the failing log, and keep the profile at `engine` without `onnx` for that platform only if the owner agrees.
- Out of scope for the run: merge, tags, releases.

## Global Constraints

Rust builds `-j 2`, `nice -n 10`, never overlapping Cargo; no `unsafe`; files under 500 lines; copyright header; no `print`.

## Review Focus

The Windows link (static CRT with ONNX Runtime), the `build.rs` clang probe, and whether the A/B arms really differ only by allocator.

## Decisions (all settled)

D1: one engine, configuration selects backend. D2: allocator by CI evidence (ticket 0061), not local timings. D3: ONNX adapters for the other three tasks are iteration 5.

## File Structure

`torviello-engine/services/engine/build.rs`, `torviello-engine/packaging/packaging.toml`, `.github/workflows/allocator-ab.yml`,
`torviello-bench/benchmarks/benchlib/ab_report.py` with `tests/test_ab_report.py`.

## Tasks

### Task 1: macOS link fix
**Tests:** `cargo build --release --locked --no-default-features --features engine,onnx` links on macOS. **Modifies:** `build.rs`.
- [x] Probe `clang --print-resource-dir`, link `clang_rt.osx` when `onnx` and macOS. Commit `fix(engine): link clang_rt on macOS for the onnx feature`.
**Acceptance:** H3 (macOS), F1.

### Task 2: the `engine` profile ships ONNX
**Modifies:** `packaging.toml`. **Tests:** `packaging/tests`.
- [ ] Add `onnx` to the profile; update the packaging test that pins the features; commit `feat(packaging): ship the onnx backend in the engine profile`.
**Acceptance:** H1, H2.

### Task 3: the A/B instrument
**Creates:** `ab_report.py`, `test_ab_report.py`, `allocator-ab.yml`.
- [x] Tests first (4), then implement; commit `ci(bench): same-runner allocator A/B and its report`.
**Acceptance:** F2, F3.

### Task 4: prove it on three platforms and decide the allocator
- [ ] Dispatch `release` and `allocator-ab`; log run ids; apply the H4/H5 rule; commit the decision with `ticket 0061` updated.
**Acceptance:** H3, H4, H5.

### Task 5: the page says what the download does
- [ ] Agent PR `landing-truth`; test in the landing. **Acceptance:** H6.

## Part 2: test specification

`test_ab_report.py`: separated better/worse, overlap makes no claim, table names both arms and every metric, empty arm refused.
Packaging test: the `engine` profile lists `onnx`. Landing test: wording vs features (Task 5).
