# Protobuf Wire Encoding for the Inference Routes Implementation Plan

Part 1 is the plan; Part 2 is the test specification.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`. Steps use `- [ ]` checkboxes.

**Goal:** Every inference route (`/infer`, `/classify`, `/detect`, `/stt`, `/tts`, `/tts/stream` and their `/api/v1` aliases) accepts a Protocol Buffers request body and, where it returns a structured result, returns a Protocol Buffers envelope on request, with results identical to the JSON/multipart path.

**Architecture:** One `.proto` contract (`torviello-engine/contracts/proto/torviello/v1/inference.proto`, package `torviello.v1`) is compiled at build time by `protox` (a pure-Rust protobuf compiler, so no `protoc` on any host or CI runner) into `prost` types. A small `api::wire` module owns media-type detection, `Accept` negotiation, decoding, and envelope conversion. Each handler decodes either wire into the form struct it already has, so validation, limits, admission, audit, and inference stay one code path. Errors stay RFC 9457 `application/problem+json` on every wire.

**Tech Stack:** (verified 2026-12-09 with `cargo search`) prost 0.14.6 (already in `Cargo.lock` via opentelemetry-otlp), prost-build 0.14.6, protox 0.10.0, axum 0.8, Rust 1.96.1 locally / 1.100.1 in CI.

**Spec:** none; derived from this conversation ("does the internal endpoint use protobuf? if not plan the spec then execute"; scope chosen: all inference routes). Normative home: ENG-021 (§5 obligation added), AC-ENG-27, `api-contract-versioning.feature`.

**Status:** ✅ DONE (commit f32e9cd8; CI run 48393819693 green)

## What the operator does

Nothing changes for an operator: no flag, no config key, and no new port. A client opts in per request with `Content-Type: application/x-protobuf` (or `application/protobuf`) and/or `Accept: application/x-protobuf`. An operator who wants to see adoption or decode failures reads `wire_requests_total{route,wire,outcome}` on `/metrics` (under 1 minute).

## Logging and debugging

| Event / signal | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `wire_requests_total` counter | metric | `observability::wire_request` | `route` (infer, classify, detect, stt, tts), `wire` (json, protobuf, multipart), `outcome` (decoded, rejected) | one per inference request |
| `wire_rejected` | debug | `api::wire::decode` | `route`, `wire`, `bytes` (body length) | one per rejected body |

- Production runs at info: a decode failure is a 400 `invalid_input` (already counted in `http_requests_total`) and now also `wire_requests_total{outcome="rejected"}`, which says which wire failed, so it is diagnosable without debug logs.
- Redaction: no body bytes, text, model output, or decoder error strings are logged; `bytes` is a length only.
- Alert rule (hand-off, not in repo): a sustained `rejected/decoded` ratio above 5% for one wire signals a client on a mismatched `.proto` revision.
- Each signal has a test (T-WIRE-08, T-WIRE-09).

## Scope

In: the six inference operations above, their aliases, the `.proto` contract, OpenAPI media types, the requirement/feature/check text, the API inventory, a metric, and tests.

Out (by design, stated with reasons):
- **WebSocket sessions** (`/ws/*`): their frames are a separate JSON protocol (ENG-013); binary frames already carry raw media. A protobuf frame codec is a separate contract change.
- **`/v1/chat/completions`**: an OpenAI-compatible proxy (ENG-012); its wire is fixed by that compatibility, and it is a reserved 501.
- **Catalog, admin, health, and system routes**: not inference; JSON stays.
- **Error bodies**: RFC 9457 `application/problem+json` is a contract assurance requirement, so errors are never protobuf.
- **gRPC**: not requested; HTTP content negotiation reuses auth, limits, metrics, and aliases unchanged.

### Stack and versions

| Component | Version | Why |
|---|---|---|
| prost | 0.14.6 | runtime encode/decode; already in the lockfile |
| prost-build | 0.14.6 (build-dep) | Rust codegen from a descriptor set |
| protox | 0.10.0 (build-dep) | pure-Rust `.proto` compiler; no `protoc` binary needed |

### Gaps this plan closes

1. The `/infer` tensor path parses up to 1,048,576 floats from JSON text; protobuf sends them as packed little-endian `float` (4 bytes each) with no float parsing.
2. Image and audio uploads use multipart; protobuf `bytes` fields decode as zero-copy slices of the request buffer (`prost` with `bytes` config), so the upload path keeps the ticket-0060 "at most one copy" property.
3. There is no typed, versioned, language-neutral schema for service-to-service callers.

## Alternatives considered

| Option | Verdict |
|---|---|
| `prost-build` + system `protoc` | Rejected: needs `protoc` on every dev host and CI runner. |
| Hand-written `#[derive(prost::Message)]` structs | Rejected: two sources of truth (the `.proto` and the Rust structs) that can drift. |
| **`protox` + `prost-build` in `build.rs`** | **Chosen:** one source of truth, pure Rust, deterministic. |
| Separate gRPC (`tonic`) server | Rejected: a second listener means auth, limits, and shutdown are duplicated. |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| The protobuf path validates less than JSON/multipart | Both wires decode into the same form struct; one validation function | T-WIRE-04 (table of invalid inputs on both wires) |
| Field numbers drift from the published contract | A hand-encoded request built from the `.proto` numbers, sharing no code with the generated types | T-WIRE-06 |
| Results differ between wires | Differential test: same input on both wires, equal `data` | T-WIRE-03 |
| `Accept` mis-negotiation breaks existing JSON clients | Default stays JSON for JSON/multipart requests; negotiation table test | T-WIRE-01, T-WIRE-02 |
| Body size bypass | Protobuf bodies pass the same `enforce_limits` middleware | T-WIRE-05 |
| Build breaks without network or `protoc` | protox is a Cargo dependency; CI builds from the lockfile | CI rust jobs |

## Requirements

- **FR-1** The six operations MUST accept a request body with media type `application/x-protobuf` or `application/protobuf` that decodes as the `torviello.v1` request message named in the OpenAPI `x-protobuf-message` extension.
- **FR-2** `/infer`, `/classify`, `/detect`, and `/stt` (JSON response format) MUST return the `torviello.v1` response message with `Content-Type: application/x-protobuf` when negotiation selects protobuf.
- **FR-3** Negotiation: the highest `Accept` q-value between protobuf and JSON wins, with `*/*` and `application/*` counting toward both; a tie, or no `Accept`, keeps the request's own wire (a protobuf request gets a protobuf response; a JSON or multipart request gets JSON).
- **FR-4** A protobuf request MUST meet exactly the same validation, limits, and status mapping as the JSON/multipart request for that operation. An undecodable body is 400 `invalid_input`.
- **FR-5** Errors MUST remain RFC 9457 `application/problem+json` regardless of the wire.
- **FR-6** `/tts` and `/tts/stream` responses MUST stay audio (`audio/L16`, `audio/wav`); only the request body gains protobuf.
- **NFR-1** Results MUST be bit-identical between wires for the same input (floats compared exactly).
- **NFR-2** No new runtime dependency beyond `prost`; no `protoc` binary needed anywhere.
- **NFR-3** Line coverage stays at or above the 99% gate.

## Acceptance: hypotheses and proofs

| ID | Hypothesis | Experiment | Falsified if |
|---|---|---|---|
| H1 | Protobuf and JSON/multipart give identical results | T-WIRE-03 runs each route on both wires with the same input | any `data` field differs |
| H2 | Every invalid input fails identically on both wires | T-WIRE-04 table | any status or `code` differs |
| H3 | The wire format is the published `.proto`, not an artifact of generated code | T-WIRE-06 hand-encodes `ClassifyRequest` from field numbers | the engine rejects it or results differ |
| H4 | Negotiation follows FR-3 | T-WIRE-01 table, T-WIRE-02 over HTTP | any row's wire differs |
| H5 | Existing clients are unaffected | full existing suites plus `endpoint_usage` | any existing test fails |

Thresholds: `T_EQUAL` = exact equality (no float tolerance); `T_COVERAGE` = 99% lines.

Fault-injection matrix (edit one input, expect status and code):

| F | Edit | Expected |
|---|---|---|
| F1 | protobuf body truncated by one byte | 400 `invalid_input` |
| F2 | `top_k` = 0 | 400 `invalid_input` |
| F3 | 129 images with `max_batch_size` 8 | 413 `payload_too_large` |
| F4 | tensor `shape` [2,2] with 3 values | 400 `invalid_input` |
| F5 | detect `confidence_threshold` = 1.5 | 400 `invalid_input` |
| F6 | stt `response_format` = "xml" | 400 `invalid_input` |
| F7 | tts `voice` = "other" | 400 `invalid_input` |
| F8 | body larger than `max_body_bytes` | 413 `payload_too_large` |
| F9 | `Content-Type: application/x-protobuf` on an unknown `model_id` | 404 |

Given/When/Then: Given a loaded classifier, When a client posts a protobuf `ClassifyRequest` with `Accept: application/x-protobuf`, Then the response is 200 `application/x-protobuf` and decodes to the same classifications as the multipart request (FR-1, FR-2, NFR-1, T-WIRE-03).

## Execution contract: one shot, nothing left open

- **Preflight gate:** nothing is needed from Evint. Cargo can reach crates.io (verified with `cargo search`); libtorch is cached at `~/.cache/torviello/libtorch`; host load is checked before each Cargo run.
- No stub, TODO, skip, or xfail. Every listed test exists and passes.
- Done means: engine clippy is clean on 1.96.1 and 1.100.1; fmt is clean; every engine test binary passes with `--all-features`; `contracts.py check` and the enforcer suite pass; coverage stays at or above 99%; CI is green on `manual-review`.
- If it fails partway: stop at the failing task, leave the tree clean, and report.
- Out of scope: merging to main.

## Global Constraints

`-j 2`, `nice -n 10`, no overlapping Cargo runs; no mocks (real router, real traced models).

## Review Focus

1. That the protobuf path cannot skip a validation the JSON path runs.
2. `Accept` parsing edge cases (q=0, case, parameters).
3. Zero-copy `bytes` decode.

## Decisions (all settled)

- `application/x-protobuf` is the canonical response type; `application/protobuf` is accepted on requests.
- Package `torviello.v1`; errors stay problem+json.
- proto3 `optional` marks fields whose absence means "use the default".

## File Structure

| Source | Test |
|---|---|
| `contracts/proto/torviello/v1/inference.proto` | `tests/contract/test_protobuf.rs` (T-WIRE-03..07) |
| `services/engine/build.rs` | built by every test run |
| `services/engine/src/api/wire/mod.rs` | inline `#[cfg(test)]` (T-WIRE-01, 08) |
| handlers `tensor`, `classify`, `detect`, `stt`, `tts` | `tests/contract/test_protobuf.rs` |
| `src/observability.rs` (`wire_request`) | `test_protobuf.rs` T-WIRE-09 |

## Tasks

### Task 1: Contract and codegen
- **Creates:** `inference.proto`, `build.rs`. **Modifies:** `Cargo.toml` (prost; build-deps prost-build and protox).
- [ ] Write the `.proto`; add `build.rs`; `cargo build` → generated types compile.
- Commit with the feature (single commit for the change, see Task 4).

### Task 2: `api::wire` (test-first)
- **Interfaces:** `fn request_wire(&HeaderMap) -> RequestWire`; `fn response_is_protobuf(&HeaderMap, RequestWire) -> bool`; `fn decode<M>(route, Bytes) -> AppResult<M>`; `fn protobuf<M: Message>(&M) -> Response`; `fn meta(Meta) -> pb::Meta`.
- [ ] T-WIRE-01 negotiation table → FAIL → implement → PASS.

### Task 3: Handlers (test-first)
- [ ] Write `test_protobuf.rs` (T-WIRE-02..09) → FAIL (415 from the JSON-only/multipart-only handlers) → implement each handler's protobuf branch → PASS.

### Task 4: Contract text and gates
- [ ] OpenAPI media types plus `x-protobuf-message`; `contracts.py generate`/`check`; ENG-021 §5 bullet; feature scenario; AC-ENG-27 scenario; API inventory "Wire encodings" section; contracts README.
- [ ] Run the gates; commit `feat(engine): accept and return protobuf on the inference routes`; push; run CI until green.
- **Acceptance:** H1–H5, F1–F9.

Rollout and rollback: purely additive and opt-in per request (a client must send a protobuf media type); rollback is a revert of the commit. Hand-off: client teams get `contracts/proto/torviello/v1/inference.proto`.

# Part 2: test specification

`tests/contract/test_protobuf.rs` (`[[test]] name = "protobuf"`, `#![cfg(feature = "torchscript")]`):

- `T-WIRE-02 accept_negotiation_selects_the_response_wire_over_http`: a protobuf classify request with no `Accept` → protobuf; with `Accept: application/json` → JSON; a multipart request with `Accept: application/x-protobuf` → protobuf.
- `T-WIRE-03 each_route_returns_the_same_result_on_both_wires`: infer (affine), classify (2 images, top_k 3), detect, stt (wav), tts (pcm bytes equal).
- `T-WIRE-04 invalid_protobuf_requests_fail_like_their_json_twins`: F1–F7, F9 with status and `code` asserted, plus the problem+json content type.
- `T-WIRE-05 an_oversize_protobuf_body_is_413` (F8).
- `T-WIRE-06 a_hand_encoded_classify_request_matches_the_published_field_numbers`: a local varint/length-delimited encoder (no `prost`).
- `T-WIRE-07 aliases_accept_protobuf`: `/api/v1/classify` equals `/classify`.
- `T-WIRE-09 wire_metrics_count_decoded_and_rejected_bodies`: scrape `/metrics` before and after.

`src/api/wire/mod.rs` inline tests:
- `T-WIRE-01 negotiation_table`: rows of (`content-type`, `accept`) → expected wire, including q=0, uppercase, parameters, `*/*`, `application/*`, ties.
- `T-WIRE-08 undecodable_bodies_are_invalid_input`.
