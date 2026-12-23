# governance rules

Normative, numbered control documents for the **governance** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-rule-hierarchy-and-authority.md`](01-rule-hierarchy-and-authority.md)
- [`02-normative-rule-writing-and-control-quality.md`](02-normative-rule-writing-and-control-quality.md)
- [`03-coverage-risk-analysis-and-rule-evolution.md`](03-coverage-risk-analysis-and-rule-evolution.md)
- [`04-agent-operating-and-change-evidence-standard.md`](04-agent-operating-and-change-evidence-standard.md)
- [`05-exceptions-conformance-and-control-assurance.md`](05-exceptions-conformance-and-control-assurance.md)
- [`06-domain-driven-design.md`](06-domain-driven-design.md)
- [`07-specification-driven-development.md`](07-specification-driven-development.md)
- [`08-contract-driven-development.md`](08-contract-driven-development.md)
- [`09-test-driven-development.md`](09-test-driven-development.md)
- [`10-evaluation-driven-development.md`](10-evaluation-driven-development.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
