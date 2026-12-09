# torviello-landing

Public landing page and marketing site. Brand message: The execution layer for AI.

## Layout

- `domain/` — domain model, invariants, and ownership.
- `specifications/` — use cases, requirement IDs, and acceptance criteria.
- `contracts/` — machine-readable interfaces and event schemas.
- `src/` — production implementation.
- `tests/` — unit, contract, and integration tests.
- `evaluations/` — plans, datasets, reports, and release decisions.
- `web/` — the landing web app: Svelte 5 components, Bun tooling, Vite build.
  `web/src/components/` holds `ui/`, `layout/` and `sections/`; `web/src/content/` holds the typed page content; `web/src/features/` holds behavior modules with their own
  tests (`copy-command/` clipboard copy).
- `deploy/` — `deploy.ts` plus `remote-scripts.ts` (the runtime-built SSH
  command strings, GOV-13.03).
- `deploy/` (detail) — deployment of the built site to the Oracle server: `deploy.ts`
  (TypeScript on Bun; rsync-based release publishing with on-server checksum
  verification, atomic activation, and verified rollback),
  `Caddyfile` (server config
  source of truth), and the one-time OCI provisioning runbook
  [`deploy/server-setup.md`](deploy/server-setup.md). The interface is
  contracted in
  [`contracts/deployment/deploy-contract.json`](contracts/deployment/deploy-contract.json)
  and hermetically tested by `bun test tests/integration` (ticket 0043,
  [`specifications/landing-deployment.md`](specifications/landing-deployment.md)).
  CI deployment runs the same tooling through
  `.github/workflows/deploy-landing.yml`; the repository carries no committed
  shell scripts (GOV-13, ticket 0044).

## Web app

- Stack: Svelte 5 (runes), Bun 1.3 (test and scripts), Vite 8 (build),
  TypeScript 7 for typechecking, happy-dom for future interaction tests.
- Design source of truth: `torviello-design/contracts/design-tokens.json` and the
  design sheets in `torviello-design/specifications/` (slices 1–3). Brand assets
  (icons, mark, favicon) are imported from `torviello-design` via the
  `@torviello/design/*` alias and showcase photography from `torviello-media`
  via `@torviello/media/*` (GOV-12.07) — never copied into this unit.
  Stylesheets in `web/src/styles/` consume semantic `--tv-*` tokens only; a raw
  value where a token exists is a review finding.
