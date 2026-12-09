+++
id = "0070"
title = "Accept and return Protocol Buffers on the inference routes"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-09"
updated = "2026-12-10"
requirements = ["ENG-021"]
controls = ["API-01", "API-04", "GOV-08"]
depends_on = []
labels = ["engine", "contract"]
+++
## Outcome

Every inference route (/infer, /classify, /detect, /stt, /tts, /tts/stream and aliases) accepts a torviello.v1 protobuf body and, where it returns a structured result, returns a protobuf envelope when Accept prefers it, with results identical to the JSON/multipart path

## Acceptance

- [ ] cargo test --test protobuf passes (T-WIRE-02..07
- [ ] 09): each route equal on both wires
- [ ] invalid twins fail alike
- [ ] hand-encoded request accepted
- [ ] oversize 413
- [ ] api::wire unit tests pass (T-WIRE-01 negotiation table
- [ ] T-WIRE-08
- [ ] OpenAPI x-protobuf-message parity)
- [ ] contracts.py check
- [ ] enforcer suite
- [ ] clippy 1.96.1 and 1.100.1
- [ ] coverage >= 99%
- [ ] CI green on manual-review

## Log

- 2026-12-09 — created
- 2026-12-10 — CI run 48361280115 failed only the coverage job: 98.42% on Linux with every test passing. Cause: the job floated on stable (1.100.1), which counts more lines separately than 1.96.1, the toolchain the 99% gate was measured on (same code and tests: 99.39% on 1.96.1 macOS, 93.81% on 1.100.1 macOS). Fix: coverage job and the just recipe pinned to 1.96.1, and the job now lists uncovered lines. Run 48385146591 also exposed a real race (test_restart: a finished download read as ready, then model.interrupted after kill -9): the final state was visible in memory before it was stored. Fix: final states are saved while the job is locked; regression test a_settled_job_is_durable_before_any_reader_can_see_it failed 3/3 without the fix and passed 3/3 with it.
- 2026-12-10 — evidence: Commit f32e9cd8 on manual-review. Local: protobuf 6 passed and protobuf_errors 3 passed; workspace suite passed; clippy clean on 1.96.1 and 1.100.1; contracts.py check current; status_tester 73 checks 0 failures; enforcer 423 passed; coverage 99.39%. CI run 48393819693: all 14 jobs green, coverage 99.33% on Linux.
