# Engine weak-point fixes — results report (2026-12-16)

Ticket 0076. This report gives the outcome of the plan
[`../../plans/2026-12-15-engine-weak-point-improvements.md`](../../plans/2026-12-15-engine-weak-point-improvements.md),
which targets the weak points W1–W11 found by the
[2026-12-15 per-process evaluation](../2026-12-15-engine-process-eval/README.md).

**The old-vs-new comparison of every weak point and every process is [`weak-point-results.md`](weak-point-results.md).**

The full per-process evaluation of the new binary is
[`../2026-12-16-engine-process-eval/`](../2026-12-16-engine-process-eval/README.md). This folder holds the proof
record behind it: baselines, spikes, fault injections, measurements and verdicts.

All commits are local on branch `manual-review`; nothing is pushed or merged.

## Summary

| | Before → after | Evidence |
|---|---|---|
| **ResNet-18 model load (E16)** | 94.5 → 34.1 ms, CPU **−64%** | interleaved, every run separated |
| **Local model download, 44.6 MB (E27)** | 130 → 49 ms, CPU **−66%** | interleaved, every run separated |
| **`GET /models` (E33)** | 0.163 → 0.109 ms, CPU **−40%**; throughput 1.3–2.6× at every concurrency level | interleaved and scaling |
| **`GET /system` (E37)** | 0.161 → 0.101 ms, CPU **−43%** | interleaved, every run separated |
| **CORS preflight (E75)** | 401 ×500 → **204 ×500** | defect fixed |
| **Bodies over 2 MiB under a 16 MiB limit** | 413 or 400 → **200** | defect fixed; contract tests |
| Large JSON `/infer` (E59), small classify (E50) | no reduction | targets not met; see H7 and H8 |
| Large-image decode (E54) | not attempted | blocked: needs a C dependency and a corpus |

The changes come from 13 commits, from aa98783a through 87300efe.

## Verdicts on the plan's hypotheses

Each hypothesis is judged against the threshold frozen in the plan before any measurement. No bar was moved after
seeing data.

| H | Hypothesis | Verdict | Deciding evidence |
|---|---|---|---|
| H1 | The harness refuses a busy host and keeps status codes | **holds** | F1: 12 CPU spinners → exit 3, nothing written. Every scaling level carries a status histogram (T-GATE-02); validity is judged by other processes' CPU (T-GATE-03, T-GATE-04) |
| H2 | Bodies up to the limit pass; over it, a 413 with the JSON envelope | **holds** | 3.1 MB JSON `/infer` → 200, 3.1 MB multipart image → 200, limit + 1 byte → 413 `application/problem+json`. The red run showed 413 and 400 before the fix |
| H3 | Preflight passes and nothing else changes | **holds** | Allowed preflight → 204 with ACAO and no handler run; bare OPTIONS → 401; other origin → 401; preflights stay rate-limited (T-CORS-01..04). E75: 401 ×500 → 204 ×500 |
| H4 | Hashing dominates load, and hardware hashing cuts it | **partly falsified** | Q1 hash share 95%. Digest 94.9 → 29.5 ms (**3.2×**, ≥ `T_HASH` 3.0), and digests equal `shasum -a 256`. But E16 CPU fell 61–64%, short of the frozen bar of 0.8 × 95% = 76%: hardware SHA-256 still costs 29.5 ms |
| H5 | The catalog stops reading files | **partly falsified** | No manifest read on a steady-state request (T-CACHE-01), and out-of-band changes are seen (T-CACHE-03, F4). But E33/E34 CPU is 1.6–1.7, above `T_CATALOG` 1.5: the two `stat` calls per model that keep the cache fresh are 38% of E33's samples (Q4) |
| H6 | Large-image prep halves behind a flag | **blocked, not tested** | Q2: decode is 84–90% of prepare at every size, which selects the reduced-scale decode. That needs `turbojpeg` (a C dependency, never approved) and an image corpus for `T_TOP1` (never supplied). Nothing was built on a guess |
| H7 | JSON tensor requests get cheaper | **falsified** | Q3: parse 1.77 ms and encode 0.99 ms of E59's 2.86 ms handler; the forward is 55 µs. `serde_json` already parses straight into `Vec<f32>`; a faster path needs a new parser dependency. D5 (one finiteness scan) shipped, but it is under 1% |
| H8 | Small-request CPU drops | **falsified** | Q4: no frame outside the forward exceeds 10% on E50 (socket I/O 9.5%, malloc/free about 21% in total, spread across hyper, axum and multer). No candidate reached `T_STEP` |
| H9 | Nothing else regresses | **not settled: possible slowdown on untouched paths** | See below and `weak-point-results.md` section 4 |

