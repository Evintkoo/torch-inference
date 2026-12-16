# Proof log: engine weak-point improvements (ticket 0076)

Plan: `torviello-bench/evaluations/plans/2026-12-15-engine-weak-point-improvements.md`.
Host: Apple M-series laptop, 10 logical CPUs, macOS, AC power. Branch `manual-review`, local commits only.

Thresholds were frozen once and never edited afterwards. The A/A band is frozen in `band.json`.

## Task 0: A/A baseline (old binary)

The baseline binary is `~/.cache/torviello/baseline/torviello-engine-ec57b66a` (sha256 `ec57b66a…9144c17`). It is
byte-identical to the build of 3ff20016; there has been no engine change since. It runs from a copy, so later builds
cannot replace it.

| Run | Directory | Gate at start | Notes |
|---|---|---|---|
| A | `baseline-a/` | load1 5.1, CPU busy 47%, AC, thermal nominal | 63 rows, all statuses as expected |
| B | `baseline-b/` | load1 5.8, CPU busy 25%, AC, thermal nominal | load rose to about 15 during the run (other user processes) |

- `band.json` freezes `T_REGRESS` per row and metric (`wall_ms_p50`, `cpu_ms_per_op`) as
  max(5%, 2 × |A − B| / mean), via `python -m benchlib.process_eval.compare band baseline-a/results.json baseline-b/results.json band.json`.
  - Median band: wall 26%, CPU 24%.
  - E16 (ResNet-18 load): 5% / 5%.
  - E50 (classify demo 32²): 21% / 5%.
  - E54 (1024² JPEG): about 82%.
  - E58 (`/infer` [1,1024]): about 81–85%.
  - E59 (`/infer` 1 MB JSON): 57% / 50%.
- **Caveat, stated before any after-run.** The host was not quiet during B, so the band is wide on short or
  allocation-heavy rows. A wide band makes "no regression" easy to pass and gives no evidence of improvement. The band
  stays as frozen. Task 8 therefore adds a stronger check: an interleaved A-B-A-B-A-B comparison of the old and new
  binaries, three rounds each, on the same host minutes apart. Improvement claims rest on that check, not on the band.

### Baseline scaling sweep

The first sweep (`scratchpad/scaling-load-rule.json`) judged each level by the host 1-minute load. It marked 31 of 56
levels invalid, because the sweep itself pushes load past 20. That rule measured the instrument, not the host.

a0302998 replaced it with "other processes' CPU" (`foreign_cores`). That is system busy CPU minus the engine and
generator CPU over the window, with a limit of 2 cores; tests T-GATE-03 pin it. The baseline sweep was rerun under the
new rule, gated on a quiet host for 120 s; results are in `baseline-b/scaling.json`.

The first gated rerun ended without measuring: the laptop was on battery for 75 minutes and the gate requires AC.

## Fault injection and red/green runs

| ID | Edit (exactly one input) | Expected | Observed |
|---|---|---|---|
| F1 | 12 `yes` CPU spinners, then `scaling.py` | exit 3, nothing written | exit 3, `host_gate refused: cpu_busy …`, no output file |
| red | Tasks 2/3 source stashed, new tests kept | new behaviour tests fail | 7 failed: 3.1 MB JSON → 413, 3.1 MB multipart → 400 `invalid_input`, preflight → 401; characterization tests (T-CORS-02, max + 1 → 413) passed |
| green | source restored | all pass | `transport_limits` 13/13, `body_limit_log`, `cors_preflight_log`, `asset_digest_log`, lib `asset::` 28/28 |
| M1 | cache lookup accepts any stamp (`.filter(\|_hit\| true)`) | T-CACHE-03 fails | 2 failed: `an_out_of_band_rewrite_with_the_same_length_and_mtime_is_seen`, `an_asset_that_changes_length_or_disappears_is_not_ready` |
| F6 | digest skips the last byte of the final chunk | T-HASH-02 fails | `digests_match_known_vectors_and_an_independent_tool` failed (`unit.rs:488`) |
| F8 | `/infer` boundary finiteness check removed | T-TEN-01 fails | `a_non_finite_infer_input_is_refused_at_the_api_boundary` failed (`test_protobuf.rs:393`) |

Each mutation was made on the committed file, backed up first to the session scratchpad. The backup was copied back
afterwards, and `git diff` was empty after every restore.

## Regression found and fixed: per-request allocations (T-REQ-4, T-REQ-5)

The full suite after Tasks 2–5 failed T-REQ-4 and T-REQ-5, whose budgets were frozen in ticket 0060:

