+++
id = "0056"
title = "Take the engine from scaffold to ready to use"
status = "done"
priority = "P0"
owner = "engineer"
created = "2026-11-12"
updated = "2026-11-20"
requirements = ["ENG-005", "ENG-006", "ENG-007", "ENG-008", "ENG-010", "ENG-018"]
controls = ["GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10", "GOV-13"]
depends_on = ["0003"]
labels = ["engine", "ready-to-use"]
+++
## Outcome

Owner direction 2026-11-12 ("iya mulai sampai ready to use"): the engine moves
from the scaffold to READY TO USE. Ready to use means a person can build or
install the engine, start it with authentication, load a real model, and call
the inference routes over HTTP with correct results, documented and verified end
to end on this host, and readiness shows which device and backend is in use.

Goal. Close audit gaps G1-G4 of ticket 0003, add the detection route, finish
remote model acquisition, and ship a quickstart that works verbatim.
Architecture. Pure planners and parsers carry the logic (`DeviceDecision`,
detection decode and non-maximum suppression, Hugging Face URL builder) and the
HTTP handlers stay thin, following the existing `Runtime` adapter port.
Tech stack. Rust 2024, axum 0.8, tch 0.27 (libtorch 2.15.0, provisioned from the
PyPI wheel as CI does), reqwest 0.12 (verified in `Cargo.lock`, 2026-11-12).
Spec. `specifications/acceptance-criteria.md`, `contracts/openapi.yaml`,
`contracts/openapi.first-slice.yaml`, `ENG-005`...`ENG-018`.

## Definition of ready to use (acceptance)

- [x] `cargo build` of the engine plus a documented libtorch provisioning step produces a binary that starts with `TORCH_AUTH_JWT_SECRET` set and rejects unauthenticated calls (H5).
- [x] A real image-classification model (not a demo fixture) is exported, installed with its SHA-256 manifest (load re-verifies the digest), loaded, and `POST /classify` returns correct top-k labels for known images (H5).
- [x] `POST /detect` returns contract-shaped detections verified against known boxes (H3).
- [x] `GET /health/ready` reports `accelerator.requested`, `accelerator.selected`, `accelerator.compiled`, and `accelerator.fallback_reason` (H1, H2).
- [x] Remote `huggingface` acquisition verifies the digest, honours the allowlist, confines paths, and emits progress events (H4).
- [x] The README quickstart is executed verbatim on this host and the real output is recorded in the log (H5).
- [ ] fmt, clippy, workspace tests, contract checks, engine pytest, and `torviello_roles check` pass.

## What the operator does

Build (about 10-20 minutes clean), set `TORCH_AUTH_JWT_SECRET`, mint a token
with the documented command, start, `POST /models/{id}/download`, `POST
/models/{id}/load`, then `curl /classify` or `/detect`. Target: under 5 minutes
after the build.

## Log