### H9 in detail

1. **The frozen band test cannot decide H9.** The A/A band (`band.json`) was frozen from two runs on the evening of
   2026-12-15. The new binary fails it on 47 row-metrics (`verdict.json`). The unchanged old binary, run again this
   morning, fails it on 57 (`verdict-old-control.json`). The band therefore measures host drift between the two
   days, not the change.
2. **Interleaved comparison** (`interleaved.json`; old and new alternated three times each on the same host).
   - **Wall:** 4 rows faster, 5 slower, 54 overlap.
   - **CPU:** 4 rows faster, 3 slower, 56 overlap.
   - The only separated slowdowns are small-model load and unload (E10, E12, E20, E22, E23). Each is backed by just 5
     cycles.
3. **Lifecycle recheck** (`lifecycle-recheck.txt`; 8 runs per binary, 30 cycles each, rotated order, load 3.6).
   - Median model load: old 316 µs, fresh copy of old 308 µs, intermediate build 306 µs, new 310 µs.
   - Health-check and unload times agree too.
   - The slowdown is a host slow mode that both binaries fall into under background load.
4. **Input-size sweep.** On 18 of 21 steps the new binary is slower, mostly by 20–50% (/classify with several
   images, /stt, /infer, /tts). That is one run per binary, with the new sweep at higher host load. It is not proof,
   but it points the same way as the open rows below.
5. **Still open.** Overlapping rows the changes never touched have new-binary medians 10–28% higher: E30, E50, E52,
   E58 and E59. No run separates them. A second interleaved batch would settle it; it was stopped unrun when the
   report was requested without waiting for a quiet host.

## What changed

