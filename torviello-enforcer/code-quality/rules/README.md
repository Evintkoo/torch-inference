# code-quality rules

Normative, numbered control documents for the **code-quality** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-format-lint-and-warning-policy.md`](01-format-lint-and-warning-policy.md)
- [`02-dead-code-file-size-and-logging.md`](02-dead-code-file-size-and-logging.md)
- [`03-rust-api-safety-errors-and-unsafe-code.md`](03-rust-api-safety-errors-and-unsafe-code.md)
- [`04-static-analysis-and-supply-chain-quality.md`](04-static-analysis-and-supply-chain-quality.md)
- [`05-maintainability-and-technical-debt.md`](05-maintainability-and-technical-debt.md)
- [`06-system-level-maintainability-and-quality-attributes.md`](06-system-level-maintainability-and-quality-attributes.md)
- [`07-module-boundaries-cohesion-and-dependency-direction.md`](07-module-boundaries-cohesion-and-dependency-direction.md)
- [`08-local-code-readability-types-and-control-flow.md`](08-local-code-readability-types-and-control-flow.md)
- [`09-change-safe-refactoring-and-compatibility.md`](09-change-safe-refactoring-and-compatibility.md)
- [`10-technical-debt-and-maintainability-operations.md`](10-technical-debt-and-maintainability-operations.md)
- [`11-function-design-and-implementation.md`](11-function-design-and-implementation.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
