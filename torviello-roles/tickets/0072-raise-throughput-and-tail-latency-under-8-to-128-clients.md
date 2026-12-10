+++
id = "0072"
title = "Raise throughput and tail latency under 8 to 128 clients"
status = "in_progress"
priority = "P1"
owner = "unassigned"
created = "2026-12-10"
updated = "2026-12-10"
requirements = ["RP-016", "ENG-022"]
controls = ["PERF-02"]
depends_on = ["0065"]
labels = []
+++
## Outcome

Plan torviello-bench/evaluations/plans/2026-12-10-throughput-under-concurrency.md is done: hypotheses H1 to H14 hold on evidence

## Acceptance

- [ ] H1 to H14 of the plan hold with run ids in proof.md
- [ ] fmt
- [ ] clippy on 1.96.1 and 1.100.1
- [ ] enforcer suite
- [ ] coverage >= 99% and CI green

## Log

- 2026-12-10 — created
