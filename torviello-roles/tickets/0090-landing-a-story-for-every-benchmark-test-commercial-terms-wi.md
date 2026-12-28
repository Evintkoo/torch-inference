+++
id = "0090"
title = "Landing: a story for every benchmark test, commercial terms with a contents list"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-28"
updated = "2026-12-28"
requirements = []
controls = []
depends_on = []
labels = ["landing", "docs", "design"]
+++
## Outcome

A reader sees at once how much faster each test is and why, and finds the commercial terms through a contents list.

## Acceptance

- [ ] each benchmark chapter's words and bars come from the report (LP-25)
- [ ] every cited license clause exists in LICENSE
- [ ] /benchmark/ opens at its top at every checked window size (LP-17)
- [ ] the landing CI job is green on the pull request

## Log

- 2026-12-28 — created
- 2026-12-28 — started
- 2026-12-28 — Owner asked for better storytelling in the throughput charts and for a terms page with a contents list. Found on the way: on some window sizes the live benchmark page opened on its first slide and skipped the heading and the tabs; fixed with a snap point at the top.
