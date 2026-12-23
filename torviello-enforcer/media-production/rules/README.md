# media-production rules

Normative, numbered control documents for the **media-production** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-video-production-lifecycle.md`](01-video-production-lifecycle.md)
- [`02-video-publication-and-asset-lifecycle.md`](02-video-publication-and-asset-lifecycle.md)
- [`03-media-design-system-and-content-templates.md`](03-media-design-system-and-content-templates.md)
- [`04-production-code-and-web-integration.md`](04-production-code-and-web-integration.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
