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

## Acceptance

| ID | Given | When | Then |
|---|---|---|---|
| AC-LP-19a | every `.svelte`, `.css` and content `.ts` file the landing and benchmark pages use | scanned | no `list-style` value but `none`, no `::marker`, no bullet glyph |
| AC-LP-19b | a component that renders a `ul` or `ol` | scanned | the same file sets `list-style: none` |
| AC-LP-20a | the landing page and the benchmark page | rendered with the validated report | no decorative photograph of hardware; each remaining image has a stated subject (audiences, hero fallback) |
| AC-LP-21a | the benchmark technical view | rendered with the validated report | at least one chart per result family (throughput, latency, memory, start-up, size), each with a text description, axis and unit, and no figure that is not in the report |

## Verification plan

| Requirement | Check | Mode |
|---|---|---|
| LP-19 | `web/tests/no-bullets.test.ts` | automatic |
| LP-20 | `HeroPanel.test.ts`, `ProofBand.test.ts`, `CapabilityLedger.test.ts`, `Guarantees.test.ts`, `CtaBand.test.ts`, `LandingPage.test.ts` (image census) | automatic |
| LP-21 | the Tech component tests beside `TechResults`, `TechStats`, `TechMethod`; visual check at 375, 768 and 1440 | automatic + manual review |
