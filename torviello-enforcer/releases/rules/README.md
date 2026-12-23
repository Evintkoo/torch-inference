# releases rules

Normative, numbered control documents for the **releases** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-reproducible-cross-platform-packaging.md`](01-reproducible-cross-platform-packaging.md)
- [`02-artifact-integrity-provenance-and-sbom.md`](02-artifact-integrity-provenance-and-sbom.md)
- [`03-release-gates-and-rollback.md`](03-release-gates-and-rollback.md)
- [`04-artifact-layout-versioning-and-support-lifecycle.md`](04-artifact-layout-versioning-and-support-lifecycle.md)
- [`05-install-upgrade-migration-and-rollback.md`](05-install-upgrade-migration-and-rollback.md)
- [`06-release-security-integrity-and-emergency-publication.md`](06-release-security-integrity-and-emergency-publication.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
