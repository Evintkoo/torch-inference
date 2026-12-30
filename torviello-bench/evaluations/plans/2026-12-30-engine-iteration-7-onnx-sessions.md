# Engine Iteration 7 Implementation Plan: several ONNX sessions per model

Part 1 is the plan (a small pool of ONNX Runtime sessions in place of one locked session); Part 2 is the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]`.

**Goal:** Let an ONNX model serve two or more requests at the same time, so throughput rises beyond one client.

**Architecture:** Today `OnnxModel` holds one `Mutex<Session>`. It will hold a short list of equal sessions. A request takes a
free one, or waits until one comes back. Nothing above `runtime/onnx.rs` changes.

**Tech Stack:** Rust 1.96, `ort` 2.0.0-rc.15 (already used), Python 3.12 harness. No new dependency. Verified 2026-12-30.

**Spec:** ticket 0091; owner direction of 2026-12-30 ("continue the optimization").
Evidence: `../reports/2026-12-30-onnx-sessions-proofs/spikes/`.

**Status:** ✅ DONE on 2026-12-30 (owner approved the same day); H1 holds with no margin, H2 falsified, see `../reports/2026-12-30-onnx-sessions-proofs/README.md`

## What the operator does

Nothing for CoreML: it uses two sessions. For the CPU, set `inference_onnx_sessions = 2` together with
`inference_intra_threads` (cores divided by sessions), restart, and check the memory. Setting `1` restores today's behavior.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `onnx_sessions_ready` | info | `runtime/onnx.rs` | `model_id`, `backend`, `sessions`, `load_ms` | once per load |

Never logged: paths, raw runtime errors, content. Runbook: throughput flat above one client and `sessions` = 1 means the setting is off.

## Scope

In: every task on the ONNX path, CPU and CoreML. Out: TorchScript (it has no such lock), batching, admission, merge, release.
The published CPU benchmark does not change: it measures TorchScript.

### Gaps this plan closes

Release packages read ONNX only, so every package user gets one inference at a time per model.

## Alternatives considered

| Option | Verdict |
|---|---|
| Remove the lock | rejected: `ort` documents crashes and memory corruption |
| Batch waiting requests | rejected earlier for two cores; the CoreML graph is fixed to one image |
| One session per permit | rejected: 10 copies of the weights by default |
| Two sessions by default on CPU too | rejected: no gain at the default thread count, and more memory |
| Small pool, 2 on CoreML, 1 on CPU, configurable | **chosen** |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| Memory grows with each session | CPU default stays 1, limit of 16 | H5 |
| **No real gain on the Neural Engine** (the spike did not repeat) | if H1 fails, the CoreML default is 1 as well | H1 |
| A panic loses a session and later requests wait forever | the session goes back in `Drop` | T-SES-3 |
| Two CoreML loads race on the cache | sessions are built one after another | T-SES-4 |

## Requirements

- FR-1 A session MUST never run two requests at once.
- FR-2 `inference_onnx_sessions` MUST accept 0 to 16; 0 (default) means 2 on CoreML and 1 on the CPU.
- FR-3 The count MUST NOT exceed `inference_permits`: more could never be used.
- FR-4 If any session cannot be built, the load MUST follow today's rule (refuse, or fall back to the CPU).
- FR-5 With one session, outputs MUST be equal bit for bit to today's.

## Acceptance: hypotheses and proofs

Old and new binaries are built from the same commit base with the same features and run interleaved, 5 rounds.

| Id | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | CoreML over HTTP gains at least `T_ANE` at 4 clients | old and new at 1, 2, 4, 8 clients | the median ratio is lower, or runs overlap |
| H2 | CPU gains at least `T_CPU` at 2 clients on the same 2 cores | 1 session of 2 threads against 2 sessions of 1 | the median ratio is lower, or runs overlap |
| H3 | One client is not slower with default settings | same runs, 1 client, CPU and CoreML | separated SLOWER after the skill's recheck |
| H4 | Answers do not change | 64 corpus images, 1 against 2 sessions, 8 clients | CPU: one bit differs. CoreML: a score differs by more than 0.01 |
| H5 | A second ResNet-18 session adds at most `T_MEM` | memory of a fresh engine with 1 and 2 sessions, after 200 requests | more |

| Threshold | Value | Frozen |
|---|---|---|
| `T_ANE` | 1.3 | on approval |
| `T_CPU` | 1.3 | on approval |
| `T_MEM` | 120 MB | on approval |

### Fault-injection matrix

| Id | Edit exactly one input | Expect |
|---|---|---|
| F1 | `inference_onnx_sessions = 17` | startup refused, configuration error |
| F2 | the inference panics while it holds a session | the next request is served |
| F3 | CoreML cannot build a session, fallback `fail` | load refused; with fallback `cpu`, one CPU session |

### Given / When / Then

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| 2 sessions | 2 requests at once | both run at the same time | FR-1 | T-SES-1 |
| 2 sessions | a third request | it waits, then runs | FR-1 | T-SES-2 |
| permits 1, sessions 0 | CoreML load | 1 session | FR-3 | T-SES-5 |

## Execution contract: one shot, nothing left open

**Preflight gate:** owner approval of this plan; 10 GB of free disk for one Rust target folder; host gate for timing
load1 <= 5 and CPU busy <= 40%, checked before every cell, on AC power.

**Rules:** no stub, TODO or skipped test; thresholds are never edited; every hypothesis gets a verdict. A busy host gives "not settled",
never a looser gate. On failure: stop, leave the tree clean, report the log. Out of scope for the run: push, merge, release.

## Global constraints

`unsafe_code = forbid` stays. Files stay under 500 lines. One Cargo command at a time, `-j 2`, `nice -n 10`.

## Review focus

Can a session be lost or used twice? Can a waiting request hang? Does the default change memory for anyone not using CoreML?

## Decisions (settled once this plan is approved)

CoreML 2, CPU 1, key `inference_onnx_sessions`, limit 16.

## File structure

| Source | Test |
|---|---|
| `src/runtime/sessions.rs` (new) | `src/runtime/sessions_tests.rs` |
| `src/runtime/onnx.rs`, `src/runtime/loader.rs`, `src/config/perf.rs` | their existing tests |

## Tasks

### Task 1: The pool

**Tests:** T-SES-1 to T-SES-3. **Creates:** `sessions.rs`. **Interfaces:** `Pool<T>::new(Vec<T>)`, `Pool<T>::take(&self) -> Taken<'_, T>` (returns on drop).

