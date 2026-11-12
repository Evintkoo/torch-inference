+++
id = "0054"
title = "Restore intentional imagery to the landing page"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-11-12"
updated = "2026-11-12"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = ["0053"]
labels = ["landing", "design"]
+++
## Outcome

the page is no longer a text wall: a hero visual, three audience photos and a closing image, sized and accessible, cohesive with the request path

## Acceptance

- [ ] specification amended first (LP-15) and tests written before the components
- [ ] bun test src
- [ ] test:interaction
- [ ] typecheck and build pass; visual QA passes at 8 widths with 0px overflow
- [ ] screenshots archived under evaluations/reports/2026-11-12-landing-imagery and viewed at desktop and phone

## Log

- 2026-11-12 — created
- 2026-11-12 — owner direction: 'banyak image, kok ga ada image sama sekali'. Spec amendment LP-15 written first; image-slot tests (Picture, Hero, Audience, Cta, LandingPage: width/height, alt, lazy vs one eager) added before the components
- 2026-11-12 — nano-banana generation blocked: gemini-3.1-flash-image and gemini-2.5-flash-image returned 429 RESOURCE_EXHAUSTED (free tier, ~17h reset). Fell back to two hand-authored SVG illustrations (request-path, result-horizon) plus the three board photos trimmed and converted to webp; prompts and provenance recorded in torviello-media/assets/landing/README.md
- 2026-11-12 — bun test src 107 pass; test:interaction 7 pass; typecheck clean; build ok; visual QA PASS at 8 widths (0px overflow, one h1, signal ok under reduced motion). First pass cropped two hero plates on phones at 16:10, fixed with a 2:1 slot and re-captured. Screenshots viewed at 1440 and 390/320/768; archived in evaluations/reports/2026-11-12-landing-imagery/
