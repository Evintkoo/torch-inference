+++
id = "0083"
title = "Make the engine deployable to any cloud as self-hosted deployment support"
status = "done"
priority = "P2"
owner = "engineer"
created = "2026-12-22"
updated = "2026-12-23"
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
- 2026-12-23 — follow-up (user approved): torviello-engine image as-is built, then exited 1 with startup_failed; fixed (registry and model paths, engine,onnx, trixie because bookworm cannot link ONNX Runtime, compose build context and state volume). Fixed image on arm64: /health/live 200, /models 401 without token, ONNX /infer [3,5,7]
- 2026-12-23 — release.yml now runs the image before pushing (not yet run on GitHub); manifest tests run in rules-check via the enforcer testpaths; enforcer suite 539 passed, 2 skipped (test_hostgate f3 failed once on a first run, passed on rerun)
- 2026-12-23 — security: one rate limiter ran before auth for every route, so anonymous traffic could 429 valid tokens and probes (against ENG-018). Now separate authenticated and anonymous budgets, health and metrics exempt while public, failed JWKS fetches retried at most once per 10 s. Public edge publishes client routes only. Engine tests red then green (419 passed); live: 10 bad tokens 401x3 then 429, valid token then 200x3, probes unaffected
- 2026-12-23 — closed at the owner's request. Evidence: PR #60 merged into main, main CI success; the release workflow dry run built the engine image and its smoke test passed. Not verified: a real cloud VM, cluster or identity provider.
