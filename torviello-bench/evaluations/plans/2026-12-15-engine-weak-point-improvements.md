# Engine Weak-Point Improvements Implementation Plan

Part 1 is the plan; Part 2 is the test specification. It targets the weak points found by the per-process
evaluation of 2026-12-15 and written up in
[`../reports/2026-12-15-engine-process-eval/performance-review.md`](../reports/2026-12-15-engine-process-eval/performance-review.md)
(W1..W11). It does not redo what other plans own: concurrency, batching and threads belong to
[`2026-12-10-throughput-under-concurrency.md`](2026-12-10-throughput-under-concurrency.md) (ticket 0072),
admission and shedding to [`2026-12-10-model-lifecycle-and-admission.md`](2026-12-10-model-lifecycle-and-admission.md),
the allocator to ticket 0061.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` (or
> `superpowers:executing-plans`). Steps use `- [ ]` checkboxes.

**Goal:** Remove the two request-path defects that cap performance (2 MiB body cap, refused CORS preflight)
and cut the measured fixed costs (model-load hashing, per-request manifest reads, large-image decode, JSON
tensor request cost, small-request overhead), each proven by a re-run of the same per-process evaluation
on a quiet host with no row regressing.

**Architecture:** The evaluation harness (`benchlib/process_eval`) is the instrument; it first gains a host
gate and status capture, then produces a quiet-host A/A baseline. Each engine change is small, local and
test-first: one router layer (body limit), one preflight branch ahead of auth, one dependency bump (sha2 0.11,
hardware SHA-256 detected at runtime, already in `Cargo.lock`), one in-memory manifest cache validated by
file metadata, and spike-decided levers for decode, JSON tensors and fixed overhead. Faster-but-inexact
image decoding stays behind a default-off flag.

**Tech Stack** (read from the local registry and `Cargo.lock` on 2026-12-15; nothing fetched): Rust 1.96.1
local / 1.100.1 CI; axum 0.8.9 (`axum::extract::DefaultBodyLimit` re-exported at `extract/mod.rs:22`);
axum-core 0.5.6 (2 MiB default at `ext_traits/request.rs:316-327`); sha2 0.10.9 in the engine today, sha2
0.11.1 already in the lock (aarch64 backend chosen at runtime via `cpufeatures`, `sha2-0.11.3/src/sha256.rs:64-80`);
image 0.25.10; zune-jpeg 0.5.15 (no scaled decode); tch 0.27 / libtorch 2.15.0; Python 3.12 venv
`contenders/_shared`, psutil, openpyxl, matplotlib; oha 1.17.0.

**Spec:** none; derived from this conversation (owner: "add performance review and improvement plans to
target the weak point based on the analysis given") and the evaluation report above.

**Status:** 📋 PLANNED (ticket 0076). Nothing here has been run; every number below is a baseline or a target.

## What the operator does

1. Confirms the preflight list (section "Execution contract") — 5 minutes.
2. Starts the run when the host is quiet; the harness refuses on its own if it is not (load gate) — 0 minutes
   of judgement.
3. Reads the proof log (`reports/<date>-weak-point-proofs/proof-log.md`) and the before/after table in the
   new report README — 15 minutes.
4. Decides the merge; nothing is pushed by the run.

Expected wall time of the run on a quiet host: about 6 hours including two cold release builds (5-6 min each
at `-j 2`), two baseline evaluations (about 25 min each), one scaling run (about 40 min) and the final
evaluation pair.

## Logging and debugging

Production runs at `info` and every failure must be diagnosable from `info`; dev and staging run at `debug`
with literal step names. No body bytes, file names, paths, tokens or raw library errors are logged; model ids
are allowed (they are validated identifiers).

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `digest_impl` | info | `asset::announce_digest` at startup | `backend` (`hardware` / `software`) | once per process |
| `asset_digest` | debug | `asset::digest_file` | `model_id`, `bytes`, `micros`, `phase` (`commit` / `load`) | per load or commit |
| `asset_digest_mismatch` (existing `variant::verify` path) | warn | `runtime.rs` load | `model_id`, `phase` | per refused load |
| `manifest_cache` | debug | `asset::AssetStore::manifest` | `model_id`, `outcome` (`hit` / `refresh` / `absent`) | per lookup in dev only |
| `cors_preflight` | debug | `api::preflight` | `route` (matched path), `allowed` (bool) | per preflight |
| `body_limit_exceeded` | info | `api::enforce_limits` (existing 413 path) | `route`, `limit_bytes` | per refusal |
| `image_decode` | debug | `classify::decode_image` | `path` (`exact` / `scaled`), `scale`, `decode_us`, `resize_us` | per image |
| `prepare_done` (existing) | debug | `runtime::prepare` | adds `decode_us`, `resize_us` | per request |

- **Alert rules:** a rise in `asset_digest_mismatch` (any in 10 minutes) and `body_limit_exceeded` above
  1% of requests for 15 minutes; both warn, none page.
- **Harness log** (`scaling.py`, `run.py`): `host_gate refused load=<1m> limit=<n>` and
  `level_invalid eval=<id> clients=<c> load=<1m>` to stderr, plus the same in `scaling.json` meta.
- **Runbook:** a 413 on a body under the configured limit means W1 regressed (check that the router sets
  `DefaultBodyLimit`); a browser CORS error with a 401 means W2 regressed; `digest_impl backend=software` on
  aarch64 or x86_64 hosts with SHA extensions means W3 regressed.
- **Tests per event:** each new event has a capture test (Part 2, T-LOG-*), using the existing log-capture
  helper in `src/runtime/test_support.rs`.
- **Size cap:** debug events stay under 256 bytes of fields; no event carries a list.

## Scope

In: W1 body limit, W2 preflight, W3 hashing, W4 manifest reads, W5 large-image decode, W6 JSON tensor
request cost, W7 small-request fixed overhead, W11 instrument (host gate, status capture, A/A baseline),
and the before/after evaluation.

Out, with owner and reason:

- W8 (per-image CPU inflation under batching and concurrency): owned by ticket 0072 (batching per model,
  adaptive threads, OMP policy). Hand-off H-1.
- W9 (default shedding at the 11th concurrent request): owned by the model lifecycle and admission plan.
  Hand-off H-2.
- W10 (RSS retention): ticket 0061, blocked on runner access. Hand-off H-3.
- The raw little-endian tensor field: ticket 0072, Task 7. This plan changes only the JSON path.
- The nine unwired features in the inventory (resilience, `timeout_ms`, reload, TLS, decompression, registry
  admin, auth helpers): not performance work.

Platform rules: every engine change compiles and passes on macOS aarch64 and Linux x86_64 (CI); no
`unsafe` in the engine crate (`unsafe_code = "forbid"`, workspace `torviello-engine/Cargo.toml:12`); no new runtime dependency except
where a task says so and the preflight approves it.

### Stack and versions

| Component | Version | Why it matters here |
|---|---|---|
| axum / axum-core | 0.8.9 / 0.5.6 | `DefaultBodyLimit::max(n)` overrides the 2 MiB extractor default (W1) |
| sha2 | 0.10.9 → 0.11.x | 0.11 selects ARMv8 SHA2 / x86 SHA-NI at runtime without the `asm` feature (W3) |
| image / zune-jpeg | 0.25.10 / 0.5.15 | full-resolution decode only (W5) |
| tch / libtorch | 0.27 / 2.15.0 | unchanged |
| serde_json | 1.x (lock) | JSON tensor parse (W6) |
| oha | 1.17.0 | concurrency sweep |
| macOS `sample` | system | profiles for Q2-Q4 (no instrumentation, no rebuild) |

### Gaps this plan closes

1. `INFERENCE_MAX_BODY_BYTES` above 2 MiB is not honoured by the `Bytes` and `Multipart` extractors (W1).
2. Browser clients on another origin cannot call any protected route (W2).
3. Every load hashes the asset in software, and download plus load hashes it twice (W3).
4. `GET /models` and `/system` read, parse and stat one manifest per model per request on the async worker (W4).
5. Large images are decoded at full resolution before a scalar resize (W5).
6. JSON tensors are scanned for finiteness twice and have an unexplained fixed cost of about 0.3 ms (W6).
7. 63-87% of small-request wall time is outside any logged stage (W7).
8. The scaling harness started at load 75 without refusing and kept no status codes (W11).

## Alternatives considered

| Option | Verdict |
|---|---|
| W1: remove `enforce_limits` and rely on `DefaultBodyLimit` alone | Rejected: `enforce_limits` also guards decompression size and the protobuf `wire::body` path; keep it, and set `DefaultBodyLimit::max(max_body_bytes)` so both agree |
| **W1: `DefaultBodyLimit::max(max_body_bytes)` on the router** | **Chosen:** one line, the configured value becomes the single limit |
| W2: move `apply_cors` outside `authorize_request` | Rejected: CORS headers would then be added to every 401, and a non-preflight OPTIONS would still need auth; behaviour broader than the defect |
| **W2: answer a genuine preflight (OPTIONS + `Origin` + `Access-Control-Request-Method`, allowed origin) before auth, no handler runs** | **Chosen:** smallest change; everything else keeps its current path |
| W3: drop the load-time hash and trust the manifest | Rejected: the hash is the guard against a swapped asset (`freeze.rs:5`); keep the guarantee |
| W3: `ring::digest` (in the lock via rustls) | Kept as fallback: hardware SHA-256 too, but a different API surface and digest type |
| **W3: sha2 0.11 (in the lock, runtime CPU detection)** | **Chosen:** same crate family, no new crate, the digest string format is pinned by a test |
| W3: cache "already verified" by mtime and skip re-hash | Rejected: mtime is forgeable by anyone who can write the file, which is exactly the threat |
| W4: `spawn_blocking` around the loop only | Rejected alone: unblocks the reactor but keeps the CPU |
| **W4: in-memory manifest cache, refreshed on commit, validated per lookup by two metadata calls (asset length; manifest inode, mtime, ctime, length)** | **Chosen:** keeps out-of-band edits visible (fault F4) and removes the read and parse |
| W5: SIMD resize (e.g. `fast_image_resize`) | Considered after Q2 only if resize dominates; breaks bit identity, so default off |
| W5: libjpeg-turbo DCT-scaled decode | Considered after Q2 only if decode dominates; C dependency, needs preflight approval; default off |
| W6: a faster float parser crate | Deferred to the Q3 result; only adopted if Q3 shows parse dominates and the gain is ≥ `T_STEP` |

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| sha2 0.11 output type (`hybrid_array::Array`) formats differently from 0.10 with `{:x}` | Every manifest digest mismatches, no model loads | Test T-HASH-02 pins the exact string for a known vector and compares with `shasum -a 256` |
| Manifest cache serves stale readiness after an out-of-band edit | Catalog reports `ready` for a missing asset | Per-lookup metadata validation; fault F4; load still re-hashes (F5) |
| Preflight branch becomes an auth bypass | Data exposure | Branch returns 204 with headers only, never calls a handler; T-CORS-03 asserts the handler counter stays 0; a non-preflight OPTIONS still gets 401 (T-CORS-02) |
| Raising the extractor limit enables memory exhaustion | Large allocations | The limit is the operator's configured value (default 1 MiB, `config.rs:191`), unchanged |
| Scaled decode changes predictions | Accuracy loss | Default off; top-1 agreement bound `T_TOP1`; exact path stays the default |
| Host noise hides or fakes a gain | Wrong verdict | Host gate, A/A noise band per row, two baseline runs |
| A spike finds the lever is not worth it | Task yields no code | Valid end: the written answer is the deliverable; stated in the proof log |

### Risks pinned by tests

| Risk | Test |
|---|---|
| digest string drift | T-HASH-02 |
| stale cache | T-CACHE-03 (F4) |
| preflight bypass | T-CORS-02, T-CORS-03 |
| extractor limit mismatch | T-BODY-01, T-BODY-02, T-BODY-03 |
| scaled decode on by default | T-DEC-01 |
| NaN accepted after removing a scan | T-TEN-02 (F8) |
| harness ignores load | T-GATE-01 (F1) |

## Requirements

- **FR-1** Every route MUST accept a body up to `max_body_bytes` and MUST answer a larger one with 413 and the problem-details body (`application/problem+json`, `code: "payload_too_large"`), as `enforce_limits` does today.
- **FR-2** An OPTIONS request carrying `Origin` and `Access-Control-Request-Method` from an allowed origin MUST get 204 with `Access-Control-Allow-Origin`, `-Methods`, `-Headers` and MUST NOT reach a handler; any other OPTIONS MUST keep today's behaviour.
- **FR-3** The engine MUST verify the asset SHA-256 on every load; the digest string MUST be byte-identical to today's format.
- **FR-4** `GET /models`, `/system` and readiness MUST reflect an out-of-band change to a manifest or asset on the next request.
- **FR-5** Scaled image decode MUST be off unless `TORCH_FAST_IMAGE_DECODE=1`; with it off, outputs MUST stay bit-identical to today.
- **FR-6** `/infer` MUST still reject a non-finite input with 400.
- **FR-7** The scaling harness MUST refuse to start above `T_LOAD` and MUST mark a level invalid if load during it exceeds `T_LOAD`; it MUST record a status-code histogram per level.
- **NFR-1** No evaluation row MAY regress beyond its A/A band (`T_REGRESS`).
- **NFR-2** Line coverage MUST stay ≥ 99% (`just coverage` gate); clippy `-D warnings` clean on default, no-default and all features.
- **NFR-3** No `unsafe` in the engine crate; no new runtime crate without preflight approval.

## Acceptance: hypotheses and proofs

Principle: do not trust the instrument. The harness is proven able to fail (F1, F6) before its verdicts
count, and some proofs share no code with the engine (`shasum`, the harness's own HTTP client, `oha`).

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | The harness refuses a busy host and keeps status codes | F1 with a CPU spinner set; a forced-429 level | exit code, `scaling.json` meta, per-level `statuses` | it starts above `T_LOAD`, or a level lacks a status histogram |
| H2 | Bodies up to the limit pass; above it 413 envelope (W1) | engine with 16 MiB limit: 3.1 MB `/infer` JSON, 3.1 MB PNG multipart `/classify`, 16 MiB + 1 byte | HTTP status and `Content-Type` | any status other than 200 / 200 / 413-JSON |
| H3 | Preflight passes, nothing else changes (W2) | auth on; preflight allowed origin, preflight other origin, bare OPTIONS, authenticated GET | status, CORS headers, handler counter | allowed preflight ≠ 204 with ACAO, or any other case differs from baseline, or the handler counter moves |
| H4 | Hashing is the main load cost and hardware hashing cuts it (W3) | Q1: `asset_digest` micros vs E16 CPU; then sha2 0.11; 44.6 MB file | digest µs, E16 CPU ms p50, digest string | digest speedup < `T_HASH`, or E16 CPU drop < 0.8 × the Q1 hash share, or any digest string differs from `shasum -a 256` |
| H5 | The catalog stops reading files (W4) | E33 vs E34 CPU per request; fs read counter in a unit test | CPU ratio; reads per request | E33/E34 CPU > `T_CATALOG`, or > 0 manifest reads per steady-state request, or F4 shows stale data |
| H6 | Large-image prep halves behind the flag, accuracy holds (W5) | Q2 split; lever per Q2; E54 with flag on; agreement on the corpus | prepare p50; top-1 agreement | prepare p50 > 0.5 × baseline, or agreement < `T_TOP1`, or flag-off outputs not bit-identical |
| H7 | JSON tensor requests get cheaper (W6) | Q3 splits parse, forward, encode and hops; fixes; E58, E59 | engine CPU per request | E59 > 0.8 × baseline, or a shipped fix gains < `T_STEP` on its row |
| H8 | Small-request CPU drops (W7) | Q4 profile; fixes; E50, E33, E63 | engine CPU per request | E50 > 0.8 × baseline, or a shipped fix gains < `T_STEP` |
| H9 | Nothing else regresses | full evaluation twice after, against the A/A band | per-row p50 wall, CPU | any row worse than baseline by more than its band |

### Named thresholds

| Name | Value | Origin |
|---|---|---|
| `T_LOAD` | 20 (1-minute load average; 2 × logical CPUs) | repo `AGENTS.md` CPU rule |
| `T_HASH` | 3.0× digest throughput | hardware SHA-256 is typically several times faster than software; set before measuring |
| `T_CATALOG` | 1.5 (E33 CPU / E34 CPU) | E34 is the same envelope for one entry; 1.5 leaves room for 7 summaries |
| `T_TOP1` | frozen once from Q2's first corpus run: the agreement of the exact path against itself across two decodes is 1.0, so the bound is set to `1 - 2/N` (at most 2 flips in N images) | fixed before any lever run |
| `T_STEP` | 5% on the row the fix targets | below that, A/A noise on a quiet host |
| `T_REGRESS` | per row: max(5%, 2 × the A/A relative difference of that row) | frozen from the two baseline runs in Task 0 |

### Fault-injection matrix

| ID | Single edit | Expected phase | Status | Exit code |
|---|---|---|---|---|
| F1 | start 12 `yes > /dev/null` spinners, then `scaling.py` | `host_gate` | refused, nothing measured | 3 |
| F2 | body of `max_body_bytes + 1` to `/infer` | `enforce_limits` | 413, `application/problem+json`, `code: payload_too_large` | n/a |
| F3 | preflight from an origin other than `cors_allowed_origin` | `authorize_request` | 401, no ACAO | n/a |
| F4 | rewrite a ready model's manifest with a different `size_bytes` after startup | catalog lookup | `GET /models` shows `absent` for it on the next request | n/a |
| F5 | flip one byte of `model.pt` after commit | load digest check | load fails `asset_digest_mismatch`, slot `failed` | n/a |
| F6 | mutation: change `digest_file` to hash all but the last byte (scratch copy) | T-HASH-02 | test fails | non-zero |
| F7 | `TORCH_FAST_IMAGE_DECODE=1` with a progressive JPEG and a PNG | `decode_image` | exact path, 200 | n/a |
| F8 | `/infer` with one non-finite value (JSON `1e400`, out of f32 range) | `validate` | 400 `invalid_input` | n/a |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| limit 16 MiB | POST 3.1 MB JSON to `/infer` | 200 | FR-1 | T-BODY-01 |
| limit 16 MiB | POST 3.1 MB PNG multipart to `/classify` | 200 | FR-1 | T-BODY-02 |
| limit 1 MiB | POST 1 MiB + 1 | 413 problem+json | FR-1 | T-BODY-03 |
| auth on, origin allowed | preflight `/classify` | 204 + CORS headers, handler not called | FR-2 | T-CORS-01, T-CORS-03 |
| auth on | OPTIONS without request-method | 401 | FR-2 | T-CORS-02 |
| known 3-byte vector "abc" | `digest_file` | `sha256:ba7816bf…15ad` | FR-3 | T-HASH-02 |
| ready model | manifest rewritten | next `GET /models` shows absent | FR-4 | T-CACHE-03 |
| flag unset | classify any image | bit-identical tensor to today | FR-5 | T-DEC-01 |
| any | `/infer` with inf | 400 | FR-6 | T-TEN-02 |
| load 30 | start scaling | exit 3, no measurement | FR-7 | T-GATE-01 |

## Execution contract: one shot, nothing left open

### Preflight gate (print the list and stop if anything is missing)

1. Owner approval of this plan and of the execution approach (subagent-driven, one writer per task, worktree at `<repo>/.claude/worktrees/weak-points`).
2. A quiet host window: 1-minute load < `T_LOAD` sustained for 10 minutes, about 6 hours.
3. libtorch 2.15.0 at `~/.cache/torviello/libtorch` (present 2026-12-15) and `oha` 1.17.0 on `PATH`.
4. For W5 accuracy: an image corpus of at least 200 natural JPEGs with a licence that allows local use (owner supplies the path, or approves a named public set). Without it, Task 6 stops after Q2 and reports.
5. If Q2 selects libjpeg-turbo: owner approval for a C dependency (`turbojpeg` crate). Without it, the decode lever is not built and the proof log says so.

### Rules

- No stub, TODO, skip, xfail or placeholder; a spike ends in a written answer (Q1..Q4) that fixes the later decision.
- Thresholds needing a measurement (`T_REGRESS`, `T_TOP1`) are frozen once from the first real run and never edited.
- Done means proven: H1..H9 hold with run ids in the proof log; `cargo test --workspace --locked`, clippy on all feature sets, coverage ≥ 99%, `pytest` for the bench package, all green.
- If a task fails: stop at it, leave the tree clean (commit what passed, revert the rest in the worktree), stop the engine processes it started, report the failing proof with its log.
- Builds: `nice -n 10`, `-j 2`, 10-minute incremental / 20-minute clean limit; never two cargo commands at once; stop if load > `T_LOAD` before starting a build or a measurement.
- Out of scope for the run: push, merge, production runs, any rival benchmark campaign.

## Global Constraints

Owner-authored files are never overwritten (`2026-12-08-lever-campaign/state.json`, `2026-12-10-throughput-lane-baseline/` stay untouched). No shell scripts committed. Commits are conventional and local.

## Review Focus

1. The preflight branch in W2: can any request that is not a CORS preflight reach it, and does it ever call a handler?
2. The manifest cache in W4: is there a path where the cache says ready and the file is gone or changed?
3. The sha2 bump: is the digest string format pinned, and are all callers (commit, load, freeze sidecar) covered?
4. That the scaled decode cannot turn on by default or for a format it does not support.
5. That the A/A band is computed from two independent baseline runs, not one run split in half.

## Decisions (all settled)

- D1: W2 preflight is answered only for allowed origins; others fall through to auth (401), as today.
- D2: W3 uses sha2 0.11; if T-HASH-02 cannot be made to pass with it, fall back to `ring::digest` (already in the lock) in the same task.
- D3: W4 cache lives in `AssetStore`, keyed by model id, validated by `symlink_metadata(asset).len()` and the manifest's `(ino, mtime, ctime, len)` (inode and ctime under `cfg(unix)`); a manifest modified less than 2 s ago is never cached. There is no asset delete path today (`DELETE /models/{id}` is not implemented, `api/mod.rs:163`), so only commit refreshes the cache.
- D4: W5 lever choice follows Q2: decode share ≥ 60% of prepare → scaled decode; resize share ≥ 60% → SIMD resize; otherwise neither, and the proof log records it.
- D5: W6 keeps the input finiteness check in `validate` (the API boundary) and removes only the second input scan in `TorchScriptModel::infer` for inputs marked validated; the output scan stays.
- D6: Baselines are two full evaluations at quiet load, same binary, at least 10 minutes apart.

## File Structure

| Source | Change | Mirrored test |
|---|---|---|
| `torviello-bench/benchmarks/benchlib/process_eval/scaling.py` | host gate, per-level load, status histogram | `torviello-bench/benchmarks/tests/test_process_eval.py` |
| `torviello-bench/benchmarks/benchlib/process_eval/run.py` | same host gate at start | same |
| `torviello-engine/services/engine/src/api/mod.rs` | `DefaultBodyLimit`, preflight branch | `tests/contract/test_transport_limits.rs` |
| `torviello-engine/services/engine/src/asset.rs` | sha2 0.11 digest, `announce_digest`, manifest cache | `src/asset/unit.rs` |
| `torviello-engine/services/engine/Cargo.toml` | `sha2 = "0.11"` | T-HASH-02 |
| `torviello-engine/services/engine/src/api/catalog/mod.rs` | no change in logic; uses cached manifest | `tests/contract/test_system.rs` (catalog cost and F4) |
| `torviello-engine/services/engine/src/api/classify/mod.rs` | `decode_image` timing fields; flag dispatch | `src/api/classify/preprocess_tests.rs` |
| `torviello-engine/services/engine/src/api/classify/scaled_decode.rs` (new, only if D4 selects it) | scaled decode | `src/api/classify/scaled_decode_tests.rs` |
| `torviello-engine/services/engine/src/api/tensor/mod.rs`, `src/runtime/torchscript.rs` | validated-input marker, single scan | `tests/contract/test_tensor.rs`, `src/runtime/torchscript_tests.rs` |

The existing repository guard for source/test mapping applies; new files get their mirrored test file in the same commit.

## Tasks

### Task 0: Preflight and quiet-host A/A baseline

- **Tests:** none new (uses Task 1's gate once it lands; Task 0's first step checks load by hand).
- **Creates:** `torviello-bench/evaluations/reports/<date>-weak-point-proofs/{baseline-a,baseline-b}/` (results, scaling, xlsx, md, media), `proof-log.md`.
- **Interfaces:** `python -m benchlib.process_eval.run --binary … --out …`; `python -m benchlib.process_eval.scaling …`; `python -m benchlib.process_eval.report …`.
- [ ] Print the preflight list; stop if any item is missing.
- [ ] Build HEAD release (`--no-default-features --features torchscript`), record sha256.
- [ ] Run evaluation A, wait 10 minutes, run evaluation B; run scaling once (after Task 1).
- [ ] Compute and freeze `T_REGRESS` per row into `proof-log.md`.
- [ ] Commit: `docs(bench): record the quiet-host A/A baseline for the weak-point plan`
- **Acceptance:** baseline for H4-H9; `T_REGRESS` frozen.

### Task 1: Harness host gate and status capture (W11)

- **Tests:** T-GATE-01, T-GATE-02, T-GATE-03.
- **Modifies:** `scaling.py`, `run.py`.
- **Interfaces:** reuse `benchlib.hostgate.check(HostLimits(max_load1=args.max_load, max_cpu_busy_pct=args.max_cpu_busy))` (raises `HostBusy`; CLI exits 3; flags `--max-load 20 --max-cpu-busy 60`); `concurrency()` rows gain `statuses: dict[str, int]`, `load_avg_1m_end: float`, `valid: bool`.
- [ ] Add tests → run → expect FAIL.
- [ ] Implement → run → expect PASS; run F1 by hand and record the exit code.
- [ ] Commit: `feat(bench): refuse a busy host and keep status codes in the scaling sweep`
- **Acceptance:** H1, F1.

### Task 2: Honour the configured body limit (W1)

- **Tests:** T-BODY-01..03, T-LOG-04.
- **Modifies:** `src/api/mod.rs` (router: `.layer(DefaultBodyLimit::max(max_body_bytes))`).
- [ ] Add tests → expect FAIL (3.1 MB gets 413/400 today).
- [ ] Implement → expect PASS; `cargo test --workspace --locked -j 2`.
- [ ] Commit: `fix(engine): apply the configured body limit to every extractor`
- **Acceptance:** H2, F2.

### Task 3: Answer CORS preflight before auth (W2)

- **Tests:** T-CORS-01..04, T-LOG-03.
- **Modifies:** `src/api/mod.rs` (`fn preflight(cors_origin: &str, request: &Request) -> Option<Response>` called in `authorize_request` after the rate-limit check and before `authenticate_request`; `fn cors_headers` extracted from `apply_cors` so both share header values).
- [ ] Add tests (auth on) → expect FAIL.
- [ ] Implement → expect PASS.
- [ ] Commit: `fix(engine): answer CORS preflight for allowed origins before authentication`
- **Acceptance:** H3, F3.

### Task 4: Spike Q1, then hardware SHA-256 (W3)

- **Tests:** T-HASH-01..03, T-LOG-01, T-LOG-02.
- **Modifies:** `Cargo.toml`, `src/asset.rs`.
- **Interfaces:** `pub fn digest_file(path: &Path) -> AppResult<(String, u64)>` unchanged; `pub fn announce_digest()`.
- [ ] Q1: add the `asset_digest` debug event first (test-first), run E16 with `RUST_LOG=debug`, write **Q1: share of E16 CPU spent hashing** in the proof log.
- [ ] If Q1 share < 25%: stop this lever, record it, keep the event; otherwise continue.
- [ ] Add T-HASH-02 (known vectors + `shasum -a 256` on a 44.6 MB file) → passes on 0.10 (characterization).
- [ ] Bump to sha2 0.11, adapt the hex formatting → T-HASH-02 still passes; run F6 on a scratch copy and record that it fails.
- [ ] Commit: `perf(engine): hash model assets with hardware SHA-256`
- **Acceptance:** H4, F5, F6.

### Task 5: Manifest cache (W4)

- **Tests:** T-CACHE-01..04.
- **Modifies:** `src/asset.rs` (`manifest()` consults `RwLock<HashMap<String, CachedManifest>>`; `commit_inner` and delete refresh it).
- **Interfaces:** `pub fn manifest(&self, model_id: &str) -> Option<Manifest>` unchanged.
- [ ] Add tests → expect FAIL (read counter > 0 on a repeat call).
- [ ] Implement → expect PASS; F4 passes.
- [ ] Commit: `perf(engine): serve catalog readiness from a validated manifest cache`
- **Acceptance:** H5, F4.

### Task 6: Spike Q2, then the decode lever (W5)

- **Tests:** T-DEC-01..04, T-LOG-05.
- **Modifies:** `src/api/classify/mod.rs`; creates `scaled_decode.rs` only if D4 selects it.
- [ ] Q2: add `decode_us` / `resize_us` (test-first), run E54 and the resolution sweep at debug, write **Q2: decode vs resize share at 512² and 1024²**.
- [ ] Apply D4. If neither branch is selected, record it and end the task.
- [ ] Add T-DEC tests → FAIL → implement behind `TORCH_FAST_IMAGE_DECODE` → PASS; corpus agreement run; freeze `T_TOP1` from the first run.
- [ ] Commit: `perf(engine): add an opt-in reduced-size image decode for large inputs`
- **Acceptance:** H6, F7.

### Task 7: Spikes Q3 and Q4, then the fix list (W6, W7)

- **Tests:** T-TEN-01, T-TEN-02, plus one test per shipped fix named in the proof log.
- **Modifies:** `src/api/tensor/mod.rs`, `src/runtime/torchscript.rs`, and whatever Q3/Q4 name.
- [ ] Q3: `sample <pid> 10` while the harness drives E58 at 1 client; write **Q3: how E58 and E59 split into parse, forward, encode and the three blocking hops**.
- [ ] Q4: same for E50 and E33 at 4 clients; write **Q4: top five frames by self time outside the forward**.
- [ ] Remove the second input scan (D5), test-first (T-TEN-01, F8).
- [ ] For each Q3/Q4 item expected to gain ≥ `T_STEP`: test → implement → measure its row → keep only if ≥ `T_STEP`; commit each as `perf(engine): <what>`.
- **Acceptance:** H7, H8, F8.

### Task 8: Final evaluation, proof log and gates

- [ ] Rebuild, run the evaluation twice and scaling once (host gate on).
- [ ] Fill the before/after table; check every row against `T_REGRESS` (H9).
- [ ] `cargo test`, clippy ×3 feature sets, `just coverage`, bench `pytest`: all green.
- [ ] Update `performance-review.md` with outcomes, log ticket 0076, move to review.
- [ ] Commit: `docs(bench): record the weak-point improvements and their proofs`
- **Acceptance:** H9 and the whole proof log.

## TDD plan

- Characterization first where behaviour must not change: T-HASH-02 on 0.10 before the bump; T-DEC-01 bit-identity before any decode change; T-CORS-02 before the preflight branch.
- Mutation checks: F6 (digest) and a mutation that disables cache validation (T-CACHE-03 must fail), each on a scratch copy after committing; never `git checkout` over a mutation.
- Differential: `shasum -a 256` vs `digest_file`; the harness's `http.client` vs `oha` on E30/E50 throughput at 1 client (must agree within 10%).

## Rollout and rollback

- W1, W2, W3, W4 ship on by default; each is one commit and reverts cleanly. Rollback triggers: any 413 on a body under the limit, any 401 on an allowed preflight, any `asset_digest_mismatch` on an unchanged asset, any catalog state that disagrees with `GET /models/{id}`.
- W5 ships off (`TORCH_FAST_IMAGE_DECODE` unset); turning it on is an operator decision per deployment.
- Hand-offs (owner: Evint, content exact):
  - H-1 → ticket 0072: "record engine CPU per image at each concurrency next to throughput and p99".
  - H-2 → model lifecycle and admission plan: "state the production default of `inference_queue_wait_ms` (today 0: shed at permits + 1) with its reason".
  - H-3 → ticket 0061: attach the W10 RSS sequence (191 → 335 → 428 → 302 MiB).

---

# Part 2: Test specification

### `torviello-bench/benchmarks/tests/test_process_eval.py`

- `test_host_gate_refuses_above_limit` (T-GATE-01): `hostgate.check(HostLimits(max_load1=-1.0))` reads the real host and raises `HostBusy`; the CLI `main([...])` with `--max-load 0` returns 3. No mock.
- `test_scaling_level_keeps_status_histogram` (T-GATE-02): `parse_oha` on a captured oha JSON with 200 and 429 → `statuses == {"200": n1, "429": n2}`.
- `test_level_marked_invalid_when_load_rises` (T-GATE-03): `classify_level(load_end=25.0, limit=20.0).valid is False`.

### `torviello-engine/services/engine/tests/contract/test_transport_limits.rs`

- `t_body_01_infer_accepts_body_under_configured_limit`: limit 16 MiB; 3.1 MB JSON tensor (shape [1, 786432]) → 200.
- `t_body_02_classify_multipart_accepts_large_png`: 3.1 MB PNG → 200.
- `t_body_03_over_limit_is_413_envelope`: limit 1 MiB; 1 MiB + 1 → 413, `content-type: application/problem+json`, top-level `code == "payload_too_large"`. Also rewrite the existing `a_json_body_over_the_extractor_limit_is_payload_too_large` (8 MiB limit, 2 MiB + 1 body), which this change makes pass with 200/4xx-from-handler: send `max + 1` instead.
- `t_cors_01_allowed_preflight_is_204_with_headers`: auth on; `Origin` allowed, `Access-Control-Request-Method: POST` → 204, ACAO equals the origin.
- `t_cors_02_bare_options_still_requires_auth`: no request-method header → 401.
- `t_cors_03_preflight_never_runs_a_handler`: a route-level counter (test router) stays 0.
- `t_cors_04_disallowed_origin_preflight_is_401`: F3.

### `torviello-engine/services/engine/src/asset/unit.rs`

- `t_hash_01_digest_impl_reports_hardware_on_capable_cpu`: on aarch64 macOS / x86_64 with SHA-NI, `announce_digest` emits `backend=hardware`.
- `t_hash_02_digest_matches_known_vectors_and_shasum`: "" and "abc" vectors; a 44.6 MB generated file compared with `shasum -a 256` output (process call, independent instrument).
- `t_hash_03_tampered_asset_fails_load`: F5.
- `t_cache_01_repeat_lookup_reads_no_file`: read counter (test-only hook on `AssetStore`) is 0 on the second `manifest()` call.
- `t_cache_02_commit_refreshes_entry`.
- `t_cache_03_out_of_band_manifest_edit_is_seen`: F4.
- `t_cache_04_out_of_band_removal_is_absent`: remove `manifest.json` and `model.pt` by hand; `is_ready` is false; a clone of the store sees the same cache.

### `torviello-engine/services/engine/src/api/classify/preprocess_tests.rs` (and `scaled_decode_tests.rs` if created)

- `t_dec_01_flag_off_is_bit_identical`: fixed JPEG set; tensor bytes equal a stored digest computed on today's code.
- `t_dec_02_flag_on_reduces_large_jpeg_only`: 1024² uses `path=scaled`; 224² uses `exact`.
- `t_dec_03_unsupported_formats_fall_back`: F7.
- `t_dec_04_top1_agreement_on_corpus`: runs only when `TORVIELLO_IMAGE_CORPUS` is set; asserts agreement ≥ `T_TOP1` (in the proof run it is set; CI skips by absence of data, not by `#[ignore]`).

