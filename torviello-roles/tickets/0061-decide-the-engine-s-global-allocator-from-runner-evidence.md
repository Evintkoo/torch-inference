+++
id = "0061"
title = "Decide the engine's global allocator from runner evidence"
status = "blocked"
priority = "P2"
owner = "engineer"
created = "2026-11-26"
updated = "2026-11-26"
requirements = ["ENG-022"]
controls = ["PERF-02"]
depends_on = ["0060"]
labels = ["engine", "performance"]
+++
## Outcome

The engine keeps the system allocator or switches to mimalloc (or jemalloc) on the evidence of performance-cpu runner reports, before and after on the same runner, never on local timings. A swap keeps unsafe_code = forbid in the engine crate, keeps every output bit-identical, and states the binary-size and RSS change.

## Acceptance

- [ ] Baseline and candidate performance-cpu runner reports (p95, p99, throughput, peak RSS, binary size) on the same runner are recorded with run ids
- [ ] The decision is recorded with its thresholds, frozen once from the first runner run
- [ ] If swapped: workspace tests, the allocation budgets of ticket 0060, and the differential tests stay green

## Log

- 2026-11-26 — created
- 2026-11-26 — status -> ready
- 2026-11-26 — blocked: no performance-cpu runner access from this host; an allocator swap is unprovable without runner timings (owner rule 2026-11-12: no local wall-clock as evidence). Raised by ticket 0060 Task 8.
- 2026-11-26 — repaired the acceptance list, which the CLI had split at commas
