# torviello-media

Product demo and marketing video production. Brand message: Show real behavior, not simulated capability.

All media, brand, and demo artifacts live in this unit — never at the
repository root. See the root `README.md` root-hygiene section and root
`AGENTS.md`.

## Layout

- `assets/landing/` — generated photography for the landing showcase cards,
  imported by `torviello-landing/web` through the `@torviello/media` alias
  (GOV-12.07 pattern: import from the owning unit, never copy); provenance in
  [assets/landing/README.md](assets/landing/README.md).
- `assets/landing/provenance.json` and `tests/unit/landing-provenance.test.ts` — machine-checkable provenance (ticket 0055): every image there needs an entry with an allowed license id; run `bun test torviello-media/tests/unit` from `torviello-landing/web`.
- `domain/` — domain model, invariants, and ownership.
- `specifications/` — use cases, requirement IDs, and acceptance criteria.
- `contracts/` — machine-readable interfaces and event schemas.
- `src/` — production implementation.
- `tests/` — unit, contract, and integration tests.
- `evaluations/` — plans, datasets, reports, and release decisions.

## Packaging

Per [GOV-12](../torviello-enforcer/governance/rules/12-independent-unit-packaging.md), this unit is packageable as an independent, versioned artifact (produced media asset bundle); its packaging manifest, version, and build command live inside this unit, never at the repository root. Status: shape only — no packaging manifest or package evidence exists yet.

## Validation

Run this unit's test categories from `tests/`, then record evaluation evidence in `evaluations/`. Follow `GOV-06` through `GOV-10` in `torviello-enforcer/governance/`.

## Status

Partial. The unit owns its first delivered assets: the landing showcase
photography under `assets/landing/` (tickets 0038/0039) — sliced from the
approved brand board with provenance recorded in
[assets/landing/README.md](assets/landing/README.md) and consumed by
`torviello-landing/web` through the `@torviello/media` alias. No implementation,
contract, test, or evaluation evidence exists yet beyond the asset provenance
record and the landing evaluation report.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