### `torviello-engine/services/engine/tests/contract/test_tensor.rs` and `src/runtime/torchscript_tests.rs`

- `t_ten_01_validated_input_scanned_once`: counter on `all_finite` calls for one request == 1 for input (+1 output).
- `t_ten_02_non_finite_input_is_400`: F8.

### Log capture (same files as the emitters)

- T-LOG-01 `digest_impl` at startup; T-LOG-02 `asset_digest` fields; T-LOG-03 `cors_preflight`; T-LOG-04 `body_limit_exceeded`; T-LOG-05 `image_decode` — each asserts the event name, level and that no field contains a path or body bytes.

---

# Part 3: Solution designs

Designed on 2026-12-15 by three read-only passes over the source; nothing was built or run. Paths are under
`torviello-engine/services/engine/` unless stated. Line numbers are anchors; re-locate by symbol.

## Task 1 (W11): harness gate and status codes

- Reuse `benchlib/hostgate.py` (already used by `compete.py`, `campaign.py`, `levers.py`), not a new gate.
  `scaling.py` and `run.py` call `hostgate.check(HostLimits(max_load1=args.max_load, max_cpu_busy_pct=args.max_cpu_busy))`
  before starting the engine; `HostBusy` prints `host_gate refused …` and exits 3. The returned host record goes into
  `meta["host_gate"]`. The default load limit is 20 (the repository rule), not `HostLimits`' 5, because this
  evaluation measures the engine alone and the main run was valid at 12-14.
