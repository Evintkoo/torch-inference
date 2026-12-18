+++
id = "0052"
title = "Redo the landing page as an intentional request-path design"
status = "review"
priority = "P1"
owner = "engineer"
created = "2026-11-12"
updated = "2026-11-12"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = ["0049"]
labels = ["landing", "design"]
+++
## Outcome

the landing page reads as designed for an inference engine: one concept (the path of a request), every section answering one visitor question, every fact drawn from the engine contract, no invented numbers

## Acceptance

- [ ] specification amended first (GOV-07.05): LP-02/03/05/07/09/10 superseded, LP-13 added, decision recorded
- [ ] tests written RED first, then GREEN: bun test src and test:interaction
- [ ] typecheck and build pass; visual QA passes at 1536/1440/1280/1024/768/390/375/320 with 0px overflow and one h1
- [ ] screenshots archived with a report under torviello-landing/evaluations/reports/2026-11-12-landing-intentional-redesign/

## Log

- 2026-11-12 — created; owner direction (twice): "the design still not met", "the landing page still not working intentionally so please redo". Spec amendment (fourth round) written first in torviello-landing/specifications/landing-redesign.md
- 2026-11-12 — tests RED first (new HeroPanel/SessionBand/LandingPage/CapabilityLedger/Guarantees/AudienceList specs failed on missing modules), then GREEN: `bun test src` 82 pass, 1 fail (src/console/Button.test.tsx cannot resolve react; pre-existing, same on the untouched tree); `test:interaction` 7 pass / 0 fail; `bun run build` ok; `bun run typecheck` errors only in src/console (missing react types, pre-existing)
- 2026-11-12 — visual QA (dev server, single Chrome, 8 widths): overflow 0px everywhere, h1 = 1, rail and title gaps ok, signal animates / is off under reduced motion: VISUAL QA PASS. Screenshots + report: torviello-landing/evaluations/reports/2026-11-12-landing-intentional-redesign/. No performance numbers measured locally (owner constraint); proof band stays pending
