# Landing intentional redesign (ticket 0052)

Date: 2026-11-12. Owner direction: "the design still not met", "the landing page still not working intentionally so please redo".

## Concept

One idea, the path of a request. An inference engine is a pipeline, so the page is composed as one: the hero is a left-aligned display promise beside the body and actions, with the four-stage request path (Request, Admission, Model, Result) beneath it; each following section answers one visitor question.

| Section | Question | Visual device |
|---|---|---|
| Hero + path | What is it? | oversized h1, one orange full stop, a line with nodes and one travelling signal |
| A real session | Does it run? | the documented session next to its event fields |
| What it serves | What can it do today? | a ledger: route, purpose, Implemented / In the contract |
| Local by default | Can I trust it on my machine? | four statements with contract evidence |
| Numbers, not claims | How fast? | empty measurement scales, pending |
| Start where you are | Is it for me? | three typographic rows |
| Closing | What now? | large type, orange rule, one primary action |

Colour roles: orange is action and the signal; signal teal means real (implemented, evidence, the documented session); muted white means specified or pending. Type: Inter display with tight tracking, JetBrains Mono for routes and fields. Every fact is from `torviello-engine/contracts/openapi.yaml` or the engine README; no number is invented and no performance figure was measured.

## Superseded

LP-02, LP-03, LP-05, LP-07, LP-09 (order, reveal), LP-10 (see the fourth amendment in `specifications/landing-redesign.md`). Removed: decorative artwork, icon-chip rail, four glass cards, photo audience cards (the media photos are unused, not deleted), scroll-reveal fade-in, orange CTA gradient band.

## Evidence

Screenshots: `1536.png 1440.png 1280.png 1024.png 768.png 390.png 375.png 320.png` in this folder (full page, dev server, one Chrome).

Visual QA (`web/scripts/visual-qa.ts`, run with `QA_PORT`): overflow 0px at all 8 widths, one h1, menu collapses below 768px, rail and title gaps ok, 3 pending proof slots, 3 audience rows, signal animates under no-preference and is absent (display none) under reduced motion.

## Limitations

- No local performance measurement was taken or published (owner constraint); the proof band stays pending.
- `bun run typecheck` and the `src/console` test file fail on a missing `react` install, unrelated to the landing page (pre-existing).
- The brand photography is no longer used on the page.
