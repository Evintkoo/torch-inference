+++
id = "0066"
title = "Remove the first-run artifact from the competitive benchmark and fix the engine-auth row"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-04"
updated = "2026-12-04"
requirements = ["RP-016"]
controls = ["PERF-06", "GOV-07", "GOV-09", "GOV-10"]
depends_on = ["0063"]
labels = ["benchmark"]
+++
## Outcome

Campaign 1 showed run 0 depressed in 27 of 72 cells (engine ResNet-18 c=2 57 vs 80 rps), which turned a 1.11x lead into p=0.075 and not a beat; and the engine-auth row failed every request because the load generator sent no token. A discarded burn-in run and a token-bearing client fix both, then the whole campaign is re-run and published; thresholds and the beat rule are unchanged. Plan: torviello-bench/evaluations/plans/2026-12-04-benchmark-burn-in-and-auth-row.md

## Acceptance

- [ ] B1 a burn-in run is measured and discarded for every contender before the 5 measured runs
- [ ] B2 the beat rule
- [ ] margin
- [ ] alpha
- [ ] p99 rule and run count are unchanged
- [ ] B3 the burn-in is reported in the protocol and the first campaign stays published as a record
- [ ] B4 the engine-auth row passes parity and completes every workload
- [ ] B5 a full re-run on a quiet host publishes a new report with the verdict table

## Log

- 2026-12-04 — created
- 2026-12-04 — started
- 2026-12-04 — 2026-12-04 root cause confirmed by an independent reviewer (run 1 depressed in 27 of 72 cells, none above; engine ResNet-18 c=2 57 vs 80 rps; p 0.0754 vs 0.0143 without it). Plan, spec (AC-BENCH-09 burn-in clause, feature scenarios), burn-in round, token on the handle (engine-auth parity and load pass, 401 without token) implemented test-first; 110 shared tests and 105 bench tests green. Full re-run started as report 2026-12-04-competitive-cpu.
