# Benchmark report page — screenshot evidence (2026-12-03)

Spec: LP-17 in `specifications/landing-redesign.md`.

**The numbers in every screenshot are SYNTHETIC.** They were rendered from
`web/tests/fixtures/benchmark-results.fixture.json` (every name carries FIXTURE),
temporarily synced for the capture and removed afterwards. They show layout,
contrast and the outcome states (one win, one tie, one loss, one excluded
contender, one parity-rejected row); they are not a result.

Capture: `bun run build` with the fixture synced, `vite preview`, Playwright
(Chromium).

| Width | Story deck, full page | Deck, one viewport (slide 6 of 12, after navigation) | Technical, full page |
|---|---|---|---|
| 320 | `plain-320.png` | `plain-viewport-320.png` | `technical-320.png` |
| 375 | `plain-375.png` | `plain-viewport-375.png` | `technical-375.png` |
| 768 | `plain-768.png` | `plain-viewport-768.png` | `technical-768.png` |
| 1024 | `plain-1024.png` | `plain-viewport-1024.png` | `technical-1024.png` |
| 1440 | `plain-1440.png` | `plain-viewport-1440.png` | `technical-1440.png` |

The viewport captures show slide 6 aligned to the bottom of the viewport (smooth
scrolling off); `plain-tallest-320.png` is the tallest slide ("where it doesn't win")
scrolled to its end at 320px: the slide heading sits clear of the sticky nav and the deck
strip (LOCAL-ONLY, date, host, counter) is pinned at the bottom.

Measured: `documentElement.scrollWidth` equals the viewport's client width at 320,
375, 768, 1024 and 1440 in the deck (the 15px difference at some widths is the
classic scrollbar); the technical view was measured at 320 and 1440. Wide tables
scroll inside a focusable region instead of widening the page.

Notes: in full-page captures the sticky nav pill and the deck strip are drawn where
the stitching placed them (they can overlap a slide); that is a capture artefact of
`position: sticky`. The old plain-language report screenshots were replaced by the
deck.

Strip clearance (fix of the review defect): every slide pads its bottom by the strip
height (`--tv-deck-strip-h`: 128px on phones, 80px from 768px; the strip measures 102px
and about 63px) plus `env(safe-area-inset-bottom)`, and `html` carries a matching
`scroll-padding-bottom`. Measured in Chromium for all 12 slides at 320, 375, 768, 1024
and 1440 with each slide aligned to the viewport bottom: the lowest content edge is at or
above the strip top in every case (0 failures). The CSS contract is also pinned by a unit
test in `StoryDeck.test.ts` (server render has no layout). The full-page captures
(`plain-*.png`) predate this padding change and are slightly shorter than the current page.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
