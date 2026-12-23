+++
id = "0084"
title = "Apply the Torviello website design to the landing page"
status = "review"
priority = "P2"
owner = "engineer"
created = "2026-12-23"
updated = "2026-12-23"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = []
labels = ["landing", "design"]
+++
## Outcome

The home page and a new commercial page follow the owner's design package as
Svelte components. Requirements:
torviello-landing/specifications/landing-torviello-design.md. Out of scope:
restyling beyond the shared tokens, nav and footer of the benchmark and docs
pages, and a rendered API reference page.

## Acceptance

- [x] TD requirements have tests and pass
- [x] typecheck, tests, build, interaction, integration and visual QA pass

## Log

- 2026-12-23 — created and started.
- 2026-12-23 — implemented. web tests 318 pass (the web/console react/jsx-dev-runtime error predates this), interaction 12 pass, integration 45 pass, typecheck and build ok, visual QA PASS at 8 widths, enforcer 539 passed 2 skipped. Not checked: Safari, Firefox, phones, screen reader, the clipboard buttons in a real browser. Open for the owner: publishing; removal of the unmounted earlier sections (HeroPanel, EngineView, RequestPath, SessionBand, CapabilityLedger, Guarantees, ProofBand, InstallBand, LicenseBand, lib/engine-model, engine-draw, engine-motion); a rendered API reference page; the design's benchmark explorer and docs layouts.
- 2026-12-23 — owner approved removing the earlier sections: deleted the 17 files no page imports, their tests, and the content and types only they used. web tests 234 pass (same web/console error), interaction 12, integration 45, typecheck and build ok.
- 2026-12-23 — owner direction: rebrand to the design package's mark everywhere (website, favicon, engine web UI, share image) and publish. Design tests 16 pass, web_ui contract tests 10 pass, enforcer 539 passed 2 skipped, landing tests pass apart from the earlier web/console error.
