+++
id = "0076"
title = "Fix the engine weak points found by the per-process evaluation"
status = "ready"
priority = "P2"
owner = "engineer"
created = "2026-12-15"
updated = "2026-12-15"
requirements = []
controls = []
depends_on = ["0075"]
labels = ["bench", "performance", "engine"]
+++
## Outcome

The body limit, CORS preflight, model-load hashing, catalog manifest reads, large-image decode, JSON tensor and small-request overheads are fixed or ruled out by spike, proven by a quiet-host before/after evaluation with no row regressing (plan torviello-bench/evaluations/plans/2026-12-15-engine-weak-point-improvements.md)

## Acceptance

- [ ] H1-H9 of the plan hold with run ids in the proof log
- [ ] cargo test
- [ ] clippy on all feature sets
- [ ] coverage >= 99 percent and bench pytest are green
- [ ] No evaluation row regresses beyond its frozen A/A band

## Log

- 2026-12-15 — created
- 2026-12-15 — Created from the 2026-12-15 evaluation. Review: torviello-bench/evaluations/reports/2026-12-15-engine-process-eval/performance-review.md (W1-W11; code claims independently checked, 9 of 9 held with 3 corrections; sha2 0.10.9 runs software SHA-256 on aarch64, sha2 0.11 already in Cargo.lock). Plan: torviello-bench/evaluations/plans/2026-12-15-engine-weak-point-improvements.md. Not started.
