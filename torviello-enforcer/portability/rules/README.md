# portability rules

Normative, numbered control documents for the **portability** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-supported-platform-matrix.md`](01-supported-platform-matrix.md)
- [`02-feature-isolation-and-toolchain-compatibility.md`](02-feature-isolation-and-toolchain-compatibility.md)
- [`03-platform-support-contract-and-end-of-life.md`](03-platform-support-contract-and-end-of-life.md)
- [`04-cross-platform-filesystem-process-and-network-behavior.md`](04-cross-platform-filesystem-process-and-network-behavior.md)
- [`05-cross-compilation-abi-and-native-runtime-matrix.md`](05-cross-compilation-abi-and-native-runtime-matrix.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
