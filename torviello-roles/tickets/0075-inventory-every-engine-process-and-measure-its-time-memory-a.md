+++
id = "0075"
title = "Inventory every engine process and measure its time, memory and CPU"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-15"
updated = "2026-12-15"
requirements = []
controls = ["GOV-09", "GOV-10"]
depends_on = []
labels = ["bench", "evaluation"]
+++
## Outcome

An Excel workbook in torviello-bench/evaluations/reports lists every engine process with its source, and the measured wall time, engine CPU and RSS of each externally reachable process on the current engine build

## Acceptance

- [ ] Every inventory row maps to an Eval ID or a stated reason it is not measured (unit test)
- [ ] Workbook recalculates with zero formula errors
- [ ] Measured on a binary built from the reported revision with host load under 2x logical CPUs

## Log

- 2026-12-15 — created
- 2026-12-15 — Harness torviello-bench/benchmarks/benchlib/process_eval added (run, sampler, inputs, mapping, workbook, report); 9 unit tests pass (tests/test_process_eval.py). 168-process inventory derived from services/engine/src. Found: prebuilt target/release binary is stale (Dec 4); torch 2.8 libs segfault the 2.15-built binary on unload (ABI mismatch, not an engine bug); axum 2 MiB extractor default caps /infer (413 plain text) and multipart (400 invalid_input) below INFERENCE_MAX_BODY_BYTES. Measurement deferred: host load 65-100 on 10 CPUs (> 2x limit); owner chose to wait for a quiet host and rebuild HEAD.
