+++
id = "0083"
title = "Make the engine deployable to any cloud as self-hosted deployment support"
status = "in_progress"
priority = "P2"
owner = "engineer"
created = "2026-12-22"
updated = "2026-12-22"
requirements = []
controls = ["GOV-07", "GOV-09", "GOV-12", "GOV-13"]
depends_on = []
labels = ["serve", "deployment"]
+++
## Outcome

A container image, Compose files, Kubernetes manifests and a runbook in
torviello-serve, checked against the engine configuration. Self-hosted support
only: no cloud resource, account or registry push, and torviello-cloud stays
proposed.

## Acceptance

- [ ] Manifest tests pass and were seen to fail
- [ ] The image builds; /health/ready and an authenticated route answer
- [ ] The Kubernetes objects pass client-side schema validation

## Log

- 2026-12-22 — created
- 2026-12-22 — started
