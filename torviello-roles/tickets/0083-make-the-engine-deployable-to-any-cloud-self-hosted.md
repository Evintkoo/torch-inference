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

- [x] Manifest tests pass and were seen to fail
- [x] The image builds; /health/ready and an authenticated route answer
- [x] The Kubernetes objects pass client-side schema validation

## Log

- 2026-12-22 — created
- 2026-12-22 — started
- 2026-12-22 — manifest tests: 38 passed; six single-input faults and the runbook token path each failed them first
- 2026-12-22 — image built on arm64 (214MB). compose.yaml: healthy, /health/ready 503 before load and 200 after, /models 401 without token and 200 with, ONNX /infer returned [3,5,7], exit 0 on stop. compose.public.yaml: TLS 1.3 only, /metrics 404, /models 401
- 2026-12-22 — kubeconform v0.7.0 -strict, Kubernetes 1.32: base 2/2 and ingress overlay 4/4 valid; no cluster used
- 2026-12-22 — open, outside this ticket: the torviello-engine/containers image copies config to ./config only, so default.toml's registry path is missing and startup fails (reproduced by layout, not by building it); it also builds without onnx. torviello-docs DEPLOYMENT.md says Kubernetes is not supported
