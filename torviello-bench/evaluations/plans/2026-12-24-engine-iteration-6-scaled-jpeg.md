# Engine Iteration 6 Implementation Plan: open large JPEGs at a smaller size

Part 1 is the plan (an optional libjpeg-turbo path for `/classify`, off by default); Part 2 is the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]`.

**Goal:** Prepare photos of about 1024 pixels and larger for `/classify` at least 1.8 times faster, with the same top class.

**Architecture:** JPEG can be decoded directly at 1/2, 1/4 or 1/8 of its size. The engine picks the smallest size that still covers the model's input, decodes to it with libjpeg-turbo, then runs its existing resize. Everything else keeps today's decoder.

**Tech Stack:** Rust 1.96, `turbojpeg` 1.6.0 (safe wrapper, bundled libjpeg-turbo, cmake), Python 3.12 harness. Verified 2026-12-24.

**Spec:** ticket 0087; owner direction of 2026-12-24 ("lanjut dengan turbo"). Evidence: `../reports/2026-12-24-decode-proofs/spikes/`.

**Status:** ✅ DONE on 2026-12-24 (owner approved the same day); H1 and H5 falsified as written, see the proofs README

## What the operator does

1. Install cmake (and nasm on x86), then build with `--features turbojpeg` (one more minute on a first build).
2. Set `inference_scaled_jpeg = true` or `TORCH_SCALED_JPEG=true`, and restart.
3. Compare predictions on their own photos before keeping it on.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `scaled_jpeg_config` | info | startup | `enabled` | once per start |
| `prepare_done` (exists) | debug | `classify/prepared.rs` | adds `scaled` (count of images) | per request |

Never logged: image content, sizes of a user's image, file names, raw decoder errors. Runbook: a build without the feature refuses
`true` at startup with a configuration error, so a silent no-op cannot happen.

## Scope

In: `/classify` (HTTP and WebSocket) for baseline and progressive JPEG in RGB or grey. Out: `/detect`, PNG, CMYK, EXIF rotation,
on by default, the release bundles and container (they need nasm on x86; a separate owner decision), merge.

### Stack and versions

| Item | Version | Source |
|---|---|---|
| turbojpeg / turbojpeg-sys | 1.6.0 / 1.2.0, `Unlicense OR MIT` | crates.io, read 2026-12-24 |
| libjpeg-turbo | bundled with the sys crate; its own licence texts go in the third-party notices | turbojpeg-sys source |
| Today's decoder | zune-jpeg 0.5.15 through image 0.25.10 | `Cargo.lock` |

### Gaps this plan closes

A 1024x1024 JPEG spends 11.9 of 21.8 ms being read (evaluation 3, row E54). With CoreML the model needs about 1.7 ms, so reading dominates.

## Alternatives considered

| Option | Verdict |
|---|---|
| `jpeg-decoder` (pure Rust) | rejected by spike S2: its scaled decode is as slow as today's full decode |
| Turbo at full size | weaker: 1.1 to 1.4 times, for the same dependency |
| A faster resize only | weaker: resize is 14% to 30% of the time on large photos |
| Turbo, scaled | **chosen**: 2.0 to 3.2 times on photos in spike S3 |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| **C code reads untrusted uploads** (memory-safety bugs are possible, unlike today's Rust decoder) | off by default, opt-in at build and at run time, size limits checked before decoding, `dependency-audit` covers the crate | T-JPG-4, T-JPG-5 |
| Different pixels change a prediction | score limit, off by default | T-JPG-2 |
| Upscaling from too small an image | the decoded size is never below the model's input | T-JPG-1 |
| Damaged files accepted that are refused today | any decoder error or warning is `InvalidInput` | T-JPG-5 |

## Requirements

- FR-1 With the key off, outputs MUST be byte-identical to today's.
- FR-2 The chosen size MUST be the smallest of 1/8, 1/4, 1/2, 1 that covers the model's input on both sides.
- FR-3 Dimension and allocation limits MUST be enforced from the header, before any pixel memory is allocated.
- FR-4 Input the turbo path does not take (PNG, CMYK) MUST use today's decoder.
- FR-5 The key on in a build without the feature MUST stop startup.

## Acceptance: hypotheses and proofs

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | Prepare time falls by at least `T_PREP` on photos of 1024 pixels and up | off and on, interleaved, 3 runs, engine's own `prepare_done` | the median ratio is lower on any photo class |
| H2 | Scores hold | 64 corpus images as 1024-pixel JPEGs plus 6 photos | a change above `T_SCORE` or one different top class |
| H3 | 224-pixel requests do not slow down | interleaved | separated SLOWER after recheck |
| H4 | Key off changes nothing | differential test on output bytes | one byte differs |
| H5 | `/classify` with CoreML at 1024 pixels gains at least `T_RPS` | `accel` harness, 1 and 2 clients | lower at either |

| Threshold | Value | Frozen |
|---|---|---|
| `T_PREP` | 1.8 | now |
| `T_SCORE` | 0.02 on log scores (S3 saw 0.0101) | now |
| `T_RPS` | 1.5 | now |

### Fault-injection matrix

| Id | Edit exactly one input | Expect |
|---|---|---|
| F1 | cut the JPEG in half | 400 `invalid_input` |
| F2 | header claims 60000x60000 | 400 before allocation |
| F3 | key on, feature missing | startup refused, exit 2 |
| F4 | a CMYK JPEG | same bytes out as today |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| key off | classify | bytes equal today's | FR-1 | T-JPG-3 |
| 1024x1024 JPEG, 224 model | classify | decoded at 256x256 | FR-2 | T-JPG-1 |
| truncated JPEG | classify | 400 | FR-3 | T-JPG-5 |

## Execution contract: one shot, nothing left open

**Preflight gate:** owner approval of this plan, which accepts a C dependency behind an off-by-default feature, and installing cmake and
nasm in CI. At least 6 GB of free disk. The host gate for timing (load1 <= 20, CPU busy <= 60%).

**Rules:** no stub, TODO or skipped test; thresholds are never edited; done means every hypothesis has a verdict. On failure: stop, leave the
tree clean, report the log. Out of scope for the run: merge, release.

## Global constraints

The engine keeps `unsafe_code = forbid` (the wrapper crate holds the unsafe code). Files stay under 500 lines. One Cargo command at a time, `-j 2`.

## Review focus

Can any input reach the C decoder before its size is checked? Can a warning from the decoder pass as success?

## Decisions (settled once this plan is approved)

Off by default at build and run time; `/classify` only; release bundles unchanged.

## File structure

| Source | Test |
|---|---|
| `src/api/classify/scaled_jpeg.rs` (new) | `src/api/classify/scaled_jpeg_tests.rs` |
| `src/api/classify/prepared.rs`, `src/config/perf.rs` | their existing tests |

## Tasks

### Task 1: The decoder

**Tests:** T-JPG-1, T-JPG-2, T-JPG-4, T-JPG-5. **Creates:** `scaled_jpeg.rs`. **Interfaces:** `decode(bytes: &[u8], spec: ImageSpec) -> Option<AppResult<DynamicImage>>` (`None`: not ours, use today's decoder).

- [ ] Tests first; FAIL; implement; PASS. Mutate the size choice once and see T-JPG-1 fail.
- [ ] Commit `feat(engine): decode JPEG at a reduced size with libjpeg-turbo`

**Acceptance:** H2, F1, F2, F4.

### Task 2: Config and wiring

**Tests:** T-JPG-3, T-JPG-6. **Modifies:** `perf.rs`, `prepared.rs`, config schema, `default.toml`, CI (cmake, nasm), third-party notices.

- [ ] Tests first; FAIL; implement; PASS. Commit `feat(engine): add inference_scaled_jpeg, off by default`

**Acceptance:** H4, F3.

### Task 3: Measure and report

- [ ] Runs for H1, H3, H5; gates (fmt, clippy, tests, coverage at 99% in CI, bench pytest, rules); docs and an ADR for the C dependency.
- [ ] Commit `docs(bench): record iteration 6`

**Acceptance:** H1, H3, H5.

## Rollout and rollback

Off by default. Roll back by setting the key to false; no data or format changes.

## Part 2: test specification

- **T-JPG-1** `the_smallest_size_that_covers_the_input_is_chosen`: 1024 gives 256; 448 gives 224; 300 stays 300; 1820x1024 gives 455x256.
- **T-JPG-2** `scaled_scores_stay_within_the_limit`: tiny model fixture and corpus JPEGs, at most 0.02, same top class.
- **T-JPG-3** `the_key_off_keeps_output_bytes`: equal bytes with the feature compiled in and the key off.
- **T-JPG-4** `an_oversized_header_is_refused_before_decoding`: a forged header gives `InvalidInput` with no large allocation.
- **T-JPG-5** `a_damaged_jpeg_is_invalid`: truncated and corrupted files.
- **T-JPG-6** `the_key_needs_the_feature`: startup refused without it.
