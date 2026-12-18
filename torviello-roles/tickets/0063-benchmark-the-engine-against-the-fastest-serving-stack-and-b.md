+++
id = "0063"
title = "Benchmark the engine against the fastest serving stack and beat it"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-03"
updated = "2026-12-03"
requirements = ["RP-016", "ENG-022"]
controls = ["PERF-02", "GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10"]
depends_on = []
labels = ["engine", "performance"]
+++
## Outcome

On the same Apple M4 host and workload the engine is measured against TorchServe and a FastAPI plus torch and a FastAPI plus ONNX Runtime server and the raw runtimes; the fastest rival is named; the engine either beats it on throughput and p99 with output parity and non-overlapping run spread or the report says it does not and why. Results are labelled local-only (owner decision 2026-12-03); no runner claim. Plan: torviello-bench/evaluations/plans/2026-12-03-competitive-cpu-benchmark.md

## Acceptance

- [ ] H1 contenders and pinned versions recorded and every contender serves the same pinned model with output parity
- [ ] H2 the load generator is not the bottleneck and the host is quiet before every run
- [ ] H3 the fastest rival is identified from at least five interleaved runs with the spread retained
- [ ] H4 the engine beats the fastest rival on throughput and p99 with non-overlapping spread or the shortfall is reported with a profile
- [ ] H5 a speedup that fails the quality check is rejected
- [ ] fmt and clippy and workspace tests and the bench pytest suite and the enforcer pass

## Log

- 2026-12-03 — created
- 2026-12-03 — 2026-12-03 owner decisions: rivals = serving stacks (same model) AND raw runtimes; numbers come from this Mac and are labelled LOCAL-ONLY (not runner evidence, not for ticket 0061); the engine must beat the fastest rival. Plan and spec deltas written, nothing run: torviello-bench/evaluations/plans/2026-12-03-competitive-cpu-benchmark.md. Follow-up ticket 0064 covers detect, stt and tts.
- 2026-12-03 — 2026-12-03 owner: all models in scope (0064 folded in); wants the engine to win. Optimization plan written (ticket 0065): torviello-bench/evaluations/plans/2026-12-03-engine-performance-optimization.md. Landing report plain view is being rebuilt as a pitch-deck story.
- 2026-12-03 — started
- 2026-12-03 — 2026-12-03 harness built and tested: stats, host gate, load generator, parity gate (relative tol 5e-5), shared pipelines, 7 contender adapters (engine, engine-auth, fastapi-torch/ort, litserve, bentoml, torchserve), tuning, interleaved campaign, claim lint, fault matrix F1-F8 all trip, report generator validated by the landing parser, spec deltas AC-BENCH-08/09. Engine sheds with 429 when permits are busy; measured only up to its permit count (wait queue is lever for 0065). NOT DONE: tune + campaign on a quiet host (host load ~20 from another project's bun jobs); no results exist yet.
- 2026-12-03 — 2026-12-03 benchmark protocol shortened (concurrency 1 and 2, 2 s warmup, 10 s measure, 3-point tuning) and made a hard 2-core/4 GiB budget in the harness (memory cap fault F9); soak step added (60 s and 300 s at full load, engine vs fastest rival). Container lane (kernel-enforced caps) planned in plans/2026-12-03-benchmark-open-items.md and BLOCKED at preflight: disk 4.4 GiB free of 25 GiB needed. Unattended runner waits for load < 5 on the host (currently 45-90 from other projects).
