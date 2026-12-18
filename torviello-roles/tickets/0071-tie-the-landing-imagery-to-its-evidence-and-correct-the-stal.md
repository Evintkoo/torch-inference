+++
id = "0071"
title = "Tie the landing imagery to its evidence and correct the stale route facts"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-09"
updated = "2026-12-10"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = []
labels = ["landing", "design"]
+++
## Outcome

Owner direction 2026-12-09: improve landing page design. The hero photograph and the request path are one unit with the stage names in the first desktop viewport, the guarantees sit beside their photograph, the proof band draws one tally cell per benchmark test, and the ledger and hero copy match the engine README (detect, stt and tts are implemented)

## Acceptance

- [ ] bun run test
- [ ] test:interaction and typecheck pass in torviello-landing/web
- [ ] visual QA passes at 8 widths with 0px overflow
- [ ] landing-redesign.md carries the LP-18 amendment and AC rows
- [ ] evaluation report with screenshots archived
- [ ] enforcer suite and CI green

## Log

- 2026-12-09 — created
- 2026-12-09 — LP-18 implemented: hero path attached to the photograph, guarantees beside the photo, proof tally strip, ledger facts corrected. bun test 231 pass, interaction 14 pass, typecheck clean, build ok, visual QA PASS at 8 widths. Report: torviello-landing/evaluations/reports/2026-12-09-landing-evidence-imagery
- 2026-12-10 — evidence: Commit cad9762e on manual-review. Visual QA passed at all 8 widths; report and screenshots in torviello-bench/evaluations/reports/2026-12-09-landing-evidence-imagery; landing-redesign.md carries the LP-18 amendment and AC-LP-18a..g. Enforcer 423 passed. CI run 48393819693: all 14 jobs green, including web.
