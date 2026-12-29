+++
id = "0090"
title = "Landing: a story for every benchmark test, commercial terms with a contents list"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-28"
updated = "2026-12-30"
requirements = []
controls = []
depends_on = []
labels = ["landing", "docs", "design"]
+++
## Outcome

A reader sees at once how much faster each test is and why, and finds the commercial terms through a contents list.

## Acceptance

- [x] each benchmark chapter's words and bars come from the report (LP-25)
- [x] every cited license clause exists in LICENSE
- [x] /benchmark/ opens at its top at every checked window size (LP-17)
- [x] the landing CI job is green on the pull request

## Log

- 2026-12-28 — created
- 2026-12-28 — started
- 2026-12-28 — Owner asked for better storytelling in the throughput charts and for a terms page with a contents list. Found on the way: on some window sizes the live benchmark page opened on its first slide and skipped the heading and the tabs; fixed with a snap point at the top.
- 2026-12-29 — Forced CPU run with engine 1.3.0 finished (2026-12-29-competitive-cpu-forced): rounds differ by 29% against 2.5% on 2026-12-17, ResNet-18 not settled; not recommended for the site, owner decides.
- 2026-12-30 — Benchmark data now comes from the 1.3.0 run 2026-12-28-competitive-cpu (11 of 12 tests beat, 5 clean rounds). Fixed two harness defects: resume measured finished rounds again, and fault check F3 did not load the cores.
- 2026-12-30 — status -> review
- 2026-12-30 — evidence: PR #73 merged and live, main CI green; report torviello-bench/evaluations/reports/2026-12-28-competitive-cpu/results.json
