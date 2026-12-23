# architecture rules

Normative, numbered control documents for the **architecture** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-module-ownership-and-dependencies.md`](01-module-ownership-and-dependencies.md)
- [`02-optional-capabilities-and-build-profiles.md`](02-optional-capabilities-and-build-profiles.md)
- [`03-system-context-and-architecture-views.md`](03-system-context-and-architecture-views.md)
- [`04-boundaries-failures-and-resource-ownership.md`](04-boundaries-failures-and-resource-ownership.md)
- [`05-architecture-decisions-and-evolution.md`](05-architecture-decisions-and-evolution.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
