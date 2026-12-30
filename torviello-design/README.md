# torviello-design

Brand identity, design tokens, UI components, and visual assets. Brand message: A precise, infrastructure-grade visual system.

## Layout

- `domain/` — domain model, invariants, and ownership.
- `specifications/` — use cases, requirement IDs, and acceptance criteria.
- `contracts/` — machine-readable interfaces and event schemas.
- `src/` — production implementation: `ui/` components, `layout/` shells and
  navigation, `styles/` (tokens, base, prose), `lib/` helpers (links, tab keys, shape morphing, the file type check) and `types.ts`.
  Consumers import them as `@torviello/design/src/*`; their render tests stay in
  the consumer, which owns the Svelte toolchain.
- `tests/` — unit, contract, and integration tests.
- `evaluations/` — plans, datasets, reports, and release decisions.
- `brand/` — the canonical
  brand assets (`logo-mark.svg`, `icons/*.svg`, `favicon.svg`), and their
  published code twins (`icons.ts`, `logo-mark.ts`) that unit consumers
  import per GOV-12.07; the sync contract test keeps twins and assets equal.

## Packaging

Per [GOV-12](../torviello-enforcer/governance/rules/12-independent-unit-packaging.md), this unit is packageable as an independent, versioned artifact (design-token and UI-component package); its packaging manifest, version, and build command live inside this unit, never at the repository root. Status: shape only — no packaging manifest or package evidence exists yet.
Consumers import brand artifacts through the unit-path alias
(`@torviello/design/*` in torviello-landing/web); re-declaring a copy of an
asset in a consuming unit is a GOV-12.07 finding.

## Validation

Run this unit's test categories from `tests/`, then record evaluation evidence in `evaluations/`. Follow `GOV-06` through `GOV-10` in `torviello-enforcer/governance/`.

## Status

Active: the brand board, the design-token contract with parity and contrast
tests (extended with the board panel tokens on ticket 0038), the landing
functional design, and the design sheets (slices 1–3) exist. The landing
implementation lives in torviello-landing.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
