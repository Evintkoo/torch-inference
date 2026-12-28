# Landing design rules

**Unit:** torviello-landing
**Owner authority:** repository owner, 2026-12-19 (GOV-07.05 recorded change).
Standing rules for the landing page and the benchmark page. They apply to every
later change; a change that breaks one is a defect, not a style choice.
**Scope:** `/` and `/benchmark/`. The documentation pages under `/docs/` are
reference prose and keep ordinary Markdown lists; they are out of scope for
LP-19 only.

## Rules

- **LP-19 — No bullet points.** (a) No list on the landing or benchmark page is
  drawn with bullet markers: no `list-style` other than `none`, no `::marker`
  styling, no bullet glyphs (`•`, `◦`, `▪`, `▫`, `‣`, `⁃`, `∙`) in copy, content
  or generated text. (b) A set of parallel items is shown as the structure that
  fits its content: a table, a ledger of ruled rows, a column grid of
  statements, a chart, a tally. A list element (`ul`, `ol`) is still the right
  markup for such a set, so every `ul` and `ol` in the page's components sets
  `list-style: none` and draws its own structure. (c) A middle dot between two
  inline facts ("2026-12-17 · Apple M4") is a separator, not a bullet, and is
  allowed.
- **LP-20 — Every component shows a meaning.** A mark, picture, icon, lane or
  shape appears only when it states a fact, a measurement, a relation or an
  action. Decoration that stands for nothing (stock photography of hardware, a
  row of identical dots, a lane that all runners share) is removed. A figure
  drawn from the benchmark is derived from the validated report, never typed.
- **LP-21 — The technical view is charts and graphs.** The benchmark page's
  technical view presents its results as charts (for example throughput per
  contender and test, latency percentiles, memory, start-up and size) with the
  exact figures readable in the chart or a table alongside it. A chart is an
  SVG with a text description, scaled from the report data, with the axis and
  unit stated, and it keeps the `LOCAL-ONLY` label. A table alone does not meet
  this rule.
- **LP-22 — Clean design.** The principles every landing change follows; a change that
  breaks one is reworked, not argued.
  (a) *One accent.* Orange marks the single primary action of a view and the engine in
  data; teal marks status and secondary data only. No third accent, no gradients on
  controls, no glow or drop shadow except the focus ring.
  (b) *One rail, one rhythm.* All content sits on the 1200px rail and is left-aligned to it;
  vertical space between sections is one value from the spacing tokens; spacing, radius
  and type sizes come from tokens, never raw values.
  (c) *Restraint.* At most one memorable object per viewport; everything around it is
  quiet. Hairline borders only. No decoration that states nothing (LP-20).
  (d) *Type.* One family for text, one mono for data; the heading, body and label sizes
  of the token scale; two weights; lines under 72 characters (LP-22 numbers); sentence case; no all-caps
  tracking labels except the LOCAL-ONLY status tag.
  (e) *Controls.* One height per context, and one shape family: pills inside the nav
  pill, the control radius elsewhere; a primary control is flat orange with a midnight
  label, a secondary one is a hairline outline or plain text.
  (f) *Motion.* Only the hero mark moves on its own; it stops under reduced motion and
  without WebGL. Everything else moves only in answer to the visitor.
- **LP-23 — The pages follow the newest benchmark.** The landing and benchmark pages show
  the newest `*-competitive-cpu/results.json` byte for byte. A new report is published
  with `just bench-publish <results.json>`: it validates the file, puts it on a
  `bench-sync-*` branch cut from `origin/main`, pushes it and opens a pull request. It
  never merges. The newest Neural Engine run (`accel-<version>.json`) is shown apart from it, read
  straight from the bench unit, with its version and date. A win is claimed only when the slowest
  engine round beats the fastest rival round.
- **LP-24 — Every link inside the project has its own page.** A link on any page of the site, the
  documentation included, that leads to a document of this project (API reference, API contract,
  guide, runbook, license, policy, release notes) opens a page of this site. It never opens a file on
  GitHub. External links are other sites and what only GitHub offers: the repository, issues, pull
  requests, releases with their downloads, source code, and configuration files. The API pages are written from
  `torviello-engine/contracts/openapi.yaml` at build time, never by hand. A document of another unit
  gets its page in `web/scripts/docs/repo-pages.ts`; that copied page may still point to documents
  that only GitHub shows, and release notes keep the links their author wrote. (Added 2026-12-28, owner direction.)
- **LP-25 — Each benchmark tells one story.** In the technical view every test opens with one
  headline taken from its verdict: a lead, a tie or a deficit, in the same place and size. Its chart
  shows servers only, on a linear axis from zero, so ten times as fast looks ten times as long.
  Model-only runs are not servers: they stand apart as the limit, with each server's share of it.
  Tests with a light model come first and heavy models close the story, with the reason why the lead
  is smaller there. The time for a million requests is told only for a proven lead of two times or
  more. No sentence states a result that the report does not hold. (Added 2026-12-28, owner direction.)