- Per level: read `os.getloadavg()[0]` after the measured window; `valid = load_end <= max_load`; invalid levels stay
  in `scaling.json` with `valid: false` and are drawn hollow in the charts and excluded from speedup.
- Status codes: in `concurrency()`, copy `report.get("statusCodeDistribution", {})` into the row as `statuses`
  before `parse_oha`. `LoadResult` is not changed (the competitive benchmark uses it).

## Task 2 (W1): body limit

```rust
// src/api/mod.rs, in router(), directly above the enforce_limits layer (~175)
use axum::extract::DefaultBodyLimit;
.layer(DefaultBodyLimit::max(max_body_bytes))
```

- `DefaultBodyLimit` is a request extension read at extraction time (`axum-core-0.5.6/src/ext_traits/request.rs:316-329`).
  `enforce_limits` already buffers to `max_body_bytes` and re-wraps the body keeping the extensions, so the two limits
  are equal and the extractor's can no longer fire. `max` is chosen over `disable` so that a cap survives if
  `enforce_limits` is ever moved.
- Routes fixed: `/infer`, `/tts`, `/tts/stream` (`Bytes`); `/classify`, `/detect`, `/stt` and their `/api/v1` twins
  (`Multipart`); `/models/{id}/download` (`Json`). Protobuf bodies (`wire::body`, `usize::MAX`) and `/ws/*` are unchanged.
