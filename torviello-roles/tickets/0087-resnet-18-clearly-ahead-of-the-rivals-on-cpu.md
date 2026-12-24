+++
id = "0087"
title = "ResNet-18 clearly ahead of the rivals on CPU"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-23"
updated = "2026-12-24"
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

- 2026-12-23 — created
- 2026-12-23 — started
- 2026-12-23 — 2026-12-23 owner direction: do both - fix ResNet-18 scaling from 1 to 2 clients, and spike INT8 / Apple GPU / Neural Engine. Baseline: 2026-12-17-competitive-cpu (engine 148.4 and 154.5 req/s; torch-raw 152.5 and 162.5).
- 2026-12-23 — 2026-12-23 spikes: forward is 8.0 of 9.2 ms; 2-client fix closed (2-core budget); INT8 fails parity; CoreML is the lead (timing not settled, host busy). Plan: 2026-12-23-engine-iteration-5-coreml.md, waits for owner approval.
- 2026-12-23 — 2026-12-23 owner approved the iteration 5 plan, including LOCAL-ONLY Neural Engine numbers from this Mac, fp16 on this path only, and separate rows. Task 1 waits for the S2 timing go/no-go (3x).
- 2026-12-24 — 2026-12-24 iteration 5 measured (LOCAL-ONLY, busy Mac): 10.2x and 11.7x the old engine, 1.8x and 1.9x FastAPI on the same CoreML options; parity 64/64, worst 0.0037. H3 and a quiet-host run are open.
- 2026-12-24 — 2026-12-24 merged as PR 68. Iteration 6 spike: jpeg-decoder rejected (scaled decode as slow as today's full decode); libjpeg-turbo 1.2x to 1.8x on photos under load, needs a C dependency; owner decision pending.
- 2026-12-24 — 2026-12-24 iteration 6 built and measured: 5 of 7 photos prepare 3.0x to 6.1x faster, two detailed ones 1.4x and 1.7x, so H1 (1.8x on all) and H5 are falsified as written. Parity 71/71. Off by default.