ging and debugging
No new log event is added to production at above info. `accelerator_fallback`
(warn, emitter `runtime`, fields requested, selected, reason, once per process)
keeps its name; its reason now equals `accelerator.fallback_reason` in
readiness, so every device fallback is diagnosable from `/health/ready` alone.
Acquisition errors keep their existing codes and never log URLs with query
strings or file contents.
## Scope, risks, alternatives
- In scope: G1-G4, `/detect`, Hugging Face acquisition, quickstart, CI cache config. Out of scope (explicit): benchmarks and any local performance number (BLOCKED in 0003 until an isolated Metal and Vulkan host is a registered runner), merge, push.
- Alternative for the device report: put it in `/system` (admin). Rejected: `/system` is not implemented and readiness is public and already the place that reports `backend`.
- Alternative for detection: ship a third-party YOLO export. Rejected: AGPL weights and licences are incompatible with the MIT product. The adapter consumes a documented output layout instead and the demo uses a traced fixture.
- Generic tensor inference has no operation in `openapi.yaml`, so adding one is a contract decision (path count, aliases, schemas). Recorded as BLOCKED by-design below.
- Risk: libtorch cannot be provisioned on this host. Pinned by H5.
## Requirements
- FR-1 The engine MUST report requested, selected, compiled, and fallback reason of the accelerator in `GET /health/ready` without a loaded model.
- FR-2 `POST /detect` MUST validate model task, image, thresholds, and `max_detections`, and MUST return `class_id`, `label`, `confidence`, and `box` in input-pixel coordinates.
- FR-3 A `huggingface` source MUST resolve only to `https://huggingface.co/<repo>/resolve/<revision>/<file>` and MUST pass the same allowlist, size, and digest checks as `https`.
- NFR-1 No test uses a mock of the unit under test; network tests use a real loopback HTTP server.
## Acceptance: hypotheses and proofs
| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | `decide()` is a pure function of (config, support) and yields the documented reason for every cell of the matrix | table test over requested x compiled x present | `DeviceDecision` equals the expected triple per row | any row differs |
| H2 | readiness exposes the decision on a CPU-only host | contract test `GET /health/ready` with metal requested and no feature | `accelerator.requested == "metal"`, `selected == "cpu"`, `fallback_reason == "not_compiled"` | field missing or different |
| H3 | detection decode and NMS return exactly the planted boxes | unit test with a hand-built tensor, then HTTP test against a traced detector fixture | box equality within 1e-3 px; suppressed duplicate absent | extra, missing, or moved box |
| H4 | acquisition rejects a tampered download and accepts the honest one | real loopback HTTP server serving the file, digest altered in the second run | first run `ready`, second `failed` with `model.digest_mismatch`, no file committed | tampered file becomes ready |
| H5 | the documented quickstart works verbatim | run the README commands on this host | classify returns the planted top-1 label for the reference image | any step deviates from the README |
Fault-injection matrix (edit exactly one input):
| ID | Edit | Expected phase, status |
|---|---|---|
| F1 | metal requested, feature absent | readiness 200/503 unchanged, `fallback_reason=not_compiled` |
| F2 | `confidence_threshold=2` on `/detect` | 400 `invalid_input` |
| F3 | non-detection model on `/detect` | 409 `model.task_mismatch` (409 contract response) |
| F4 | digest flipped in the download request | `model.digest_mismatch`, nothing installed |
| F5 | source host not in allowlist | `model.invalid_source` |
| F6 | `/detect` without token | 401 |
## Execution contract: one shot, nothing left open
Preflight gate: network reachable to pypi.org and download.pytorch.org
(libtorch wheel), `torch` and `torchvision` importable by the host Python for
model export, free disk over 10 GiB, host load under 20. If missing, stop and
report. No stubs, TODOs, skips, or deferred spikes. By-design limits are listed
as BLOCKED with a reason. Done means each hypothesis holds on recorded
evidence. If a task fails, stop at it, leave the tree clean, and report the
failing proof. Out of scope: merge, push, deploy, benchmarks.
## Tasks
Each task is test-first: tests, run and see red, implement, run and see green,
commit.
1. `DeviceDecision` planner and readiness `accelerator` (H1, H2, F1). Commit `Report the accelerator decision in readiness (ticket 0056)`.
2. README layout drift G4. Commit `Fix the engine README layout drift (ticket 0056)`.
3. TorchScript end-to-end on CPU with the bundled fixture (H5 part). Commit with Task 4.
4. `POST /detect` adapter, decode and NMS (H3, F2, F3, F6). Commit `Add the detection route (ticket 0056)`.
5. Hugging Face acquisition (H4, F4, F5). Commit `Add Hugging Face model acquisition (ticket 0056)`.
6. Real model export tool, quickstart, docs, traceability (H5). Commit `Document and verify the engine quickstart (ticket 0056)`.
7. CI cache and accelerator build job (G3). Commit `Cache cargo builds and add accelerator build jobs in CI (ticket 0056)`.
## Log
- 2026-11-12 — created; plan written; libtorch 2.15.0 wheel provisioned in the session scratchpad as CI does
- 2026-11-12 — Task 1 (H1,H2,F1): pure DeviceDecision planner (runtime/device.rs, 6 table tests), readiness accelerator object in both OpenAPI files + generated schema, handler + 2 contract tests; libtorch 2.15.0 wheel provisioned as CI does (LIBTORCH=<wheel>/torch, DYLD_LIBRARY_PATH via env because nice strips DYLD_*); cargo test -p torviello-engine --features torchscript -j 2: lib 99 + contract/integration suites all pass incl. TorchScript classify on CPU; clippy --all-targets --all-features -D warnings clean. G4 README layout fixed.
- 2026-11-12 — Task 4 (H3,F2,F3,F6): POST /detect and /api/v1/detect implemented (pure decode/NMS unit tests + 6 HTTP contract tests against a traced planted-box detector through real libtorch; 409 model.task_mismatch added and /classify now enforces task); detect declared in openapi.yaml (501 removed), openapi.first-slice.yaml and the 409 error catalog; fixture exporter torviello_engine.model_export (+4 pytest) writes asset.bin, manifest.json and the registry entry; cargo test -p torviello-engine --features torchscript -j 2 all green; clippy --all-features -D warnings clean. Generic tensor inference has no operation in openapi.yaml: contract decision needed, see BLOCKED notes.
- 2026-11-13 — Task 5 (H4,F4,F5): huggingface source scheme (repository, revision, file) resolves only to https://huggingface.co/<repo>/resolve/<rev>/<file> through segment validation and the allowlist; redirects followed only to https/443/allowlisted hosts (max 4; *.hf.co wildcard added because the live CDN host is us.aws.cdn.hf.co); progress now carries bytes_total and percent while downloading. Tests use real loopback HTTP servers: redirect followed/refused, honest digest activates, tampered body quarantined with model.digest_mismatch. cargo test --workspace --locked and clippy --all-features -D warnings green. Managed-asset deletion (deleteModel) belongs to registry administration (reserved 501, needs persistence + admin role design): BLOCKED by design, not faked.
- 2026-11-13 — Task 6 (H5): quickstart executed verbatim on this host (macOS arm64, debug build, libtorch 2.15.0 from provision_libtorch, MobileNetV3-Small exported by model_export, token from mint_token, loopback port 18741): no token -> 401; /health/ready before load -> 503 with accelerator {compiled:[cpu],requested:cpu,selected:cpu}; load -> ready on cpu; ready after load -> 200 backend cpu; /classify on the PyTorch Hub dog.jpg -> Samoyed 0.693, Pomeranian 0.261, Shetland sheepdog 0.015 (correct); /detect with the classifier -> 409 model.task_mismatch; SIGTERM -> process stopped. No timing recorded as evidence. A metal build with metal requested reported selected metal in /health/ready on this Apple host (functional check only). Docs: README quickstart and status, INSTALL.md pointer, api-inventory.
- 2026-11-13 — Task 7 (G3): ci.yml gains Swatinem/rust-cache (pinned SHA, v2.9.3) on the rust job, compile-only accelerator-metal and accelerator-vulkan jobs (cargo check of both features passes locally), and a weekly/dispatch clean-build job with no cache; the macOS libtorch step uses provision_libtorch. CI cannot run here; the workflow is verified as valid YAML only.
- 2026-11-13 — BLOCKED by design (reason, not deferred): (1) generic tensor inference - openapi.yaml has no operation for it; adding one changes the contract path count, aliases and schemas and needs the API owner decision of ticket 0004; (2) /stt and /tts - no Rust-feasible open-licensed speech runtime path was established (needs a speech model license and size review plus audio codecs); (3) /v1/chat/completions proxy - needs upstream and credential configuration absent from the config schema; (4) managed-asset deletion, /system, registry administration - reserved 501 operations that need the persistence and admin design; (5) WebSocket, OpenTelemetry export, persistence wiring - reserved or feature-gated, not started; (6) Metal and Vulkan device benchmarks - need isolated hosts (ticket 0003).
- 2026-11-13 — Verification 2026-11-13: cargo fmt --check ok; cargo test --workspace --locked green; cargo test -p torviello-engine --features torchscript green; clippy --all-targets --all-features -D warnings clean; contracts check ok; status_tester 73 checks 0 failures (20 implemented, 15 reserved); ruff check ok; roles check ok; pytest scoped to torviello-engine, torviello-roles and the status/contract/CQ-02 enforcer tests: 79 passed. The full enforcer corpus run was abandoned (very slow on the shared host) so it is NOT verified here. CQ-02 500-line bound fixed by splitting acquisition/source.rs and unit_tests/remote.rs.
- 2026-11-13 — status -> review
- 2026-11-20 — review: pass — inspected diffs c0f5de3..ce4f909 (53 files, +2461/-97; no println/dbg!/allow(dead_code), no secrets, files under 500 lines); re-ran at HEAD 1888370: contracts check (artifacts current), status_tester (36 ops, 30 implemented, 6 reserved, 73 checks 0 failures), ruff, roles check, scoped pytest (59 passed), cargo fmt --check, clippy --workspace --all-targets --all-features --locked -D warnings (clean), cargo test --workspace --locked (20 binaries ok), cargo test -p torviello-engine --features torchscript,persistence,telemetry --locked (139 lib + all suites 0 failures); reproduced README quickstart verbatim on this host: digest-verified libtorch 2.15.0 provisioning, MobileNetV3-Small export (10.6 MB + sha256 manifest), no-token 401 problem+json, ready-before-load 503 with accelerator{compiled:[cpu],requested:cpu,selected:cpu}, load -> ready, ready-after-load 200 backend cpu, classify dog.jpg -> Samoyed 0.693/Pomeranian 0.261/Shetland sheepdog 0.015 (matches recorded), SIGTERM stop; build --no-default-features and --features full ok (full needs the documented LIBTORCH step on macOS arm64: tch download-libtorch is known-broken there). Limitations: cargo-audit not installed locally (CI covers); CI workflow changes YAML-validated only.
- 2026-11-20 — evidence: review: pass — reviewer re-ran fmt, clippy --all-features -D warnings, workspace tests, engine torchscript+persistence+telemetry tests (0 failures) and reproduced the README quickstart verbatim at 1888370 (401 unauthenticated, 503 accelerator before load, 200 backend cpu after load, Samoyed 0.693 top-1 on dog.jpg, SIGTERM stop); contracts check, status_tester, scoped pytest, ruff, roles check all green