- No decompression layer exists, so a decompressed body cannot exceed the cap today; if one is added it must sit
  outside `enforce_limits`.
- `T-LOG-04`: an `info` event `body_limit_exceeded` with `route` and `limit_bytes` at the two `PayloadTooLarge` returns.

## Task 3 (W2): preflight

```rust
// src/api/mod.rs: extract the header block of apply_cors (~331-348) unchanged
fn cors_headers(response: &mut Response, cors_origin: &str, origin: Option<&str>) { /* existing lines */ }

fn preflight(cors_origin: &str, request: &Request) -> Option<Response> {
    let origin = request.headers().get(ORIGIN)?.to_str().ok()?;
    if cors_origin.is_empty() || origin != cors_origin || request.method() != Method::OPTIONS
        || !request.headers().contains_key(ACCESS_CONTROL_REQUEST_METHOD) {
        return None;
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    cors_headers(&mut response, cors_origin, Some(origin));
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Some(response)
}
// in authorize_request: after the rate-limit check, before authenticate_request
if let Some(response) = preflight(&state.config.cors_allowed_origin, &request) {
    tracing::debug!(event = "cors_preflight", route = path, allowed = true);
    return response;
}
```

- After the rate limiter, so preflights stay throttled. An empty configured origin never matches.
- The branch returns from the outermost layer: no handler, `record_metrics`, `apply_cors` or `enforce_limits` runs,
  so preflights stop appearing in `http_requests_total`. That is intended and noted in the changelog.