- Structure (spec LP-14): `web/src/content/` holds all copy and data as typed
  readonly modules (`landing.ts`, `site.ts` for URLs, `types.ts`);
  `web/src/lib/` holds `link.ts` (the one owner of external-link attributes),
  `icons.ts` and `brand.ts` (re-exports from `torviello-design`).
  `web/src/components/` has three layers: `ui/` (primitives: Button, Icon,
  Logo, NavLink, SectionLabel, TerminalLine, TerminalWindow, TerminalCard,
  Picture),
  `layout/` (LandingTemplate, NavBar, SiteFooter) and `sections/` (HeroPanel,
  RequestPath, SessionBand, CapabilityLedger, Guarantees, ProofBand,
  AudienceList, InstallBand, CtaBand). Every component has one test beside it
  and its styles in a scoped `<style>` block; `web/src/styles/` keeps only
  `tokens.css` and `base.css`. `web/src/pages/LandingPage.svelte` only
  composes the sections from the content module (tickets 0041, 0052, 0053,
  [`specifications/landing-redesign.md`](specifications/landing-redesign.md)):
  a sticky template-level nav, the hero with the request path, the documented
  engine session, the capability ledger, guarantees, the pending-benchmark
  proof band, the audience rows, the illustrative install terminal, the
  closing CTA band, and the structured footer (#product / #use-cases /
  #community anchors). The design-standard brand sheet is internal design
  documentation and is not rendered (ticket 0040). The only transcript
  presented as real behavior is the documented engine session; the pip/serve
  example keeps its visible ILLUSTRATIVE label; the proof band shows pending
  states only. Imagery (spec LP-15, ticket 0054): a hero visual above the
  request path, a photo slot per audience row and a closing image, all
  imported from `torviello-media/assets/landing` through `Picture` (sized,
  alt text, lazy except the hero). Webfonts (Inter, JetBrains Mono) load locally via fontsource.
- `web/console/` — React inference-demo scaffold inherited from the engine, with its own npm tooling
  scaffold. It is not landing scope and not part of the Svelte app: it is
  excluded from this unit's `bun test` and `tsc` and is tested by the
  repository-root `npm test` (React is a root dependency). Relocation to a
  console unit awaits an owner decision.

## Benchmark report page (spec LP-17)

`/benchmark/` is a second static entry (`web/benchmark/index.html`,
`web/src/benchmark-main.ts`, `web/src/pages/BenchmarkPage.svelte`) presenting the
same-host competitive benchmark in two switchable views: a plain-language
story deck (default, a pitch-deck-style sequence of full-viewport slides built by
`content/benchmark-story.ts`) and the technical report. The home page's proof band links to it and shows a tally strip (one cell per test) and a headline derived
from the data.

Data flow: the source of truth is
`torviello-bench/evaluations/reports/<date>-competitive-cpu/results.json`
(schema `torviello.bench.compete/1`). From `web/`:

```
bun run scripts/sync-benchmark.ts <path to results.json>   # validate, copy, record sha256
bun run build                                              # fails if the data is absent or invalid
```

The script validates the file, copies it byte for byte to
`web/src/content/benchmark-results.json` and writes
`benchmark-results.sha256`; commit both with the report. `vite build` and the dev
server fail when either is missing, tampered with or invalid (no empty page, no
placeholder numbers).

`web/tests/fixtures/benchmark-results.fixture.json` is SYNTHETIC test data (every
name carries FIXTURE). Component tests and the hermetic SEO build use it (the SEO
build reads it from a temporary directory through `BENCHMARK_RESULTS_DIR`). To
look at the page locally, sync the fixture, run the build or dev server, and
then delete `benchmark-results.json` and `benchmark-results.sha256` again so
nothing synthetic can ship. Never sync the fixture for a deploy.

Story deck: each slide is a section (`#slide-<id>`) with its own heading,
scroll-snap proximity, a persistent strip (LOCAL-ONLY, date, host, progress,
dots, Previous/Next, "3 / 12") built from anchors so it works without JS, and
keyboard navigation (arrows, PageUp/PageDown, Home/End) that never traps scroll.
The story builder is pure and tested for a mixed result, all wins, all losses and
an excluded contender; its text may not use technical terms or the word
"fastest".

Structure: `content/benchmark-report.ts` (types and strict validator),
`benchmark-derive.ts` (outcomes, headline, comparison words, footprint),
`benchmark-story.ts` (the slides),
`benchmark-copy.ts` (fixed words), `benchmark-source.ts` (build-side loader);
`scripts/benchmark-plugin.ts` (Vite gate, `virtual:benchmark-report`);
`ui/` BarCompare, OutcomeBadge, ViewTabs, DuelBars, RaceTrack, StoryIcon, DeckNav;
`sections/` BenchHeader, StoryDeck, StorySlide, TechMethod, TechResults, TechStats. The deployed Caddyfile redirects
`/benchmark` to `/benchmark/`; the sitemap lists both URLs.

## Packaging

Per [GOV-12](../torviello-enforcer/governance/rules/12-independent-unit-packaging.md), this unit is packageable as an independent, versioned artifact (site build artifact); its packaging manifest, version, and build command live inside this unit, never at the repository root. Status: partial — the web app builds inside the unit (`web/` manifest, `bun run build` to `web/dist/`), but no versioned package manifest or packaging evidence exists yet. The unit also owns its deployment artifact (GOV-12.04): the deploy kit in `deploy/` — release-publishing script, server configuration source, and provisioning runbook — is versioned with the unit and travels with it; deployment output and staging trees stay gitignored.

## Validation

From `web/`:

- `bun test src` (`bun run test`) — component suite (server-render semantics and class contracts) plus the benchmark sync/loader suite; the React console is a separate package (`web/console`, `npm test`).

From the unit root:

- `bun test tests/integration` — hermetic deployment suite (contract validation plus deploy/rollback behavior against stubbed `ssh`/`rsync`/`bun`; no network) and the SEO suite, which builds into an isolated `dist-seo` and asserts the static head tags, `robots.txt`, `sitemap.xml`, JSON-LD, and byte-level sync of the published og/favicon assets with the owning units (ticket 0045, SEO-01…08).
- `bun run test:interaction` — DOM interaction category (landing and the benchmark view tabs); requires the dev
  dependencies of the stack only, runs with `SVELTE_COMPILE_MODE=client`.
- `bun run typecheck` — `tsc --noEmit` over the app sources.
- `bun run build` — Vite production build.
- `bun run scripts/visual-qa.ts <out-dir>` — visual and overflow QA against a
  running dev server on :5173 (drives the locally installed Chrome).

Evaluation reports with screenshot evidence live in `evaluations/reports/`.
Repository-wide: `uv run --locked pytest torviello-design/tests torviello-engine/packaging/tests torviello-roles`, `uv run ruff check .`, and `uv run python -m torviello_roles check`. The React console demo has its own suite wired into the repository-root `npm test`.

## Status

The landing page is the conversion-focused product page implemented on ticket
0041 ([landing-redesign specification](specifications/landing-redesign.md),
owner direction 2026-11-03): sticky nav, unboxed hero with the documented
engine session, value section, pending-benchmark proof band, three audience
cards, two-column illustrative terminal band, CTA band, structured footer —
with desktop, tablet, and mobile behavior and zero horizontal overflow from
320 to 1536. The design-standard brand sheet is not part of the site (ticket
0040). Earlier history: board composition on tickets 0038/0039/0040 (layout
superseded by the redesign), slice one and slice two:
[2026-10-24-landing-slice-one-qa.md](evaluations/reports/2026-10-24-landing-slice-one-qa.md),
[2026-10-24-landing-slice-two-actions.md](evaluations/reports/2026-10-24-landing-slice-two-actions.md);
showcase-photography evaluation:
[2026-10-25-landing-showcase-photos.md](evaluations/reports/2026-10-25-landing-showcase-photos.md);
re-composition evaluation:
[2026-10-25-landing-recomposition.md](evaluations/reports/2026-10-25-landing-recomposition.md);
redesign evaluation:
[2026-11-03-landing-redesign.md](evaluations/reports/2026-11-03-landing-redesign.md).
Follow-ups: confirm the placeholder domains (docs.torviello.dev,
github.com/torviello), fill the proof-band slots when the first benchmark run
publishes, replace the vector-interpreted logo mark when official
brand files exist, and run the screen-reader pass (designer role evidence).
