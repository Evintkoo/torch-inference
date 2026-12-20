+++
id = "0061"
title = "Decide the engine's global allocator from runner evidence"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-11-26"
updated = "2026-12-20"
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
- 2026-12-20 — 2026-12-20 decided from runner evidence (workflow allocator-ab run 50594114617, one ubuntu-latest runner, ABABAB): mimalloc p50 +0.0%, p99 +2.5%, throughput +0.1% all overlap (no claim), peak memory +19.4% worse, binary +1.3% worse. The system allocator stays; mimalloc remains an off-by-default feature.
- 2026-12-20 — started
- 2026-12-20 — evidence: allocator-ab run 50594114617 on main: no latency or throughput gain from mimalloc, +19.4% peak memory; the system allocator stays; see torviello-bench/evaluations/reports/2026-12-19-engine-iteration-4-proofs/README.md