- T-CORS-03 proves "no handler" without mocks: with auth on, send the preflight, then scrape `/metrics` (a public
  route) and assert there is no `path="/classify"` series, and no `x-request-id` on the 204.
- The contract test helper in `tests/contract/test_transport_limits.rs` gains an `auth: bool` parameter;
  with `auth_enabled: true` and no key configured, every non-preflight request gets 401.

## Task 4 (W3): hashing

- `Cargo.toml:26`: `sha2 = "0.10"` → `sha2 = "0.11"`. It resolves to 0.11.1, already locked (pulled by `lzma-rust2`
  and sqlx). It needs rustc 1.88, and the toolchain is 1.96.1.
- 0.11's output (`hybrid_array::Array`) has no `LowerHex`, so the formatting at `asset.rs:~296` changes:

```rust
use std::fmt::Write as _;
let digest = hasher.finalize();
let mut hex = String::with_capacity(71);
hex.push_str("sha256:");
for byte in digest.iter() { let _ = write!(hex, "{byte:02x}"); }
Ok((hex, size))
```

- Backend report for `digest_impl` (safe std macros, allowed under `unsafe_code = "forbid"`):

```rust
pub fn digest_backend() -> &'static str {
    #[cfg(target_arch = "aarch64")]
    if std::arch::is_aarch64_feature_detected!("sha2") { return "hardware"; }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if is_x86_feature_detected!("sha") && is_x86_feature_detected!("sse4.1") { return "hardware"; }
    "software"
}
```

  It mirrors sha2's private `cpufeatures` choice. It would misreport only under `--cfg sha2_backend="soft"`, which the
  event's doc comment says.
