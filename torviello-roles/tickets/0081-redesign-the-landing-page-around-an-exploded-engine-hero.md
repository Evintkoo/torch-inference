+++
id = "0081"
title = "Redesign the landing page around an exploded-engine hero and a seven-part story"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-22"
updated = "2026-12-23"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = []
labels = ["landing", "design"]
+++
## Outcome

Owner direction 2026-12-22 (shared design chat): a premium, near-black, engineering-first landing page. The hero is an interactive exploded engine whose four parts are the four request stages, and the page reads as what it is, how it works, what it serves, performance, install, operations, commercial licensing. Requirements: torviello-landing/specifications/landing-3d-redesign.md.

## Acceptance

- [x] LP3 requirements have tests and pass
- [x] bun test, typecheck, build, test:interaction, visual QA and integration suite pass in torviello-landing
- [x] screenshots reviewed at desktop and mobile widths

## Log

- 2026-12-22 — created
- 2026-12-22 — started. Baseline on origin/main before any change: test:interaction 11 pass, 4 fail (stale assertions about the pre-1.1.0 page); bun run test 333 pass, 1 fail, 1 error (web/console test picked up by the `src` filter without its React dependencies installed).
- 2026-12-22 — implemented. From web/: component and content suite 354 pass 0 fail; test:interaction 17 pass; typecheck clean; build ok (EngineView chunk 6.93 kB, 3.25 kB gzip); visual QA PASS at 8 widths. `bun run test` still reports the pre-existing web/console error. From the unit root: bun test --timeout 120000 tests/integration 45 pass (the SEO build exceeds the default 5 s hook timeout on a heavily loaded host). torviello-design tests 15 pass, torviello-roles and packaging tests 40 pass, roles check ok, ruff clean. The full enforcer pytest suite was stopped after about 11 minutes (host load about 100) and is NOT verified.
- 2026-12-22 — open for the owner: removal of the unmounted AudienceList, CtaBand, content/images.ts, lib/hero-* files and the three dependency; a commercial sales contact (none exists in the repository).
- 2026-12-23 — favicon fixed (the coarse trace was placed with the fine trace's scale, so it drew as a speck; rescaled, gradients moved to its coordinates, midnight ground added). CI gates that cover these files: contracts check current, status tester 73 checks 0 failures, packaging validate, ruff clean, full enforcer suite 497 passed 2 skipped, deploy build (bun install --frozen-lockfile, bun run build) ok. Also design tests 15 pass and integration 45 pass. The enforcer suite supersedes the earlier "not verified" note.
- 2026-12-23 — closed at the owner's request. Evidence: PR #59 merged into main, main CI and Deploy landing green, live site returned 200. Removal of the unmounted files and the three dependency is done in the follow-up PR (typecheck, build, interaction 17 pass, integration 45 pass). Screenshots and visual QA were run before merge. Still open with the owner: a commercial sales contact.