- `GET /health/live`: 391 allocations against a budget of 359.
- `GET /models` authenticated: 547 against a budget of 521.

A probe that added one more router-level layer showed the mechanism. An outer `DefaultBodyLimit` layer on the full
router costs the GET request 47 allocations, and a no-op `from_fn` layer costs 93.

Fix 0f44af2f moves `DefaultBodyLimit::max` from the router onto each POST route that reads a body (`posted()` in
`src/api/mod.rs`). GET routes carry no extra layer, and T-REQ-4 and T-REQ-5 pass again with the frozen budgets
unchanged. `transport_limits` stays 13/13, including the 3 MB JSON and 3 MB multipart cases.

The two other failures in that run were host-load timeouts and passed on rerun:

- `t_prep_2_real_decodes_hold_the_slots`: "timed out: both decodes started".
- `websocket` `binary_and_oversize_frames…`: "engine did not start".

Load was 17–21 at the time.

## Harness bug found by the baseline sweep: verdict fields out of place (T-GATE-04)

The rerun on 2026-12-16 02:06 wrote rows with three fields swapped:

- `foreign_cores` held the status histogram.
- `statuses` held the validity flag.
- `valid` held the foreign-core count, which is always truthy, so every level looked valid.

The cause was in a0302998. It inserted `foreign_cores` before `statuses` and `valid`, while `concurrency()` still
passed all three by position.

add727bf makes the three fields keyword-only and passes them by name. The new test T-GATE-04 shows that positional
use now raises `TypeError`: it failed before the fix and passes after it. The mislabeled file is kept as
`baseline-b/scaling-mislabeled.json`; no report reads it.

Read correctly, that sweep had 6 of 56 levels valid, with a median of 3.5 foreign cores (maximum 7.5).

### Is the foreign-CPU instrument right? Calibration

| Window (3 s) | System busy | Known children | Foreign |
|---|---|---|---|
| idle | 3.11 cores | 0 | 3.11 |
| 4 busy-loop processes | 7.46 | 3.87 | 3.58 |
| 8 busy-loop processes | 9.99 (saturated) | 6.56 | 3.43 |
| idle | 6.20 | 0 | 6.20 |

Four known burners add 4.35 busy cores, so the instrument tracks real load. The host itself carries 3–6 cores of
other work: the Docker VM (`com.apple.Virtualization`, about 0.9–1.2 cores), `fseventsd` (up to 1.9 cores),
`kernel_task`, VS Code and a `node` process. The 2-core validity limit therefore fails on this host for reasons
unrelated to the engine. That is a correct verdict, not an instrument fault.

The limit is not loosened after seeing data. Docker belongs to the user and is not stopped without approval.
Throughput claims in Task 8 rest on the interleaved old/new comparison, which shares the background load.

## Spikes Q1–Q3 (new binary 49df9ea1, debug level, `TORCH_PREPARE_SLOTS=4`)

Run from `scratchpad/spikes.py`; results in `spikes/spikes.json`.

### Q1: share of E16 CPU spent hashing

Over 10 load cycles of ResNet-18 (46,735,394 bytes):

- `asset_digest` took 94.9 ms at p50, against 96.9 ms of engine CPU per load.
- Share at p50: **95%**. That throughput, 490 MB/s, is the software SHA-256 rate.

This is far above the 25% stop rule, so the lever proceeds.

The sha2 sources explain the speed. In 0.10.9 the aarch64 backend is compiled only with the `asm` feature
(`sha2-asm`), which this build does not enable: `src/sha256.rs:19`. In 0.11.1 `cpufeatures` detects the `sha2`
extension at runtime and uses the intrinsics: `src/sha256.rs:51-68`.

### Q2: decode vs resize share at 224², 512² and 1024² (ResNet-18 JPEG, 40 requests each)

| Side | prepare p50 | decode p50 | resize p50 | decode share |
|---|---|---|---|---|
| 224 | 389 µs | 339 µs | 50 µs | 87% |
| 512 | 2,117 µs | 1,776 µs | 340 µs | 84% |
| 1024 | 7,799 µs | 7,056 µs | 746 µs | 90% |

Decode is at least 84% of prepare at every size. Under D4 that selects the reduced-size decode branch, which needs
`turbojpeg`, a C dependency on libjpeg-turbo built with cmake and nasm (preflight item 5). It was not approved, and
no image corpus was supplied for `T_TOP1`.

