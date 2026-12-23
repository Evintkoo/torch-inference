# torviello-docs

Documentation site. Brand message: Explain the system from contract to operation.

## Layout

- `domain/` — domain model, invariants, and ownership.
- `specifications/` — use cases, requirement IDs, and acceptance criteria.
- `contracts/` — machine-readable interfaces and event schemas.
- `src/` — production implementation.
- `tests/` — unit, contract, and integration tests.
- `evaluations/` — plans, datasets, reports, and release decisions.

## The published site

`docs/SUMMARY.md` lists the pages; each becomes one static page of the Pages
site at `/docs/`, styled with the landing page's own components and tokens.
The renderer lives in `torviello-landing/web/scripts/docs-plugin.ts` and runs
inside the landing build:

```sh
cd torviello-landing/web && bun install --frozen-lockfile && bun run build   # dist/docs/**
```

A relative link must resolve to another listed page or to a file or directory
of the repository (it becomes a GitHub link); a link that resolves nowhere, or a
listed page that does not exist, fails the build. `docs/book.toml` is kept for
the CI `docs` job, which still runs `mdbook build` as an independent check of
the Markdown.

## Packaging

Per [GOV-12](../torviello-enforcer/governance/rules/12-independent-unit-packaging.md), this unit is packageable as an independent, versioned artifact (documentation site build); its packaging manifest, version, and build command live inside this unit, never at the repository root. Status: shape only — no packaging manifest or package evidence exists yet.

## Validation

Run this unit's test categories from `tests/`, then record evaluation evidence in `evaluations/`. Follow `GOV-06` through `GOV-10` in `torviello-enforcer/governance/`.

## Status

Repository shape only. No implementation, contract, test, or evaluation evidence exists yet.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
