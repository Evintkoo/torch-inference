+++
id = "0058"
title = "Add WebSocket streaming, generic tensor inference, and text to speech"
status = "done"
priority = "P1"
owner = "engineer"
created = "2026-11-13"
updated = "2026-11-20"
requirements = ["ENG-007", "ENG-008", "ENG-009", "ENG-011"]
controls = ["GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10", "GOV-13"]
depends_on = ["0057"]
labels = ["engine", "websocket", "tensor", "tts"]
+++
## Outcome

Owner direction 2026-11-13: "do it based on best practices"; decisions that were
parked as "waiting for owner" are delegated to the engineer. The ticket-0004
API-style item stays with the product manager; this ticket makes the engine-side
design concrete and implements it. Goal: a versioned WebSocket protocol, a
generic tensor operation, and text to speech where it can be done correctly.
Architecture: pure codecs and planners (frame envelope, tensor envelope, text
front end) over the existing `Runtime` port; handlers stay thin. Tech stack:
axum 0.8 `ws` feature, tungstenite client for tests, tch 0.27 (verified in
`Cargo.lock`, 2026-11-13). Spec: realtime-transports.feature, ENG-007..011;
the contract additions below.

## Acceptance

- [x] Full enforcer pytest corpus run once; engine-unit failures fixed, others reported unchanged.
- [x] cargo-audit warnings checked for age and upgraded where a compatible release exists.
- [x] H1 a real WebSocket client completes a session on `/ws/audio` against the real server and receives a transcript frame carrying its `id` and the connection correlation id.
- [x] H2 protocol violations close with the documented close codes (oversize 1009, binary 1003, bad JSON or state 4400) and never panic the server.
- [x] H3 unauthenticated upgrade is refused with 401 before the socket opens.
- [x] H4 `/infer` returns exact tensor values from a traced affine module and rejects oversize, bad dtype, and shape/data mismatch with problem+json.
- [x] H5 a TTS decision backed by a verified licence and size, with either a working tested slice or a BLOCKED entry with the exact reason.
- [x] fmt, clippy --all-features -D warnings, workspace tests incl. torchscript/persistence/telemetry, contract check, pytest, roles check pass.

## Owner-delegated best-practice decisions

1. WebSocket protocol `torviello.v1`: JSON text frames only; envelope
   `{v:1, type, id?, correlation_id}`; auth is the normal bearer header at the
   HTTP upgrade (no token in URLs, so browsers need a gateway; documented);
   `Sec-WebSocket-Protocol: torviello.v1` required; frame size capped by
   `max_frame_bytes`; server ping every 20 s, close after two missed pongs;
   close codes 1000 normal, 1001 going away/idle, 1003 binary not accepted,
   1009 too big, 1011 internal, 4400 protocol violation, 4429 rate limited.
   Media travels base64 inside JSON so frames stay text and bounded.
   Alternatives: binary PCM frames (rejected: contradicts the text-only,
   bounded-frame requirement and complicates validation), SSE (kept for download
   progress, unidirectional).
2. Tensor operation `POST /infer` (`inferTensor`): float32 only, rank at most 8,
   at most 1 048 576 elements in and out, JSON `{model_id, input:{dtype, shape,
   data}}`; errors reuse problem+json. Alternatives: raw binary body (rejected:
   not self-describing), multi-input (deferred by design: the adapter port has
   one input tensor; adding more is a port change with its own contract
   revision).
3. TTS: SpeechT5 plus HiFi-GAN (both MIT) scripted into one module with an in-module decode loop; alternatives rejected on licence (vits-ljs needs the GPL espeak phonemizer; mms-tts is non-commercial) or cost (Bark).

## Plan

Fault-injection (one input edited each): F1 text frame over the cap; F2 binary
frame; F3 invalid JSON; F4 audio before config; F5 unknown message type; F6
upgrade without token; F7 tensor shape/data mismatch; F8 unsupported dtype; F9
oversize tensor. Preflight: libtorch from ticket 0056, network for model
downloads, host load under 20. No stubs; a failing task stops the run with the
tree clean; by-design limits are BLOCKED with a reason.
Tasks (test-first, one commit each): 1 audit fixes and pytest corpus; 2 tensor
operation; 3 WebSocket; 4 TTS; 5 docs and verification.

## Log

