# security rules

Normative, numbered control documents for the **security** domain. Each document states scope, numbered requirements, prohibited conditions, assessment, and required evidence.

## Documents

- [`01-threat-model-and-security-requirements.md`](01-threat-model-and-security-requirements.md)
- [`02-identity-authentication-and-account-lifecycle.md`](02-identity-authentication-and-account-lifecycle.md)
- [`03-authorization-and-administrative-access.md`](03-authorization-and-administrative-access.md)
- [`04-input-file-and-resource-security.md`](04-input-file-and-resource-security.md)
- [`05-secrets-cryptography-and-sensitive-data.md`](05-secrets-cryptography-and-sensitive-data.md)
- [`06-software-and-model-supply-chain.md`](06-software-and-model-supply-chain.md)
- [`07-vulnerability-response-and-assurance.md`](07-vulnerability-response-and-assurance.md)
- [`08-network-boundaries-and-transport-security.md`](08-network-boundaries-and-transport-security.md)
- [`09-privacy-data-minimization-and-inference-boundaries.md`](09-privacy-data-minimization-and-inference-boundaries.md)
- [`10-secure-defaults-and-abuse-resilience.md`](10-secure-defaults-and-abuse-resilience.md)
- [`11-application-security-testing-and-control-coverage.md`](11-application-security-testing-and-control-coverage.md)
- [`12-personnel-security-and-human-access-lifecycle.md`](12-personnel-security-and-human-access-lifecycle.md)
- [`13-physical-workspace-remote-work-and-asset-protection.md`](13-physical-workspace-remote-work-and-asset-protection.md)

## Rule text

The documents in this directory are authoritative. The generated tests in `../tests/` enforce them against product source. Read `../trails/00-references-trails.md` for source provenance and requirement mapping.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
