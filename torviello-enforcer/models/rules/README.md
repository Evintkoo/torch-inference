# models rules

Normative, numbered control documents for the **models** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-model-identity-metadata-and-compatibility.md`](01-model-identity-metadata-and-compatibility.md)
- [`02-secure-download-install-and-activation.md`](02-secure-download-install-and-activation.md)
- [`03-registry-administration-and-audit.md`](03-registry-administration-and-audit.md)
- [`04-model-evaluation-and-release-cards.md`](04-model-evaluation-and-release-cards.md)
- [`05-model-runtime-isolation-and-resource-contracts.md`](05-model-runtime-isolation-and-resource-contracts.md)
- [`06-model-provenance-installation-and-update-trust.md`](06-model-provenance-installation-and-update-trust.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
