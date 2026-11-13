+++
id = "0057"
title = "Persist acquisition history, export telemetry, and re-evaluate speech"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-11-13"
updated = "2026-11-13"
requirements = ["ENG-005", "ENG-018", "ENG-021"]
controls = ["GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10", "GOV-13"]
depends_on = ["0056"]
labels = ["engine", "persistence", "telemetry"]
+++
## Outcome

Owner direction 2026-11-13 ("do it based on best practices"): continue the
engine toward completeness. Goal: durable acquisition history and bounded audit
storage on embedded SQLite, optional OTLP export that never blocks requests,
and an honest decision on WebSocket and speech. Architecture: the existing
`AuditStore` pool gains a forward-only migration, a job-history table, restart
recovery, and a size cap; telemetry sits behind the `telemetry` feature and a
config switch that is off by default. Tech stack: Rust 2024, sqlx 0.9 (sqlite,
WAL), opentelemetry 0.31 (versions verified against `Cargo.lock`, 2026-11-13).
Spec: domain INV-41 (restart reconstructs state from durable descriptors and
managed assets), ENG-005, ENG-018, ENG-021; otherwise derived from this
conversation.

## Acceptance

- [ ] H1 A job's final state survives a kill -9 and restart of the real process.
- [ ] H2 A job that was in flight at the crash is reported `failed` with `model.interrupted` after restart, never `downloading`.
- [ ] H3 The store stays under `max_size_bytes` and `retention_max_age_days` by deleting the oldest rows; a pending audit row is never deleted.
- [ ] H4 A corrupt database file and a read-only directory fail startup closed with an error, not a panic and not a silent in-memory fallback.
- [ ] H5 With telemetry on, one request produces a span at a real loopback OTLP receiver carrying the request correlation id as attribute and the W3C `traceparent` trace id; no content, filenames, or raw errors appear in the exported body.
- [ ] H6 With the exporter pointed at a dead port, requests still succeed within the normal latency class and the engine does not crash.
- [ ] WebSocket and speech each end in a recorded decision with reason.
- [ ] fmt, clippy --all-features, workspace tests incl. torchscript, contract check, scoped pytest, roles check pass.

## Plan

Fault-injection matrix (one input edited each): F1 garbage bytes in the db file;
F2 db directory mode 0555; F3 kill -9 during a held download; F4 OTLP endpoint
on a closed port; F5 db grown past the cap; F6 trace header malformed (must be
ignored, request still served).
Preflight gate: network not needed except crate fetch; free disk over 5 GiB;
host load under 20; libtorch from ticket 0056 for the torchscript run.
Execution contract: no stubs, no deferred spikes; by-design limits recorded as
BLOCKED with a reason; stop at a failing task, leave the tree clean.
Tasks (test-first, one commit each): 1 persistence (H1-H4, F1-F3, F5); 2
telemetry (H5, H6, F4, F6); 3 WebSocket decision; 4 speech decision; 5 docs and
verification.

## Log

- 2026-11-13 — created from owner direction
- 2026-11-13 — Task 1 done (H1-H4, F1, F2, F3, F5): migration 0003 acquisition_job; AuditStore gains save_job, latest_job, restart recovery in one transaction (in-flight jobs become failed model.interrupted), retention that never deletes pending audit rows or active jobs, size cap (max_size_bytes) deleting oldest settled rows in small batches then VACUUM; acquisition jobs persisted at start, downloading, verifying and the end, status() falls back to history after restart. Tests: 11 store tests (real SQLite files incl. corrupt file and 0555 directory) and 3 real-process tests (kill -9 then restart keeps the ready job and its task id; seeded in-flight job reported interrupted; corrupt db stops startup). Verified: clippy --all-features -D warnings clean, cargo test --workspace --locked green, torchscript+persistence green.
- 2026-11-13 — Task 2 done (H5, H6, F4, F6): telemetry module (OTLP/HTTP JSON traces and metrics via opentelemetry-otlp 0.31, batch export on background threads, enabled only by TORCH_OTLP_ENDPOINT, malformed endpoint stops startup), W3C traceparent parent extraction (garbage ignored), span attributes limited to method, route template, status, engine.correlation_id. Real-process tests against a real loopback OTLP receiver: span lands in the caller's trace with parent span id and correlation id, no query/token text exported, metrics exported, malformed traceparent still served, dead collector port never fails or stalls 20 requests, off by default. clippy --all-features clean; workspace tests and torchscript+persistence+telemetry tests green. cargo-audit not run locally (not installed); CI dependency-audit job covers the new crates.
