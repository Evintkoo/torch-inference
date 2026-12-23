# torviello-bench/evaluations

Part of **torviello-bench** — Performance benchmarking. Brand message: Measure execution without unsupported claims.

## Purpose

Evaluation plans, metrics, datasets, reports, and release decisions.

## Expected contents

A plan with measurable thresholds, a dated report, and finding-to-stage routing.

## Validation

Every critical requirement resolves to recorded evaluation evidence.

## Plans

- [plans/2026-12-03-competitive-cpu-benchmark.md](plans/2026-12-03-competitive-cpu-benchmark.md) — 📋 PLANNED (ticket 0063): same-host competitive CPU benchmark of the engine against TorchServe, FastAPI+torch, FastAPI+ONNX Runtime, LitServe and BentoML, and the bounded work to beat the fastest. Local-only; no result exists yet.
- [plans/2026-12-03-engine-performance-optimization.md](plans/2026-12-03-engine-performance-optimization.md) — 📋 PLANNED (ticket 0065): profile-driven rounds to make the engine beat the fastest rival on every required cell, with a regression guard and a stop rule. Runs after campaign 1.
- [plans/2026-12-15-engine-weak-point-improvements.md](plans/2026-12-15-engine-weak-point-improvements.md) — 📋 PLANNED (ticket 0076): fixes for the weak points in the 2026-12-15 per-process evaluation (body limit, CORS preflight, load hashing, catalog manifest reads, large-image decode, JSON tensor and small-request overhead), proven by a quiet-host before/after run.

## Reports

- [reports/2026-12-15-engine-process-eval/](reports/2026-12-15-engine-process-eval/README.md) — ticket 0075: 168-process engine inventory with the wall time, engine CPU and RSS of every externally reachable process (`engine-process-evaluation.xlsx`); harness `benchmarks/benchlib/process_eval`; ranked weak points in `performance-review.md`.

## Status

CPU classifier evidence is recorded in
`reports/2026-10-22-classify-cpu/`. The report is local CPU evidence, not a
release decision; competitor, GPU, and true cold-start measurements remain open.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
