+++
id = "0088"
title = "Release log on the landing page, fed by the release workflow"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-28"
updated = "2026-12-28"
requirements = []
controls = []
depends_on = []
labels = ["landing", "ci"]
+++
## Outcome

The home page lists the published releases and updates by itself after each release.

## Acceptance

- [ ] a finished Release run redeploys the page with the new version
- [ ] no release on the page is typed by hand

## Log

- 2026-12-28 — created
- 2026-12-28 — Built: releases.ts, sync-releases.ts, ReleaseLog.svelte, deploy-landing.yml triggers. Web tests and build pass locally; the triggers need a merge to main to be exercised.
- 2026-12-28 — Owner: the log is fully automatic. Releases without written notes now show engine pull request titles; no summaries are written by hand.
