+++
id = "0089"
title = "Landing: morphing pictures, a page for every internal link, releases page, 1.3.0 figures"
status = "done"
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

The task pictures morph from input to output, every link inside the project opens
a page of the site, the releases have a page, and the performance section shows
version 1.3.0.

## Acceptance

- [x] TD-07 to TD-09 and LP-24 hold on the live site
- [x] the `landing` CI job is green on the pull request

## Log

- 2026-12-28 — created
- 2026-12-28 — Owner asked for the morph, dedicated pages for internal links as a rule, current benchmark figures, a clearer "no server" row, a better select field, a releases page with links, and a check of the landing page for mistakes.
- 2026-12-28 — Built and checked locally: web, interaction and integration tests, type check, build, and a browser pass at 1440, 1024 and 390 px without errors or sideways scroll.
- 2026-12-28 — status -> review
- 2026-12-28 — evidence: Merged in PR #72 (22e96e03). Live site checked in a real browser: 49 link targets, 48 pages, 0 broken, 0 missing anchors. The landing job on main is green.