## LP-22 numbers

The numbers behind LP-22. Each is a token or a rule in `web/src/styles/` and is held by
`web/tests/composition.test.ts`. A number marked *house* is a convention of this site; the
others come from the sources below.

**Type.** The scale is fluid between a 375px and a 1440px viewport, written as `clamp()` in
`tokens.css` (the interpolation method is the one Utopia describes, [S9]). The wide end rises
by 1.2 to 1.45 per step.

| Token | Size, 375 to 1440 | Role |
|---|---|---|
| `--tv-size-xs` | 12 | the floor; nothing is set smaller |
| `--tv-size-sm` | 13 to 14 | labels, captions |
| `--tv-size-ui` | 15 to 16 | dense rows, buttons |
| `--tv-size-base` | 16 to 18 | body copy |
| `--tv-size-md` | 18 to 22 | lede, card statements |
| `--tv-size-lg` | 22 to 28 | sub-headings |
| `--tv-size-xl` | 28 to 40 | claims, slide statements |
| `--tv-size-h2` | 32 to 48 | section title |
| `--tv-size-h1` | 40 to 64 | page and slide title |
| `--tv-size-stat` | 48 to 88 | figures, closing call |
| `--tv-size-hero` | 56 to 128 | the hero display only |

- Body is 16px on a phone and 18px on a desktop. Text under 12px is not used (house; the
  larger WCAG text-spacing and resize rules, [S1] and [S2], make smaller text brittle).
- Line height: display and titles 1.0 to 1.1 (`--tv-leading-display`, `-heading`), body 1.6
  (`--tv-leading-body`, over the 1.5 of [S1]), dense rows 1.45 (`--tv-leading-ui`).
- Tracking: display -0.045em, headings -0.03em (house; tighter as the size grows). Body
  text keeps the font's own spacing.
- Measure: one text block is at most 72 characters per line, 45 to 75 is the range [S3, S4]
  and WCAG caps it at 80 [S1]. `--tv-measure` is `52ch` (61 to 68 characters of Inter text,
  since 1ch is the width of a zero); `--tv-measure-narrow` is `44ch` (about 52). Section titles cap
  at 20ch. `base.css` applies the measure to every `p`, `dd` and `figcaption`.
- Wrapping: headings use `text-wrap: balance` (browsers apply it to blocks of up to 6 lines
  in Chromium and 10 in Firefox [S5, S6]); paragraphs and list items use `text-wrap: pretty`.
  Headings are never hyphenated.

**Spacing.** Every space token is a multiple of 4px (4, 8, 12, 16, 24, 32, 48, 64, 96) and
layout steps use multiples of 8 (house).
- Between sections one token: `--tv-space-section`, 64px on a phone to 96px on a desktop.
  Inside a section the largest gap is 48px, the usual 16 to 32px, so the section gap is at
  least twice any internal one. This is proximity: related items sit closer than unrelated
  ones, and a heading sits nearer its own text than the section above [S7].
- A title is followed by its subline at 16px and by its content at 32px.

**Layout.** One 1200px rail, left-aligned, with a 16px side margin on a phone. Reading order is the DOM order: headline, body,
primary action, visual. Readers scan the left edge and the first lines [S8], so the headline
and the action share the first screen and the left edge.

**Hero.** At 1440x900 and at 390x844 the headline, the primary action and the top of the
visual are in the first viewport. The visual starts below 60% of the viewport height at
1440 and below 80% at 390, and at least half of it shows at 390. About 100px above the fold
gets twice the views of 100px below it [S10], so the action sits well above 70% of the height.
The visual is the one memorable object of the view (LP-22c).

**Visuals.** Aspect ratios come from one list: 16:9 up to 767px, 21:9 from 768px; 3:2, 4:3
and 1:1 are allowed for small figures. Every image keeps width and height or a CSS
`aspect-ratio`, so the box is reserved before it loads (layout shift under 0.1 [S11, S12]).
A visual is at most the rail width, 1200px; its text sits in a column of at most
`--tv-measure`, so a visual is at least 1.6 times as wide as the text beside it. Crops are
set by the focus point of the picture, one per image.

**Contrast and targets.** Text 4.5:1, text of 24px or 18.5px bold 3:1 [S13]; graphics and
focus rings 3:1 [S14]. Muted text is 7:1 over midnight (`test_design_tokens.py`). Controls are
44 by 44 CSS px [S16], above the 24px floor of [S15]; links inside a sentence are exempt.