- Q1 first: `asset_digest` (debug, `model_id`, `bytes`, `micros`, `phase`) on 0.10, measured on E16. Stop the lever if
  the share is under 25%.
- Fallback (D2): `ring::digest::Context::new(&SHA256)` with the same hex loop. `ring` 0.17.14 is in the lock but would
  be a new direct dependency, so it needs preflight approval.

## Task 5 (W4): manifest cache

```rust
// src/asset.rs: AssetStore is Clone and shared as Arc<AssetStore>; the cache is shared across clones
#[derive(Debug, Clone, PartialEq)]
struct Stamp { asset_len: u64, manifest_len: u64, manifest_mtime: SystemTime,
               #[cfg(unix)] manifest_ino: u64, #[cfg(unix)] manifest_ctime: i64 }
#[derive(Debug, Clone)]
struct Cached { stamp: Stamp, manifest: Manifest }
// new fields on AssetStore
cache: Arc<RwLock<HashMap<String, Cached>>>,
#[cfg(test)] reads: Arc<AtomicUsize>,   // real counter of uncached reads, not a mock
```

`manifest(model_id)` flow:

1. Get `model_dir`, `symlink_metadata(asset)` (must be a file) and `metadata(manifest.json)`, and build the `Stamp`.
2. Under the read lock, if the stored stamp equals the current one, return a clone. That costs two `stat` calls and no
   read or parse.
