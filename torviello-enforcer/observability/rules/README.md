# observability rules

Normative, numbered control documents for the **observability** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-secure-structured-logging-and-traces.md`](01-secure-structured-logging-and-traces.md)
- [`02-metrics-health-and-prometheus-operations.md`](02-metrics-health-and-prometheus-operations.md)
- [`03-traces-context-propagation-and-telemetry-cost.md`](03-traces-context-propagation-and-telemetry-cost.md)
- [`04-alerts-slos-dashboards-and-operator-actions.md`](04-alerts-slos-dashboards-and-operator-actions.md)
- [`05-retention-privacy-and-diagnostic-access.md`](05-retention-privacy-and-diagnostic-access.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