**Sources** (read on 2026-12-20):
- S1 WCAG 2.2, Visual Presentation (1.4.8): https://www.w3.org/WAI/WCAG22/Understanding/visual-presentation.html
- S2 WCAG 2.2, Text Spacing (1.4.12): https://www.w3.org/WAI/WCAG22/Understanding/text-spacing.html
- S3 Baymard, line length: https://baymard.com/blog/line-length-readability
- S4 Every Layout, axioms (measure): https://every-layout.dev/rudiments/axioms/
- S5 MDN, text-wrap-style: https://developer.mozilla.org/en-US/docs/Web/CSS/text-wrap-style
- S6 Chrome for Developers, text-wrap: balance: https://developer.chrome.com/blog/css-text-wrap-balance
- S7 NN/g, proximity: https://www.nngroup.com/articles/gestalt-proximity/
- S8 NN/g, F-shaped reading: https://www.nngroup.com/articles/f-shaped-pattern-reading-web-content/
- S9 Utopia, fluid type: https://utopia.fyi/
- S10 NN/g, page fold: https://www.nngroup.com/articles/page-fold-manifesto/
- S11 web.dev, Cumulative Layout Shift: https://web.dev/articles/cls
- S12 web.dev, optimize CLS: https://web.dev/articles/optimize-cls
- S13 WCAG 2.2, Contrast Minimum: https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html
- S14 WCAG 2.2, Non-text Contrast: https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html
- S15 WCAG 2.2, Target Size Minimum: https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html
- S16 WCAG 2.2, Target Size Enhanced: https://www.w3.org/WAI/WCAG22/Understanding/target-size-enhanced.html

Not sourced: the 4/8px grid, the tracking values and the step ratios are house conventions;
the pages that state them (Butterick, Material Design, Apple HIG) did not load when checked.

## Acceptance

| ID | Given | When | Then |
|---|---|---|---|
| AC-LP-19a | every `.svelte`, `.css` and content `.ts` file the landing and benchmark pages use | scanned | no `list-style` value but `none`, no `::marker`, no bullet glyph |
| AC-LP-19b | a component that renders a `ul` or `ol` | scanned | the same file sets `list-style: none` |
| AC-LP-20a | the landing page and the benchmark page | rendered with the validated report | no decorative photograph of hardware; each remaining image has a stated subject (audiences, hero fallback) |
| AC-LP-23a | a competitive report newer than the one on the pages | the landing tests run | `tests/benchmark-fresh.test.ts` fails until the pages are resynced |
| AC-LP-23b | a results file | `benchlib.publish_landing --dry-run` runs | the plan cuts from `origin/main` in a `.claude/worktrees` worktree, syncs, pushes a `bench-sync-*` branch, opens a PR and never merges (`test_publish_landing.py`) |
| AC-LP-23c | an accelerator report newer than the one on the pages | the landing tests run | `src/content/accelerator.test.ts` fails until the page reads the new file |
| AC-LP-24a | every page of the site | its links are followed | each same-site link opens an existing page, and an existing anchor when it names one |
| AC-LP-24b | the home, benchmark and commercial pages and `content/site.ts` | scanned | no link to a file or folder on GitHub |
| AC-LP-24c | a documentation page that links to a document without a page | the site is built | the build fails and names the page and the link |
| AC-LP-24d | the OpenAPI document | the site is built | the reference has every route and the contract page has every data shape |
| AC-LP-25a | a win, a tie and a loss in the report | the technical view is rendered | each has a headline that says so, and only a proven lead of two times or more has a "times as many" headline |
| AC-LP-25b | the chart of a test | rendered | it has servers only and a linear axis from zero; the model-only limit is beside it with each share |
| AC-LP-21a | the benchmark technical view | rendered with the validated report | at least one chart per result family (throughput, latency, memory, start-up, size), each with a text description, axis and unit, and no figure that is not in the report |

## Verification plan

| Requirement | Check | Mode |
|---|---|---|
| LP-19 | `web/tests/no-bullets.test.ts` | automatic |
| LP-20 | `HeroPanel.test.ts`, `ProofBand.test.ts`, `CapabilityLedger.test.ts`, `Guarantees.test.ts`, `CtaBand.test.ts`, `LandingPage.test.ts` (image census) | automatic |
| LP-22 | `web/tests/composition.test.ts` (scale, measure, wrapping, section gap, ratios), `no-bullets.test.ts`; review with screenshots at 390, 768, 1024 and 1440 px | automatic + manual review |
| LP-23 | `web/tests/benchmark-fresh.test.ts`, `benchlib/tests/test_publish_landing.py` | automatic |
| LP-25 | `benchmark-chapters.test.ts`, `TechResults.test.ts`; review with screenshots at 390, 1024 and 1440 px | automatic + manual review |
| LP-24 | `web/tests/links.test.ts`, `web/tests/docs-site.test.ts`, the docs build; run by the `landing` job in CI | automatic |
| LP-21 | the Tech component tests beside `TechResults`, `TechStats`, `TechMethod`; visual check at 375, 768 and 1440 | automatic + manual review |