**Task 6 is BLOCKED after Q2, by design, on two missing inputs: the C-dependency approval and the corpus.**
Nothing was built on a guess. H6 is not tested.

### Q3: how E58 and E59 split (p50, µs)

| Row | wall | handler total | parse | forward | encode | hops | outside handler |
|---|---|---|---|---|---|---|---|
| E58 `/infer` [1,1024] | 184 | 85 | 32 | 7 | 16 | 30 | 99 |
| E59 `/infer` 1 MB JSON | 3,362 | 2,860 | 1,768 | 55 | 986 | 51 | 502 |

- "Outside handler" covers the HTTP stack, the middleware, `enforce_limits`' body copy and the client.
- For E59, JSON number parsing (36 ns per value) and writing (20 ns per value) are 82% of the handler.
  `serde_json` 1.0.157 already parses straight into `Vec<f32>` and formats with `zmij`.
- No faster float parser is in the lockfile. Replacing `serde_json` on this path would add a new parser dependency,
  which the plan does not approve.
- D5 removes one `all_finite` pass over 49k floats, a few µs and under 1% of E59. It ships because the plan makes D5
  its own step; it is not counted as an H7 lever.
- The largest candidate, merging hops 1 and 2, would save about 10–15 µs on E58 (5–8%), at the edge of `T_STEP`.

## Task 4: hardware SHA-256 (20506286), H4

The change:

- `sha2` 0.10 → 0.11. The lock diff is exactly one line, and 0.11.1 was already locked.
- `hex_digest()` replaces `{:x}`, which 0.11's output type does not implement. `model::sha256_hex` uses it too.
- `digest_backend()` and `announce_digest()` add an info `digest_impl` event at startup.

Tests:

| Test | Result |
|---|---|
| T-HASH-01 and T-LOG-01 (`tests/unit/digest_impl_log.rs`) | pass; `backend = hardware` on this M-series host |
| T-HASH-02 (known vectors, plus `shasum -a 256` on 44.6 MB) | passes on 0.10 (characterization) and on 0.11 |
| F6 rerun on 0.11 | T-HASH-02 fails, as it must |
| T-HASH-03 / F5: flip one byte of `asset.bin` after commit | load answers 409 `model.digest_mismatch` and the slot is `failed` |
| Mutation: skip `variant::verify` at load | T-HASH-03 fails |

The onnx build type-checks.

### Measurement

`spikes-sha256/spikes.json`, binary 89114de5, 10 ResNet-18 load cycles, host-gated:

| | sha2 0.10 (49df9ea1) | sha2 0.11 (89114de5) | Change |
|---|---|---|---|
| `asset_digest` p50 | 94.9 ms | 29.5 ms | **3.2× faster** (≈1.6 GB/s) |
| Engine CPU per load p50 | 96.9 ms | 38.0 ms | **−61%** |

**Verdict on H4, against criteria frozen before the run:**

- Digest speedup ≥ `T_HASH` (3.0×): **holds** at 3.2×.
- Digest strings equal `shasum`: **hold**.
- "E16 CPU drop ≥ 0.8 × Q1 hash share": needs ≥ 0.8 × 95% = 76%, observed 61%. **Falsified.** The criterion assumed
  hardware hashing would be nearly free; it still costs 29.5 ms, 79% of the new load CPU. The bar is not moved.

The shipped change stands on the parts that held.

## Spike Q4: top frames by self time outside the forward

Setup:

- The release binary is stripped (197 symbols), so the repository's `profiling` profile was built once: release
  settings, `strip = false`, `CARGO_PROFILE_PROFILING_DEBUG=1`, 14,705 symbols, 4 m 55 s at `-j 2`.
- Four clients drove each row while `sample <pid> 10` ran.
- Shares are of non-idle top-of-stack samples, excluding threads parked in `__psynch_cvwait` or `kevent`.
  The raw files are `spikes/q4-E50.txt` and `spikes/q4-E33.txt`.

| Row | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| E50 (classify demo 32²; 8,441 samples) | `__recvfrom` 9.5% | `_xzm_free` 9.3% | `_xzm_xzone_malloc_tiny` 9.3% | `writev` 5.3% | `__psynch_cvsignal` 4.6% |
| E33 (`GET /models`; 9,988 samples) | `lstat` 27.1% | `stat` 10.6% | `_xzm_xzone_malloc_tiny` 8.8% | `_xzm_free` 8.5% | `__recvfrom` 5.5% |