| Commit | Change | Weak point |
|---|---|---|
| aa98783a | Harness refuses a busy host (exit 3) and keeps status codes per scaling level | W11 |
| 21983166, 0f44af2f | `DefaultBodyLimit::max(max_body_bytes)` on every POST body route (not the whole router, so GET allocations stay within ticket 0060's budget); `body_limit_exceeded` info event | W1 |
| 21983166 | CORS preflight answered in `authorize_request` after the rate limiter and before auth; `cors_preflight` debug event | W2 |
| 08b8ca38 | Manifest cache keyed on a file stamp (asset length; manifest length, mtime, inode, ctime); `asset_digest` debug event | W4, W3 groundwork |
| a0302998, add727bf, c618150a | Scaling validity judged by other processes' CPU; verdict fields passed by name; `compare band / verdict / interleaved` | W11, H9 |
| 6380791c | `prepare_done` gains `decode_us` and `resize_us`; `infer_steps` debug event; `/infer` input scanned for finiteness once (D5) | Q2, Q3, W6 |
| 20506286 | sha2 0.10 → 0.11 (hardware SHA-256 on ARMv8 and x86 SHA-NI); `digest_impl` info event at startup | W3 |
| 4c79fb11 | Evaluation case notes describe the 2 MiB limit as fixed | — |
| 87300efe, e6a8b4a2 | Pre-existing flaky prepare-slot test made deterministic; clippy fix in the onnx test | gates |

## Checks that could fail, and did when they should

| Check | Mutation or fault | Result |
|---|---|---|
| T-CACHE-03 | cache accepts any stamp | 2 tests fail |
| T-HASH-02 | digest skips the last byte (on sha2 0.10 and on 0.11) | fails both times |
| T-HASH-03 (F5) | load-time digest check skipped | fails |
| T-TEN-01 (F8) | `/infer` boundary finiteness check removed | fails |
| T-GATE-04 | verdict fields passed by position | fails before the fix, passes after |
| F1 | CPU spinners, then a scaling run | exit 3, nothing written |

Every mutation was made on a backed-up file and restored; `git diff` was empty afterwards.

## Gates

| Gate | Result |
|---|---|
| `clippy --workspace --all-targets -D warnings`: default, `torchscript`, `--all-features` | pass. All-features first failed on a test helper; fixed in e6a8b4a2 |
| `cargo test`, `torchscript` features | pass |
| `cargo test --workspace`, default features | one failure: `t_prep_2_real_decodes_hold_the_slots`, a pre-existing race. Fixed in 87300efe; 20 of 20 runs pass. The full workspace suite has not been rerun since |
| `cargo llvm-cov --all-features --fail-under-lines 99` | pass: 99.31% lines |
| bench `pytest tests/test_process_eval.py` | 23 pass |

## Problems found along the way

- **The body-limit fix broke the GET allocation budget.** The router-wide layer pushed `/health/live` from 359
  allowed to 391 allocations. A probe confirmed the cause, and the layer now sits on POST body routes only.
- **The scaling harness wrote verdict fields into the wrong slots.** It marked every level valid. The mislabeled
  sweep is kept as `baseline-b/scaling-mislabeled.json`.
- **The first validity rule judged the sweep by host load, which the sweep itself raises.** It was replaced by
  other processes' CPU, and that instrument was calibrated against known busy processes.
- **This host is rarely quiet enough for a valid scaling sweep.** The Docker VM, `fseventsd`, Spotlight,
  `mediaanalysisd` and `node` used 2–7 cores. Only 2 of 56 levels in the final sweep were valid.

## Decisions needed from you

1. **Approve `turbojpeg` and supply an image corpus** of at least 200 JPEGs to unblock H6 / W5. That is the largest
   remaining cost on large images.
2. **Accept or reject a new JSON number parser** for `/infer`. It is the only lever left for H7 / W6.
3. **Pause Docker during scaling runs**, or accept that scaling levels will be judged invalid on this host.
4. **Merge** `manual-review` when you are satisfied. Nothing is pushed.

## Files

| Path | Contents |
|---|---|
| `proof-log.md` | Full chronological proof record: baseline, fault injections, every spike with its numbers, measurements, debugging records, gates |
| `baseline-a/`, `baseline-b/` | A/A baseline evaluations of the old binary (2026-12-15 evening); `baseline-b/scaling.json` is the baseline sweep |
| `band.json` | Frozen per-row noise band from the two baselines |
| `verdict.json` | Band verdict for new-1 and new-2 |
| `verdict-old-control.json` | The same verdict applied to old-1 and old-2: the control showing that the band measures drift |
| `after/old-1..3`, `after/new-1..3` | Interleaved full evaluations, old and new binaries |
| `after/scaling-old`, `after/scaling-new` | Back-to-back scaling sweeps |
| `interleaved.json` | Old vs new per row and metric: all values, medians, ratio, outcome |
| `lifecycle-recheck.txt` | The small-model load/unload recheck |
| `spikes/spikes.json` | Q1–Q3 on the pre-SHA binary (49df9ea1) |
| `spikes/q4-E50.txt`, `spikes/q4-E33.txt` | `sample` profiles for Q4 |
| `spikes-sha256/spikes.json` | Q1–Q3 repeated on the final binary (89114de5), for the H4 measurement |

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