3. Otherwise do today's read, parse and validate. On `Some`, insert, unless the manifest mtime is less than 2 s old.
   On `None`, remove the entry.
4. Any I/O error or a poisoned lock falls back to the uncached path. The cache never turns an error into success.

- `commit_inner` (~183) removes the entry after replacing the manifest. The inode changes on every commit, because
  commit renames the file into place.
- Test note: `src/asset/unit.rs:112` rewrites a manifest in place right after a commit. That is the same-second,
  same-length case, so T-CACHE-03 exercises it on purpose.

## Task 6 (W5): decode

- **Q2 instrumentation.** In `prepare_with_layout` (`api/classify/prepared.rs:~55-62`), time `decode_image` and
  `preprocessor.push` separately. Add `decode_us` and `resize_us` to `Prepared` and to the `prepare_done` event.
  `push` also covers the `to_rgb8` conversion for non-RGB8 input. `prepare_done` fires only when prepare slots are
  configured, so Q2 runs with `TORCH_PREPARE_SLOTS=4`, as Phase B already does.
- **Decode-dominant branch (D4).**
  - No pure-Rust reduced-scale decode is available. zune-jpeg 0.5.15 has a fixed 8x8 IDCT and no scale option, and
    `jpeg-decoder` is not in the registry.
  - The lever is the `turbojpeg` crate, which wraps libjpeg-turbo and supports 1/2, 1/4 and 1/8 scaling. It needs a C
    toolchain (cmake and nasm), which is preflight item 5.
  - Pick the largest factor whose output is still at least the model input on both sides, then run today's exact
    Triangle resize. Only JPEG with the flag on takes this path. PNG and anything turbojpeg refuses fall back (F7).
