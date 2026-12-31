+++
id = "0094"
title = "Sign the Torviello Serve downloads for macOS and Windows"
status = "blocked"
priority = "P2"
owner = "engineer"
created = "2026-12-31"
updated = "2026-12-31"
requirements = []
controls = ["GOV-11", "REL-02"]
depends_on = ["0093"]
labels = ["serve", "release"]
+++
## Outcome

The macOS download holds programs signed with a Developer ID and notarised, and the Windows download programs signed with Authenticode; the manifest of each says signed.

## Acceptance

- [ ] A release run shows both manifests with signing.signed true
- [ ] and the macOS notarisation Accepted
- [ ] On a clean Mac and a clean Windows computer the downloaded programs start without an unsigned-program warning

## Log

- 2026-12-31 — created
- 2026-12-31 — Needed from the owner. (1) Apple Developer Program membership. (2) A Developer ID Application certificate exported as .p12 with its password: secrets MACOS_CERTIFICATE_P12 (the file, base64) and MACOS_CERTIFICATE_PASSWORD. (3) An App Store Connect API key for notarytool: secrets APPLE_API_KEY_P8 (the .p8 file's text), APPLE_API_KEY_ID, APPLE_API_ISSUER_ID. (4) A Windows code signing certificate as .pfx with its password: secrets WINDOWS_CERTIFICATE_PFX (the file, base64) and WINDOWS_CERTIFICATE_PASSWORD. Azure Trusted Signing, or a certificate whose key stays on a hardware token or cloud HSM (usual for newly issued public certificates), is the alternative and needs a signing step that is not written.
- 2026-12-31 — Built without them: torviello-serve/packaging/signing.py and release.yml. Without secrets the downloads are unsigned and the manifest and job summary say so. Tests (torviello-serve/tests/contract/test_signing.py) cover the decision and a real ad-hoc codesign with verification on macOS. Unverified: Developer ID signing, the keychain steps after the import, notarisation, signtool. The workflow gives the secrets only to tag pushes and runs by hand on main; anyone who can push a branch can still edit the workflow, so an environment limited to main and v* tags is the stronger guard if wanted.
- 2026-12-31 — status -> ready
- 2026-12-31 — started
- 2026-12-31 — blocked: Waiting for the owner to provide the certificates. The owner unblocks it by adding the repository secrets MACOS_CERTIFICATE_P12, MACOS_CERTIFICATE_PASSWORD, APPLE_API_KEY_P8, APPLE_API_KEY_ID, APPLE_API_ISSUER_ID, WINDOWS_CERTIFICATE_PFX and WINDOWS_CERTIFICATE_PASSWORD.
- 2026-12-31 — Correction after review; replaces the list in the first entry. (1) Apple: Developer Program membership. A Developer ID Application certificate, which only the Account Holder can create, exported as .p12 with its password: secrets MACOS_CERTIFICATE_P12 (the file, base64) and MACOS_CERTIFICATE_PASSWORD. An App Store Connect team key (an individual key cannot use notaryTool): secrets APPLE_API_KEY_P8 (the .p8 file's text), APPLE_API_KEY_ID, APPLE_API_ISSUER_ID. (2) Windows: no .pfx. Since June 2023 a public certificate's key must be in a hardware module. Choose Azure Artifact Signing (formerly Trusted Signing) or a certificate authority's cloud HSM, and check eligibility first: on 2026-12-31 Artifact Signing's public trust is offered to organisations in the US, Canada, the EU, the UK, Australia, New Zealand, Japan, South Korea, Singapore, Switzerland, Norway and Israel, and to individuals in the US and Canada. The signing step and its secrets are written once that is chosen; until then Windows stays unsigned. No Windows secret is to be added now.
- 2026-12-31 — To set up in GitHub: an environment named release-signing holding the five Apple secrets (in the environment only, not as repository secrets), its deployment branches and tags limited to main and v*, a required reviewer if wanted; and a ruleset on who may create v* tags. The workflow gives the secrets to one job, sign-serve, which runs no dependency code and stops if the commit is not on main.
- 2026-12-31 — blocked: Waiting for the owner: the Apple secrets MACOS_CERTIFICATE_P12, MACOS_CERTIFICATE_PASSWORD, APPLE_API_KEY_P8, APPLE_API_KEY_ID and APPLE_API_ISSUER_ID in the environment release-signing, and a choice of Windows signing service.
- 2026-12-31 — Stronger than the earlier entry, and in this order. (1) First create the environment release-signing with its rules, before any secret is added anywhere: GitHub creates an environment without rules the first time a workflow names it. Its rules: a required reviewer (asked for, not optional), deployment limited to main and v* tags, plus a ruleset on who may create v* tags. A tag run uses the workflow of the tagged commit itself, so the workflow's check that the commit is on main cannot stop a hostile tag; only the reviewer and the ruleset can. (2) Only then add the five Apple secrets, to that environment alone.