- 2026-11-13 — created from owner direction
- 2026-11-13 — Task 2 done (H4, F7-F9): POST /infer (inferTensor) added to openapi.yaml and the first slice with TensorValue and TensorRequest schemas; handler validates float32, rank <= 8, positive dims, <= 1048576 elements, shape/data agreement, finite values (400 invalid_input, 413 payload_too_large, 415 for non-JSON, 409 model.task_mismatch); Head::Tensor on the TorchScript adapter; engine-demo-affine fixture (y = 2x + 1) exported by model_export tensor-fixture. Tests: 2 validation unit tests and 5 contract tests through real libtorch (exact values, rank-1, malformed, oversize/content type, unloaded/task mismatch). Counts now 36 operations (23 implemented, 13 reserved). clippy --all-features, workspace tests, status_tester green.
- 2026-11-13 — Task 3 done (H1-H3, F1-F6): torviello.v1 WebSocket protocol defined in openapi.yaml (WsClientMessage, WsServerMessage, Sec-WebSocket-Protocol header, close codes, limits) and the first slice; /ws/audio, /ws/classify and /ws/detect implemented: pure codec (5 unit tests), session loop with ping/pong (two missed pongs close 1001), frame cap with close 1009, binary close 1003, protocol violations close 4400, recoverable errors keep the session, per-session slot from max_queue_depth (503 when full), bearer auth at upgrade (401), subprotocol required (400), inference on spawn_blocking with audit. 7 integration tests with a real tokio-tungstenite client against the real engine process through real libtorch (planted stt, classifier and detector fixtures). Shared classify_images extracted so HTTP and WebSocket use one path. TORCH_WS_PING_INTERVAL_MS added. Counts: 36 operations, 26 implemented, 10 reserved. clippy --all-features, workspace tests and torchscript+persistence+telemetry tests green.
- 2026-11-13 — Task 4 done (H5): /tts and /tts/stream (and /api/v1 aliases) implemented. Decision (owner-delegated best practice): SpeechT5 (microsoft/speecht5_tts, MIT) with the SpeechT5 HiFi-GAN vocoder (MIT) and one CMU ARCTIC x-vector (MIT dataset), chosen over vits-ljs (MIT but needs the GPL espeak phonemizer), mms-tts (non-commercial licence) and Bark (multi-stage generation too heavy); verified licences through the Hugging Face API; asset about 640 MB, exported locally by model_export tts, not committed. Runtime port extension: Head::Synthesis ([1,tokens] float ids in, [1,samples] waveform out; the autoregressive decode loop runs inside one scripted module, the voice is part of the asset) plus a character-level text front end in Rust driven by the model labels (tested). Contract: 24 kHz mono PCM (audio/L16) or WAV, headers X-Model-Id/X-Sample-Rate/X-Request-Id, stream chunks of at most 9600 bytes; by-design limits stated in the contract: one voice, speed and pitch must be 1.0, text over 5000 characters or 400 tokens is 413, stream synthesizes before the first chunk. Real proof on this host through the engine itself: /tts output transcribed by /stt came back as THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG, TORCH INFERENCE RUNS LOCALLY, GOOD MORNING (exact). CI-able tests: 5 contract tests with a tone fixture through real libtorch, 5 text front end tests, 2 request validation tests, pcm/wav encoder test. Also fixed a contract defect from ticket 0057: model task values are now stt and tts (the ModelSummary enum), not transcription. Counts: 36 operations, 30 implemented, 6 reserved. Full enforcer corpus run (33 minutes, nice 10): 308 passed, 3 failed, all three status_tester count assertions that raced my in-progress contract edits; they pass on the final tree. CQ-02 also found a dead_code allow in the new code, removed.
- 2026-11-13 — status -> review
- 2026-11-13 — Audit: both cargo-audit warnings pre-dated this work (same versions locked at 527c5c2). rustix 1.1.5 -> 1.1.6 (cargo update --precise); dev-only serde_yaml (unmaintained, unsafe-libyaml RUSTSEC-2024-0449) swapped for the maintained drop-in serde_norway via package alias. cargo audit now reports no warnings. Full enforcer pytest corpus: no failures outside the engine unit. Clippy default and all-features -D warnings green (unused_async fixed for non-persistence builds); workspace tests and torchscript,persistence,telemetry tests green.
- 2026-11-20 — review: pass — inspected diffs 989bb92,cfed93e,86ab770,1888370 (86 files ce4f909..1888370 with 0057; no println/dbg!/allow(dead_code), no secrets, no skipped/ignored tests); re-ran at HEAD 1888370: cargo test -p torviello-engine --features torchscript,persistence,telemetry --locked — websocket 7 integration tests passed (real tokio-tungstenite client against real engine through real libtorch: session transcript frame, close codes 1009/1003/4400, 401 before upgrade, subprotocol 400), tensor 5 contract tests passed (exact affine values through libtorch, oversize/dtype/shape rejections), tts 5 + stt 4 contract tests passed (tone fixture), transport limits 4 passed; status_tester counts match contract exactly (36 ops, 30 implemented, 6 reserved); clippy --all-features -D warnings clean; workspace tests green; rustix 1.1.6 and serde_norway swap verified in Cargo.lock (locked builds pass). Limitations: cargo-audit re-run not possible locally (not installed; recorded audit entry reports no warnings); full enforcer corpus not re-run by reviewer (recorded: 308 passed, 3 raced status assertions pass on final tree).
- 2026-11-20 — evidence: review: pass — reviewer re-ran websocket 7/7, tensor 5/5, tts 5/5, stt 4/4 contract/integration tests through real libtorch at 1888370; status counts 36/30/6 match the contract; clippy --all-features and workspace tests green; locked Cargo.lock carries the rustix 1.1.6 and serde_norway audit fixes
