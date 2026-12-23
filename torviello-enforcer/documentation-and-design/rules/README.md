# documentation-and-design rules

Normative, numbered control documents for the **documentation-and-design** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-documentation-source-and-publishing.md`](01-documentation-source-and-publishing.md)
- [`02-design-system-and-accessibility.md`](02-design-system-and-accessibility.md)
- [`03-documentation-architecture-and-content-types.md`](03-documentation-architecture-and-content-types.md)
- [`04-design-system-interaction-states-and-accessibility.md`](04-design-system-interaction-states-and-accessibility.md)
- [`05-user-research-content-and-design-review.md`](05-user-research-content-and-design-review.md)
- [`06-website-design-and-delivery-lifecycle.md`](06-website-design-and-delivery-lifecycle.md)
- [`07-atomic-component-conventions.md`](07-atomic-component-conventions.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
