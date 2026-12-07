+++
id = "0064"
title = "Extend the competitive benchmark to detect and stt and tts"
status = "backlog"
priority = "P2"
owner = "engineer"
created = "2026-12-03"
updated = "2026-12-03"
requirements = ["RP-016"]
controls = ["PERF-02"]
depends_on = ["0063"]
labels = ["engine", "performance"]
+++
## Outcome

The competitive CPU benchmark of ticket 0063 covers /detect and /stt and /tts with equivalent pinned models on every contender. Out of the first slice because rival servers need a model of the same task and an output parity check per task.

## Acceptance

- [x] Equivalent pinned models and a parity check exist per route
- [ ] The same contenders are measured on each route with the same protocol

## Log

- 2026-12-03 — created
- 2026-12-07 — harness half done (Task 5 of the round 2 plan). Registry facts: W4 /detect (`engine-demo-detector`), W5 /stt (`engine-demo-stt`) and W6 /tts (`engine-demo-tts`) already existed in `workloads.py` with a pinned TorchScript asset (digest in `fixtures/models/manifest.json`) and an ONNX export, and all six contenders (engine, engine-auth, fastapi-torch, fastapi-ort, litserve, bentoml, torchserve) already serve the three routes through `path_for`. The gap was the gate: `faults._tamper` only flipped a float score in (0,1), so a perturbed /stt transcript or /tts audio could not be injected. Now it flips one score, one transcript character or one PCM sample, and `faults.run_all` has F9 (/detect), F10 (/stt), F11 (/tts) rows, each expecting `parity reject`. Tests: `torviello-bench/benchmarks/tests/test_routes_detect_stt_tts.py`. Spec: AC-BENCH-10 and three feature scenarios. Blockers per route and contender: none (no new asset or dependency was needed). The 5-run campaign for W4..W6 (`campaign --workloads w4-detect w5-stt w6-tts`, after `tune` covers them) is not run yet; it needs a quiet host.
- 2026-12-07 — The detect/stt/tts cells are part of lever-campaign 2026-12-08-lever-campaign (every contender, burn-in plus 5 interleaved runs). It is waiting on the host gate (AC power, load1 below 5, CPU busy below 40 percent), so the second acceptance line stays open until it finishes. Closes with the run id.
