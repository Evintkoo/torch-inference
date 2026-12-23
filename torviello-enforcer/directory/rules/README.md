# directory rules

Normative, numbered control documents for the **directory** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-purpose-ownership-and-boundaries.md`](01-purpose-ownership-and-boundaries.md)
- [`02-directory-documentation-and-adoption.md`](02-directory-documentation-and-adoption.md)
- [`03-layout-naming-and-ownership-contracts.md`](03-layout-naming-and-ownership-contracts.md)
- [`04-test-data-generated-assets-and-boundary-migrations.md`](04-test-data-generated-assets-and-boundary-migrations.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