- `getentropy` (UUID v4) accounts for 3.1% and 2.9%.
- E33's `lstat`/`stat` are the manifest cache's freshness stamp: one asset `lstat` and one manifest `stat` per
  registered model. T-CACHE-03 requires both, so they stay.

## Task 7: decisions on the fix list (rule: ship only if expected ≥ `T_STEP` on its row)

| Candidate | Evidence | Decision |
|---|---|---|
| D5: drop the second input finiteness scan on `/infer` | a plan step in its own right; T-TEN-01 and F8 | **shipped** (6380791c) |
| Reuse the request id instead of a second UUID | `getentropy` is about 3% in total; one of the two UUIDs is about 1.5% | not shipped: below 5% |
| Merge `/infer` hops 1 and 2 | hops are 30 µs of E58's 184 µs; one fewer hand-off is about 10 µs (≈5%) | not shipped. The expected gain equals `T_STEP` on a row whose A/A band is 81%, so a keep/drop measurement cannot decide it. The merge would also move the audit start ahead of inference |
| Faster JSON number parse and format | 82% of E59's handler time | not shipped: needs a new parser dependency outside the plan's approvals |
| Cut E50 allocations | malloc/free are spread across hyper, axum and multer frames; no single owner above 10% | not shipped: no candidate reaches 20% |

**Verdicts, against criteria frozen before any run:**

- **H7 (E59 CPU ≤ 0.8× baseline): falsified.**
- **H8 (E50 CPU ≤ 0.8× baseline): falsified.**

## Gates (2026-12-16, release profile to reuse the warm cache; same commands as the `justfile`)

| Gate | Result |
|---|---|
| `clippy --workspace --all-targets -D warnings`, default features | pass |
| the same with `--no-default-features --features torchscript` | pass |
| the same with `--all-features` | failed: `clippy::format_collect` in the onnx test fixture added in 20506286. Fixed in e6a8b4a2; rerun passes |
| `cargo test -p torviello-engine --features torchscript` | pass |
| `cargo test --workspace` (default features) | 1 failure, `t_prep_2_real_decodes_hold_the_slots`; see below |
| `cargo +1.96.1 llvm-cov --workspace --all-features --fail-under-lines 99` | pass: 99.31% lines, 98.79% functions, 97.22% regions |
| bench `pytest tests/test_process_eval.py` | 23 pass |

### `t_prep_2_real_decodes_hold_the_slots` was flaky before this work, and is now fixed

**The failure reproduced on a quiet host.** At load 3–5 it failed 2 of 3 times, with "timed out: both decodes
started". This work changed neither the code path (`runtime/prepare.rs`, `api/classify/mod.rs`) nor the decoder
crates: the only `Cargo.lock` change is `sha2`.

**Root cause, measured.** A temporary probe test timed the decode of the 3000² flat PNG at 2.8–3.1 ms. The test polls
`in_flight() == 2` every 2 ms, and its two single-decode closures start a little apart. Their overlap window is
therefore often shorter than one poll, and both finish unobserved.

**Fix (87300efe).** Each slot keeps running real decodes, at least one, until the test has seen both slots busy and a
third caller shed. A first version checked `stop` before the first decode. That let a slot that was counted at acquire
but not yet running decode zero times, which caused one failure in 5 runs. Decoding first fixed it. The test binary
then passed 20 of 20 runs.

## The lifecycle "regression" in the first interleaved batch is host contention, not the change

`compare interleaved` on rounds 1–3 marked five small-model rows (E10, E12, E20, E22, E23) as slower in every run.
They were 2–3× slower: for example, E22 unload went from 0.14 to 0.38 ms. Each row is backed by only 5 load cycles.

**Reproduction** (`lifecycle-recheck.txt`, 30–50 cycles per run, rotated order):

- At load 7.7–12, both binaries share a fast mode of about 0.32 ms per load and sometimes fall into a slow mode of
  about 0.55 ms. In that mode CPU per operation rises with wall time, so this is slower cores rather than added work.
  The new binary hit the slow mode in 6 of 10 runs, the old one in 2 of 10.
- At load 3.6, with 8 runs per binary, the median load was:
  - old 316 µs
  - fresh byte-identical copy of old 308 µs
  - mid (49df9ea1) 306 µs
  - new 310 µs

  No run fell into the slow mode, and `/health/live` and unload agree as well.

Two controls rule out a code-path cause:

- **The fresh copy of the old binary** rules out effects of a newly written executable.
- **The mid binary**, without sha2 0.11, rules out the hash change.

None of the code changed by this work runs on the unload path. The first-batch verdict file is kept unedited.
