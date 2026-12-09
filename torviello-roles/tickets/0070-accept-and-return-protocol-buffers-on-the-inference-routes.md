+++
id = "0070"
title = "Accept and return Protocol Buffers on the inference routes"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-09"
updated = "2026-12-09"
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