- [ ] Tests first; FAIL; implement; PASS. Mutate the return in `Drop` once and see T-SES-3 fail.
- [ ] Commit `feat(engine): add a pool that lends out ONNX sessions`

**Acceptance:** F2.

### Task 2: Config and wiring

**Tests:** T-SES-4 to T-SES-7. **Modifies:** `onnx.rs`, `loader.rs`, `perf.rs`, `default.toml`, config schema, `CONFIGURATION.md`.

- [ ] Tests first; FAIL; implement; PASS. Commit `feat(engine): serve an ONNX model from several sessions`

**Acceptance:** H4, F1, F3.

### Task 3: Measure and report

- [ ] Runs for H1, H2, H3, H5; gates (fmt, clippy, tests, coverage at 99% in CI, bench pytest, rules).
- [ ] Set the CoreML default to 1 if H1 is falsified. Commit `docs(bench): record iteration 7`

**Acceptance:** H1, H2, H3, H5.

## Rollout and rollback

Roll back by setting `inference_onnx_sessions = 1`. No data or format changes.

## Part 2: test specification

- **T-SES-1** `two_holders_overlap`: two threads meet at a barrier while each holds an item.
- **T-SES-2** `a_third_taker_waits_for_a_return`: it gets an item only after one is dropped.
- **T-SES-3** `a_panic_returns_the_item`: a panicking holder, then `take` succeeds.
- **T-SES-4** `every_session_gives_the_same_answer`: demo model, 1 and 2 sessions, equal bits on the CPU.
- **T-SES-5** `the_count_follows_the_backend_and_the_permits`: 0 gives 2 on CoreML and 1 on the CPU, never above the permits.
- **T-SES-6** `more_than_sixteen_is_refused`: configuration error.
- **T-SES-7** `a_failed_session_refuses_or_falls_back`: both fallback policies.
