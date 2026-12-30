+++
id = "0091"
title = "ONNX models serve more than one request at a time"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-30"
updated = "2026-12-30"
requirements = []
controls = []
depends_on = []
labels = []
+++
## Outcome

Not recorded yet.

## Acceptance

- [ ] Not recorded yet.

## Log

- 2026-12-30 — created
- 2026-12-30 — started
- 2026-12-30 — 2026-12-30 spikes: one ONNX session per model runs one request at a time. CPU on 2 cores: 84 against 51 images/s with two sessions; Neural Engine gain did not repeat. Plan 2026-12-30-engine-iteration-7-onnx-sessions.md waits for owner approval.
- 2026-12-30 — 2026-12-30 owner approved the plan. Built and tested (268 unit tests, contract and integration tests, clippy); H4 and H5 hold: 1536 of 1536 answers equal, a second session adds 45 MB on the CPU and 0 on CoreML. Old binary c20c96a3, new c5414535. H1 to H3 wait for a quiet host.
- 2026-12-30 — 2026-12-30 measured, 5 interleaved rounds: CoreML 1.15x, 1.30x and 1.45x at 2, 4 and 8 clients (H1 holds with no margin), CPU on 2 cores 1.19x (H2 falsified), one client no slowdown found. CI (torchscript, coverage) is open until pushed.
