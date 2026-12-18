+++
id = "0075"
title = "Inventory every engine process and measure its time, memory and CPU"
status = "review"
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
- 2026-12-15 — Rebuilt engine at 3ff20016 (release, --no-default-features --features torchscript, libtorch 2.15.0, 5m23s, sha256 ec57b66a...9144c17). Full run at load 12.4-14.5 (< 20): 63 Eval rows, all statuses as expected; workbook recalculates with 0 errors over 1145 formulas; 9 unit tests pass. Inventory citations independently re-checked: 167 OK, P164 corrected. Defects reproduced on HEAD: CORS preflight 401 without CORS headers (auth before CORS); axum 2 MiB extractor default refuses bodies below INFERENCE_MAX_BODY_BYTES (413 plain text on /infer, 400 on multipart). Report: torviello-bench/evaluations/reports/2026-12-15-engine-process-eval.
- 2026-12-15 — status -> review
- 2026-12-15 — Added Markdown tables, 9 charts (media/, PNG+SVG, embedded in a Charts sheet) and the scaling test (benchlib/process_eval/scaling.py: 8 routes x 1-64 clients via oha; 5 input-size sweeps). Scaling run started on owner request at load 54-75 (above the 2x CPU limit): throughput/speedup are lower bounds, RSS unreliable (fell below idle footprint); flagged in README. Workbook recalculates with 0 errors over 1341 formulas; 14 unit tests pass.
