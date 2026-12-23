# persistence rules

Normative, numbered control documents for the **persistence** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-data-inventory-and-database-selection.md`](01-data-inventory-and-database-selection.md)
- [`02-schema-migrations-backups-and-integrity.md`](02-schema-migrations-backups-and-integrity.md)
- [`03-data-classification-retention-and-deletion.md`](03-data-classification-retention-and-deletion.md)
- [`04-consistency-transactions-concurrency-and-integrity.md`](04-consistency-transactions-concurrency-and-integrity.md)
- [`05-schema-migration-and-recovery-operations.md`](05-schema-migration-and-recovery-operations.md)
- [`06-database-logical-and-physical-design.md`](06-database-logical-and-physical-design.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
