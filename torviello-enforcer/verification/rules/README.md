# verification rules

Normative, numbered control documents for the **verification** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-test-strategy-and-test-boundaries.md`](01-test-strategy-and-test-boundaries.md)
- [`02-ci-quality-gates-and-release-evidence.md`](02-ci-quality-gates-and-release-evidence.md)
- [`03-test-levels-contracts-and-deterministic-fixtures.md`](03-test-levels-contracts-and-deterministic-fixtures.md)
- [`04-security-robustness-and-failure-injection.md`](04-security-robustness-and-failure-injection.md)
- [`05-model-quality-hardware-and-compatibility-verification.md`](05-model-quality-hardware-and-compatibility-verification.md)
- [`06-ci-policy-flakiness-and-release-evidence.md`](06-ci-policy-flakiness-and-release-evidence.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
