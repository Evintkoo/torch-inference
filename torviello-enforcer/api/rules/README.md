# api rules

Normative, numbered control documents for the **api** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-api-contracts-and-schemas.md`](01-api-contracts-and-schemas.md)
- [`02-api-input-and-stream-safety.md`](02-api-input-and-stream-safety.md)
- [`03-http-semantics-and-client-behavior.md`](03-http-semantics-and-client-behavior.md)
- [`04-api-inventory-evolution-and-deprecation.md`](04-api-inventory-evolution-and-deprecation.md)
- [`05-api-abuse-and-integrated-service-boundaries.md`](05-api-abuse-and-integrated-service-boundaries.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
