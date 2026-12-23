# performance rules

Normative, numbered control documents for the **performance** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-benchmark-method-and-performance-claims.md`](01-benchmark-method-and-performance-claims.md)
- [`02-resource-bounds-and-accelerator-tuning.md`](02-resource-bounds-and-accelerator-tuning.md)
- [`03-resource-budgets-startup-and-idle-behavior.md`](03-resource-budgets-startup-and-idle-behavior.md)
- [`04-accelerator-backend-compatibility-and-fallback.md`](04-accelerator-backend-compatibility-and-fallback.md)
- [`05-throughput-latency-batching-and-model-quality.md`](05-throughput-latency-batching-and-model-quality.md)
- [`06-competitive-performance-and-footprint.md`](06-competitive-performance-and-footprint.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
