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
  of the token scale; two weights; lines under 72 characters; sentence case; no all-caps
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
  never merges.

## Acceptance

| ID | Given | When | Then |
|---|---|---|---|
| AC-LP-19a | every `.svelte`, `.css` and content `.ts` file the landing and benchmark pages use | scanned | no `list-style` value but `none`, no `::marker`, no bullet glyph |
| AC-LP-19b | a component that renders a `ul` or `ol` | scanned | the same file sets `list-style: none` |
| AC-LP-20a | the landing page and the benchmark page | rendered with the validated report | no decorative photograph of hardware; each remaining image has a stated subject (audiences, hero fallback) |
| AC-LP-23a | a competitive report newer than the one on the pages | the landing tests run | `tests/benchmark-fresh.test.ts` fails until the pages are resynced |
| AC-LP-23b | a results file | `benchlib.publish_landing --dry-run` runs | the plan cuts from `origin/main` in a `.claude/worktrees` worktree, syncs, pushes a `bench-sync-*` branch, opens a PR and never merges (`test_publish_landing.py`) |
| AC-LP-21a | the benchmark technical view | rendered with the validated report | at least one chart per result family (throughput, latency, memory, start-up, size), each with a text description, axis and unit, and no figure that is not in the report |

## Verification plan

| Requirement | Check | Mode |
|---|---|---|
| LP-19 | `web/tests/no-bullets.test.ts` | automatic |
| LP-20 | `HeroPanel.test.ts`, `ProofBand.test.ts`, `CapabilityLedger.test.ts`, `Guarantees.test.ts`, `CtaBand.test.ts`, `LandingPage.test.ts` (image census) | automatic |
| LP-22 | review against the principles with screenshots at 375, 768 and 1440 px; `no-bullets.test.ts` | manual review + automatic |
| LP-23 | `web/tests/benchmark-fresh.test.ts`, `benchlib/tests/test_publish_landing.py` | automatic |
| LP-21 | the Tech component tests beside `TechResults`, `TechStats`, `TechMethod`; visual check at 375, 768 and 1440 | automatic + manual review |
