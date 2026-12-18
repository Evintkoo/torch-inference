+++
id = "0055"
title = "Use free, openly licensed photography on the landing page"
status = "review"
priority = "P1"
owner = "engineer"
created = "2026-11-12"
updated = "2026-11-12"
requirements = ["PDL-013"]
controls = ["GOV-07", "GOV-09"]
depends_on = ["0054"]
labels = ["landing", "design", "licensing"]
+++
## Outcome

the page's hero, closing band and three middle sections carry real photographs under licenses that are safe for a commercial MIT-licensed product page, each recorded in a machine-checkable provenance manifest

## Acceptance

- [x] specification amended first (LP-16) and tests written RED-first (manifest test, image-slot tests)
- [x] every file under torviello-media/assets/landing has a manifest entry with an allowed license id
- [x] bun test src; test:interaction; typecheck; build
- [x] visual QA passes at 8 widths with 0px overflow
- [x] screenshots archived under evaluations/reports/2026-11-12-landing-licensed-imagery and viewed at desktop and phone

## Log

- 2026-11-12 — created from owner direction: 'kenapa ga pake free dan opensource images yang license-nya aman dipakai'
- 2026-11-12 — five CC0 Commons photographs graded to the brand duotone and wired in (hero, ledger, guarantees, proof, closing); provenance.json plus landing-provenance.test.ts; bun test src 112 pass, media test 5 pass, interaction 7 pass, typecheck and build ok, visual QA PASS at 8 widths; evidence in evaluations/reports/2026-11-12-landing-licensed-imagery/
