# monorepo rules

Normative, numbered control documents for the **monorepo** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-product-area-ownership.md`](01-product-area-ownership.md)
- [`02-independent-products-and-releases.md`](02-independent-products-and-releases.md)
- [`03-product-area-build-and-toolchain-isolation.md`](03-product-area-build-and-toolchain-isolation.md)
- [`04-shared-assets-content-and-media-governance.md`](04-shared-assets-content-and-media-governance.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
