# Threat Model

Copyright (c) 2026 Torviello.

## Assets

- model weights and integrity metadata;
- operator credentials and bearer tokens;
- inference requests and bounded diagnostic logs;
- the local persistence store.

## Trust boundaries

We do not trust the HTTP boundary, the WebSocket upgrade, the model download
path, or the administrative registry API. We trust the process boundary and
local model cache only after checksum verification.

## Threats and controls

| Threat | Control |
|---|---|
| Unauthorized inference | JWT authentication and role checks |
| Path traversal | confined path resolution and input validation |
| Model substitution | HTTPS and SHA-256 verification before activation |
| Request flooding | rate limiting, body limits, bounded queues |
| Secret leakage | environment injection and log redaction |
| Supply-chain compromise | lockfiles, SBOM, signed release artifacts |

We track residual risks in [TECHNICAL_DEBT.md](TECHNICAL_DEBT.md) and review
them at each release gate.
