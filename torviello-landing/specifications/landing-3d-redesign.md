# Landing redesign — the exploded engine

Copyright (c) 2026 Torviello.

**Unit:** torviello-landing
**Role:** engineer (ticket [0081](../../torviello-roles/tickets/0081-redesign-the-landing-page-around-an-exploded-engine-hero.md))
**Owner authority:** repository owner, 2026-12-22 (GOV-07.05 recorded change): a
premium, near-black, engineering-first page with an interactive 3D hero and a
complete story from product to commercial licensing.
**Supersedes, for `/` only:** LP-01's link list, LP-05 (audience rows),
LP-07 (closing band), LP-09 section order, LP-15, LP-16 and LP-18(a) hero
photograph, AC-LP-20a's hero-photograph fallback. Every other requirement,
including LP-19 to LP-23 and the truthfulness rules, stands.

## Requirements

Each requirement is tested by the check named in the last column.

| ID | Requirement | Check |
|---|---|---|
| LP3-01 | The page order MUST be: hero (what it is), session (how it works), capability ledger (what it serves), performance, install, operations, commercial licensing, footer. One h1, no h3. | `LandingPage.test.ts` |
| LP3-02 | The hero MUST draw an engine of exactly four separable parts, one each for Request, Admission, Model and Result, from data in a pure module. The same input MUST give the same faces. | `lib/engine-model.test.ts` |
| LP3-03 | Each stage MUST be a button that selects its part (`aria-pressed`); exactly one is selected. Left, Right, Home and End MUST move the selection and focus. Its contract fact and evidence are the ones in `pathStages`. | `RequestPath.test.ts`, `interaction.test.ts` |
| LP3-04 | The drawing MUST NOT need WebGL. It MUST be a 2D canvas; the four stages, facts and controls MUST work when the canvas cannot be drawn. | `EngineView.test.ts`, visual QA |
| LP3-05 | The parts MUST be separated or assembled by a button, and turned by a labelled range input, so every pointer action has a keyboard equivalent. | `EngineView.test.ts`, `interaction.test.ts` |
| LP3-06 | Under `prefers-reduced-motion: reduce` the engine MUST appear separated with no tween and the request signal MUST NOT animate. Otherwise the engine separates once on load and then moves only in answer to the visitor. | `lib/engine-motion.test.ts`, visual QA |
| LP3-07 | The drawing code MUST be a lazy chunk, at most 8 kB gzip, in a box whose size is reserved before it loads. The landing page MUST NOT load three.js or a hero image. | `tests/integration` build, visual QA |
| LP3-08 | At 1440x900 the four stage names MUST be inside the first viewport and, from 768px, each part MUST sit above its stage. | visual QA |
| LP3-09 | Materials, editorial paper and ink MUST be tokens owned by `torviello-design`. Text on paper MUST reach 4.5:1 and graphics 3:1. | `test_design_tokens.py` |
| LP3-10 | The performance section MUST be set on warm-white paper, keep the data flow of LP-17/LP-23, and state that the measured build is the TorchScript build with libtorch, not the download. | `ProofBand.test.ts`, `LandingPage.test.ts` |
| LP3-11 | Install MUST offer macOS, Linux and Windows as tabs, each with its own commands from `torviello-docs/docs/INSTALL.md`. Only macOS shows engine log lines. | `InstallBand.test.ts`, `interaction.test.ts` |
| LP3-12 | Operations MUST state the four local-by-default facts, how an operator checks a running engine, and per platform what has been verified, including what is still open. | `Guarantees.test.ts` |
| LP3-13 | Commercial licensing MUST state only what `LICENSE` and `COMMERCIAL_LICENSE.md` say and MUST link only to those files and `SECURITY.md`. No price, address or testimonial. | `LicenseBand.test.ts` |
| LP3-14 | Any width from 320 to 1536 MUST have 0px page overflow; the background is the near-black canvas token. | visual QA |

## Edge cases

- No 2D context: the canvas stays empty, the stage buttons and facts still work.
- The lazy chunk fails to load: the reserved box stays, the rest of the page works.
- Below 768px only the selected stage's fact is shown; the others remain in the
  document and appear when selected.
