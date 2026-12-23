# operations rules

Normative, numbered control documents for the **operations** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-service-lifecycle-and-readiness.md`](01-service-lifecycle-and-readiness.md)
- [`02-reliability-slos-and-recovery.md`](02-reliability-slos-and-recovery.md)
- [`03-installation-service-managers-and-deployment-profiles.md`](03-installation-service-managers-and-deployment-profiles.md)
- [`04-incident-response-and-operational-recovery.md`](04-incident-response-and-operational-recovery.md)
- [`05-capacity-readiness-and-operator-change-management.md`](05-capacity-readiness-and-operator-change-management.md)
- [`06-operational-roles-coverage-handover-and-human-continuity.md`](06-operational-roles-coverage-handover-and-human-continuity.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
