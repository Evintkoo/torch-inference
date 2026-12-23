# configuration rules

Normative, numbered control documents for the **configuration** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-canonical-format-schema-and-precedence.md`](01-canonical-format-schema-and-precedence.md)
- [`02-secrets-and-runtime-configuration.md`](02-secrets-and-runtime-configuration.md)
- [`03-configuration-lifecycle-and-safe-reload.md`](03-configuration-lifecycle-and-safe-reload.md)
- [`04-setting-sources-precedence-and-environment.md`](04-setting-sources-precedence-and-environment.md)
- [`05-secret-configuration-and-operator-controls.md`](05-secret-configuration-and-operator-controls.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
