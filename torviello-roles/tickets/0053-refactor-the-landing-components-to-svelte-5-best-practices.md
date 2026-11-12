+++
id = "0053"
title = "Refactor the landing components to Svelte 5 best practices"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-11-12"
updated = "2026-11-12"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = ["0052"]
labels = ["landing", "refactor"]
+++
## Outcome

the landing components follow one documented structure (typed content module, ui/layout/sections, scoped styles, one link helper) with the rendered output unchanged

## Acceptance

- [ ] characterization first: LandingPage.test.ts and 8-width baseline screenshots captured before the move
- [ ] bun test src
- [ ] test:interaction
- [ ] typecheck and build green; src/console excluded and covered by root npm test
- [ ] screenshots at 8 widths match the baseline within tolerance; visual QA passes

## Log

- 2026-11-12 — created
- 2026-11-12 — owner direction: 'landing page componentnya kok masih ga best practices ya'. Spec amendment LP-14 (structure) written in landing-redesign.md; characterization baseline = LandingPage.test.ts (unchanged, green throughout) plus 8-width screenshots captured pre-refactor
- 2026-11-12 — adopted ui/layout/sections + content/ + lib/link.ts; copy and URLs moved to typed content modules (satisfies, readonly); Button owns anchors and external rel; TerminalWindow/InstallBand extracted; four global CSS files replaced by scoped styles + tokens.css + base.css
- 2026-11-12 — src/console is the React demo required by the root package.json test script and README; react is a root dependency (not installed here). Kept, excluded from the unit's bun test (--path-ignore-patterns) and tsc, documented in README
- 2026-11-12 — bun test src 98 pass 0 fail; test:interaction 7 pass; typecheck clean; build ok; visual QA PASS at 8 widths; magick compare -fuzz 3% vs pre-refactor: 0 differing pixels at 1536/1440/1280/1024, ~36-60 px at 768 and below (the travelling signal dot); torviello_roles check ok: 52 tickets
