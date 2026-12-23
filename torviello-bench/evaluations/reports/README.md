# torviello-bench/evaluations/reports

Part of **torviello-bench** — Performance benchmarking. Brand message: Measure execution without unsupported claims.

## Purpose

Dated evaluation reports and release decisions.

## Expected contents

Reports with command, scope, environment, metrics, and per-threshold outcomes.

## Validation

A named owner records the decision; unmet thresholds block release.

## Status

`2026-10-22-classify-cpu/` contains three raw runs, per-run summaries, an
aggregate analysis, and the limitations for the local CPU TorchScript profile.
No release decision is recorded.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
