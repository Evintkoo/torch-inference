# Benchmark Open Items Implementation Plan

Part 1 is this plan (a bounded admission wait queue in the engine, and a hard-capped container lane for the benchmark); Part 2 lists the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: use `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]` checkboxes.

**Status:** 🚧 WIP (tickets 0063 and 0065). Task 1 and 2 are DONE and proven: `src/runtime/pool.rs` (`admit_wait`), `src/config.rs` (`inference_queue_wait_ms`), `tests/unit/pool_wait.rs` (6 tests), H1 to H5 and F10 hold; fmt, clippy `-D warnings` and 331 workspace tests green. Task 3 to 5 (container lane) wait for a quiet host; disk is no longer the blocker (12 GiB free on the Mac after the approved `target/debug` delete; Docker images live in its own 27 GB disk image).

**Goal:** Remove the two things that stop the competitive benchmark from being fair and isolated: the engine answers 429 instantly where every rival queues, and a macOS process cannot be hard-capped to 2 vCPU and 4 GiB.

**Architecture:** (1) `InferencePool::admit` gains an optional bounded wait (`inference_queue_wait_ms`, default 0 = today's instant shed), so under closed-loop load the engine queues like its rivals while still shedding when the wait expires. (2) A Linux container lane runs the same harness inside Docker with `--cpus=2 --memory=4g`, so the cap is enforced by the kernel and not by trust.

**Tech Stack** (verified 2026-12-03 from `Cargo.lock`, `docker info`): Rust, tokio 1.54.1 (`Semaphore::acquire_owned` with `tokio::time::timeout`), axum 0.8.9; Python 3.12 harness; Docker Engine (version recorded by Task 3, daemon is stopped at planning time).

**Spec:** AC-ENG-28 and ENG-022 (bounded inference, 429 shed), AC-BENCH-02, AC-BENCH-08, AC-BENCH-09; parent plans `2026-12-03-competitive-cpu-benchmark.md` and `2026-12-03-engine-performance-optimization.md`.

## What the operator does

1. `just bench-compete` for the macOS lane (about 2 h, needs headroom, not silence).
2. `just bench-compete-container` for the capped Linux lane (about 2.5 h after the one-time image build of about 30 min). Time targets: image build under 40 min, a full run under 3 h.
3. Read `results.json` on the landing page; the container lane is the one whose caps are kernel-enforced.

## Logging and debugging

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `inference_wait_started` | debug | pool | route | per queued request, dev only |
| `inference_wait_expired` | info | pool | route, waited_ms | at most once a second (same limiter as shed) |
| `inference_shed` | info | pool | route | at most once a second (existing) |
| `container_lane_started` | info | harness | cpus, memory_gib, image_digest | once per run |
| `container_cap_check` | info | harness | observed_cpus, observed_mem_gib | once per run |

Production logs at info only and every failure is diagnosable from info: an expired wait names its route and wait time; a failed cap check names the observed and wanted cap. Redaction: no request content, filenames or raw errors. Dev and staging use debug with literal step names. Alert rule: `inference_wait_expired` above 1% of requests for 5 minutes. Runbook: raise `inference_permits` or lower load; if the cap check fails, the container run is invalid and is not reported. A test per event is listed in Part 2. Log lines are single-line JSON, capped at 2 KiB.

## Scope

In: the wait queue and its config, metrics and tests; the container lane (Dockerfile, driver, cap check, report merge). Out: ORT, mimalloc and the onnx format (profile-driven levers in the optimization plan), merge, push, production runs. Stack and versions below.

## Stack and versions

| Component | Version | Source |
|---|---|---|
| tokio | 1.54.1 | `Cargo.lock` |
| axum | 0.8.9 | `Cargo.lock` |
| libtorch | 2.15.0 | engine build |
| Docker Engine | recorded by Task 3 | `docker version` |
| Linux image base | `python:3.12-slim` digest recorded by Task 3 | Docker |

**Gaps this plan closes:** G1 the engine cannot queue, so it has no verdict above its permit count; G2 the 2 vCPU and 4 GiB cap is a harness rule on macOS, not a kernel limit.

## Alternatives considered

| Option | Verdict |
|---|---|
| Raise permits above the core budget to avoid 429 | Rejected: runs more concurrent forwards than the budget, favoring the engine |
| Unbounded queue | Rejected: unbounded memory and latency; ENG-022 requires bounded work |
| Always queue (no shed) | Rejected: breaks the existing 429 contract; wait stays opt-in and default 0 |
| macOS `taskpolicy` or `cpulimit` for isolation | Rejected: soft, not a hard cap, and not kernel enforced on Apple silicon |
| VM per contender | Rejected: heavier than a container with the same cap |

## Risks

| Risk | Pinned by |
|---|---|
| Default behavior changes | `T-Q-DEF-1`: with `inference_queue_wait_ms = 0` the 0060 shed tests pass unchanged |
| Waiters pile up past the bound | `T-Q-BOUND-1`: at most `max_queue_depth` waiters, extras shed at once |
| A waiter holds a permit forever | `T-Q-EXP-1`: a wait that expires returns 429 and leaves permits unchanged |
| Cancelled request leaks a waiter | `T-Q-CANCEL-1`: dropping the future releases its queue slot |
| Container cap not actually applied | `T-C-CAP-1` and fault F11: the in-container check reads the cgroup limits |
| Linux numbers mixed with macOS numbers | `T-C-LABEL-1`: results carry the lane name; the report never merges lanes into one verdict |

## Requirements

- **FR1** `inference_queue_wait_ms` MUST default to 0 and MUST keep today's instant 429 at 0.
- **FR2** With wait above 0 the pool MUST admit a waiter when a permit frees within the wait, else answer 429 `rate_limited` with `Retry-After`.
- **FR3** Waiters MUST be bounded by `max_queue_depth`; beyond it a request MUST shed at once.
- **FR4** Dropping a waiting request MUST free its slot.
- **FR5** The container lane MUST run every contender under `--cpus=2 --memory=4g` and MUST verify the cgroup caps before measuring.
- **FR6** Container results MUST be labelled with their lane and MUST NOT be combined with macOS results in one verdict.
- **NFR1** The wait queue MUST add no allocation on the admit fast path (the 0060 allocation budgets stay green).

## Acceptance: hypotheses and proofs

- **H1** With wait 0, behavior equals today. Experiment: run the 0060 shed suite. Observable: all pass. Falsified: any fails.
- **H2** With wait 200 ms and permits 1, a second request arriving while the first runs 50 ms succeeds instead of 429. Falsified: it gets 429.
- **H3** With wait 50 ms and a 500 ms first request, the second gets 429 after about 50 ms (within `T_WAIT_SLACK` = 50 ms), and permits are unchanged afterwards. Falsified: it waits longer or leaks a permit.
- **H4** With `max_queue_depth` = 2 and 5 concurrent waiters on a held pool, exactly 3 shed at once and 2 wait. Falsified: any other split.
- **H5** Under closed-loop load at concurrency 2 with permits 1 and wait 2000 ms, error rate is below `T_ERR` = 0.1%. Falsified: above.
- **H6** Inside the container, `/sys/fs/cgroup/cpu.max` reads 200000 100000 and `memory.max` reads 4294967296. Falsified: either differs.
- **H7** A contender that allocates beyond 4 GiB inside the container is killed and its cell recorded as failed, not ranked. Falsified: it is ranked.

**Thresholds:** `T_WAIT_SLACK` = 50 ms, `T_ERR` = 0.1%. Frozen now.

**Fault-injection matrix** (edit exactly one input, expect a named phase, status and exit code):

| Id | Edit | Expected |
|---|---|---|
| F10 | set `inference_queue_wait_ms` above its allowed maximum (10000) | config rejected, phase `config`, exit non-zero |
| F11 | start the container with `--cpus=4` | cap check fails, phase `cap_check`, run aborted |
| F12 | start the container with `--memory=8g` | cap check fails, phase `cap_check`, run aborted |
| F13 | wait 0 but the pool full | instant 429 with `Retry-After` |

Given/When/Then rows: Given permits 1 and wait 200 ms, When two requests overlap, Then both succeed (FR2, T-Q-2, H2). Given wait 50 ms and a long first request, When a second arrives, Then it gets 429 within 100 ms (FR2, T-Q-3, H3). Given the container lane, When the run starts, Then the cap check passes before any cell (FR5, T-C-CAP-1, H6). Principle: a check that cannot fail proves nothing; F11 and F12 prove the cap check can fail.

## Execution contract: one shot, nothing left open

**Preflight gate:** Docker Desktop installed and its daemon startable (`open -a Docker`), at least 10 GiB free inside Docker (checked with `docker system df` once the daemon runs), network for the base image and libtorch Linux archive, owner approval for the image build. If missing, print the list and stop. Nothing is built on a guess.

No stub, TODO, skip, xfail or "decide later". By-design limit stated with a reason: the container lane runs a Linux build of the engine, so its numbers rank contenders inside the container and say nothing about macOS. Thresholds `T_*` are frozen above and never edited. Done means proven: H1 to H7 hold on logged evidence, lint, typecheck and tests green. On failure: stop at the failing task, leave the tree and containers clean (`docker rm -f`), report the failing proof. Out of scope: merge, prod runs, later recurring runs.

## Global constraints

Rust builds `-j 2`, `nice -n 10`, one Cargo command at a time, 10 minute incremental limit; no mocks (real pool, real semaphore, real server); no `println` or `eprintln`; files at most 500 lines; conventional commits without attribution lines.

## Review focus

Attack first: the fast path of `admit` (no new allocation, same behavior at wait 0), cancellation safety of the waiter, and whether the container cap check can be fooled.

## Decisions (all settled)

- Wait is opt-in, default 0; the benchmark config sets it to 2000 ms for the engine contender only, and the report states it.
- Container lane results are a separate lane, never merged into the macOS verdicts.
- ORT, mimalloc and onnx stay profile-driven levers in plan 0065.

## File structure

| Source | Test |
|---|---|
| `src/runtime/pool.rs` (wait in `admit_wait`) | `tests/unit/pool_wait.rs` |
| `src/config/` (`inference_queue_wait_ms`) | `src/config/tests.rs` |
| `torviello-bench/benchmarks/container/Dockerfile` | `benchmarks/tests/test_container.py` |
| `benchlib/container.py` (driver, cap check) | `benchmarks/tests/test_container.py` |

## Tasks

### Task 1: Config field and pure wait logic

**Tests:** `T-Q-DEF-1`, `F10` config rejection. **Modifies:** `src/config/*`. **Interfaces:** `Config::inference_queue_wait_ms: u64` (0 to 10000, env `TORCH_INFERENCE_QUEUE_WAIT_MS`).

- [ ] Add tests (default 0, 10001 rejected); run, expect FAIL.
- [ ] Implement the field, env parsing and validation; run, expect PASS.
- [ ] Commit: `Add the inference queue wait setting, off by default (ticket 0065)`.

**Acceptance:** H1 (config part), F10.

### Task 2: Bounded wait in the pool

**Tests:** `T-Q-2`, `T-Q-3`, `T-Q-BOUND-1`, `T-Q-EXP-1`, `T-Q-CANCEL-1`, `T-Q-LOG-1`. **Modifies:** `src/runtime/pool.rs`, routes that call `admit`. **Interfaces:** `async fn admit_wait(&self, route: &'static str) -> AppResult<Admission>`; `admit` stays as the non-waiting path.

- [ ] Add tests; run, expect FAIL.
- [ ] Implement `admit_wait` (try_acquire first, then bounded waiter count, then `timeout(wait, acquire_owned)`); switch the five routes to it; run, expect PASS; run the 0060 suites.
- [ ] Commit: `Let the inference pool queue briefly before it sheds (ticket 0065)`.

**Acceptance:** H1 to H5, F13.

### Task 3: Container image and driver

**Tests:** `T-C-CAP-1`, `T-C-LABEL-1`. **Creates:** `benchmarks/container/Dockerfile`, `benchlib/container.py`. **Interfaces:** `build_image() -> str` (digest), `cap_check(container) -> Caps`, `run_lane(report) -> None`.

- [ ] Start Docker, record versions; add tests; run, expect FAIL.
- [ ] Write the Dockerfile (Linux libtorch, release engine, harness, rival envs) and the driver; run, expect PASS.
- [ ] Commit: `Add the capped container lane for the competitive benchmark (ticket 0063)`.

**Acceptance:** H6, F11, F12.

### Task 4: Run both lanes and merge reporting

**Creates:** lane label in `results.json` extras (separate file `results.container.json`). **Tests:** `T-C-LABEL-1`.

- [ ] Run the container lane; record run ids in the proof log; prove H5 and H7.
- [ ] Commit: `Record the container lane results (ticket 0063)`.

**Acceptance:** H5, H7.

### Task 5: Close out

- [ ] Run lint, typecheck, the engine and bench suites; update tickets 0063 and 0065 with evidence; do not merge or push.

**Acceptance:** all H and F ids hold.

## Part 2: test specification

- `tests/unit/pool_wait.rs`: `t_q_2_a_waiter_gets_the_permit_when_it_frees`, `t_q_3_a_waiter_sheds_when_the_wait_expires` (asserts elapsed within `T_WAIT_SLACK`), `t_q_bound_1_extra_waiters_shed_at_once` (5 callers, depth 2, expects 3 sheds), `t_q_exp_1_expiry_leaves_permits_unchanged`, `t_q_cancel_1_dropping_a_waiter_frees_its_slot`, `t_q_log_1_expiry_emits_one_info_event_per_second`. Helper `held_pool(permits, wait_ms)`; no mocks, a real `InferencePool`.
- `src/config/tests.rs`: `t_q_def_1_wait_defaults_to_zero`, `wait_above_ten_seconds_is_rejected`.
- `benchmarks/tests/test_container.py`: `test_cap_check_reads_cgroup_limits` (parses real cgroup text), `test_cap_check_rejects_four_cpus`, `test_cap_check_rejects_eight_gib`, `test_results_carry_their_lane_label`.
