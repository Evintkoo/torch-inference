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