- **Resize-dominant branch (D4).**
  - The weights are already cached (`preprocess.rs:~190-210`). The cost is the vertical pass (`~140-150`): about
    4.6 taps per output, `u8→f32` multiply-add over full rows, about 3 M operations per channel at 1024².
  - Bit-identical options:
    1. A 256-entry `u8→f32` lookup table.
    2. Parallel output rows. Each output is independent, so results stay identical. It competes with intra-op
       threads, so measure it at E55 concurrency as well as at one client.
  - Both keep T-DEC-01 green.

## Task 7 (W6, W7): JSON tensors and fixed overhead

- **`/infer` path, in order.**
  1. Middleware: metrics, `no_store`, CORS, `enforce_limits` copy, rate mutex, JWT verify, `correlation_id` (a UUID).
  2. Admission.
  3. Hop 1, parse: `serde_json` to `Vec<f32>`, validate, then `all_finite`.
  4. Slot mutex.
  5. Hop 2, `guard.infer`: shape check, a second `all_finite`, `from_slice` copy, forward, output copy, output scan.
  6. Hop 3, envelope encode: a second UUID at `schemas/mod.rs:56`, then `serde_json::to_vec`.
  7. `tch::set_num_threads` runs on a hop only when adaptive threads are on (`pool.rs:313-319`). That is off by
     default, so it costs nothing in the measured runs.
- **Q3 instrumentation.** Debug events on each `step` (`step_us` with `name = parse | infer`), next to the existing
  `inference_timing`, which then covers only `encode`.
- **Ranked candidates, to be confirmed by Q3 and Q4 before any change.**
  1. Merge hops 1 and 2 into one blocking task on `/infer`. That saves one `spawn_blocking` round trip. The permit is
     already held, so there is no fairness change.
  2. Reuse the request's correlation id in the envelope instead of generating a second UUID.
  3. Make a single input finiteness scan, as in D5, below.
- **D5.** `TensorInput` gains `pub validated: bool`, with constructors `TensorInput::new` (false) and
  `TensorInput::validated` (true). All struct-literal sites change to `::new`, and the compiler finds every one:
  `batch.rs:362`, `detect/mod.rs:390`, `tts:134`, `stt:174`, `classify/prepared.rs:108`, `tensor/mod.rs:140` and
  `runtime/tests.rs`. Only `/infer` uses `::validated`. `torchscript.rs:~231` becomes
  `!input.validated && !all_finite(input.data)`. The output scan stays.
- **Q4 recipe.**
  1. Run `nm` on the release binary first. If it is stripped, rebuild once with `CARGO_PROFILE_RELEASE_STRIP=false`
     and `debug=1`, at `-j 2` under `nice`.
  2. With the harness driving E50 and then E33 at 4 clients, run `sample <pid> 10 -file q4-<row>.txt`.
  3. Take the top five from the "Sort by top of stack" section.
  4. Expect these frames: `jsonwebtoken`/`hmac`, `multer`, `serde_json::ser`, `prometheus::…with_label_values`,
     `uuid::v4`/`getentropy`, `malloc`.
- **Rule.** A fix ships only if it gains at least `T_STEP` on its own row.
