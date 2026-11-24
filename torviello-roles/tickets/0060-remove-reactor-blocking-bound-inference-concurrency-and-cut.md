+++
id = "0060"
title = "Remove reactor blocking, bound inference concurrency, and cut request-path copies"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-11-24"
updated = "2026-11-24"
requirements = ["ENG-022"]
controls = ["GOV-06", "GOV-07", "GOV-08", "GOV-09", "GOV-10", "PERF-02"]
depends_on = ["0003"]
labels = ["engine", "performance"]
+++
## Outcome

Inference never runs on a tokio worker thread on any route; in-flight inference is bounded by one pool that sheds the excess with the existing 429 `rate_limited` (Retry-After); and the classify, detect, speech, and tensor request paths copy and allocate less, with every output bit-identical to the pre-change code. Spec: AC-ENG-28, ENG-022, PERF-02.01/.05. Only deterministic proofs (allocation, copy, structural poll, differential) are claimed; no latency claim is made and no wall-clock number from this host is evidence (owner rule 2026-11-12).

## Acceptance

- [ ] H1 no poll of a request future exceeds T_POLL = 10 ms of thread CPU time and health answers before a long classify completes (the detector first failed on the original code)
- [ ] H2 with N permits and N+k concurrent slow requests exactly k are shed with 429 and none are queued
- [ ] H3 a cancelled or disconnected request frees its permit and model reference (references back to 0)
- [ ] H4 classify, detect, stt, tts, and infer outputs are bit-identical to the original code (differential and golden corpus)
- [ ] H5 classify preprocessing allocations are at most 40% of the baseline and the request thread allocates at most 1.25 payloads (the budget first failed on the original code)
- [ ] H6 (runner timing) is recorded as unproven and BLOCKED; no local timing
- [ ] fmt, clippy -D warnings, workspace tests, contract check, status_tester, and the pytest subsets pass

## Log

- 2026-11-24 — created
- 2026-11-24 — started
- 2026-11-24 — Task 0 (facts, no benchmarks run). Versions from Cargo.lock 2026-11-24: tokio 1.54.1, axum 0.8.9, tch 0.27.0 (libtorch 2.15.0 via LIBTORCH=~/.cache/torviello/libtorch/torch), image 0.25.10. context7 was not usable in this session (its MCP server only offers an authenticate call), so the two facts the design rests on were read from the vendored tokio-1.54.1 source instead: a spawn_blocking closure cannot be aborted once it runs (src/task/blocking.rs lines 106-114), so the permit and the ModelGuard must be moved INTO the closure to bound real threads and keep references accurate after a client disconnect; tch 0.27 exposes set_num_threads(i32). Q1 (overload status): the contract already has it. AppError::TooManyRequests is 429 code rate_limited with Retry-After (src/error.rs, src/security.rs); /tts and /api/v1/tts already document 429, but /classify, /detect, /stt, /infer, /tts/stream and the /api/v1 aliases did not, and openapi.first-slice.yaml referenced a RateLimited response it never defined. Decision: the pool sheds with that same error; 429 is added to the inference routes in both OpenAPI files and the schemas regenerated. Q2 (panic strategy): NO catch_unwind in src/ or tests/, but unwinding is relied on indirectly: tokio converts a panic in a spawn_blocking closure into a JoinError that model load, TTS and the WebSocket media path map to AppError::Internal, and ModelGuard::drop decrements slot references during unwinding so unload drain terminates. panic=abort would turn a panicking inference into a process abort and leave drain semantics unproven, so the profile keeps panic=unwind and says so. Reactor blockers found by reading the routes: /classify, /detect, /stt and /infer run decode, preprocessing and the forward pass directly in the async handler; /tts and the WebSocket media path already use spawn_blocking but with no concurrency bound.
- 2026-11-24 — Task 0/1 instrument validity (the instruments must be able to fail; both were run against the ORIGINAL code first, no benchmarks). H1 reactor detector: tests/support/poll_timer.rs times every poll of the request future in per-thread CPU time (cpu-time crate, so preemption is not counted); a runtime with ONE worker serves a classify carrying a 4000x4000 flat PNG (a few hundred bytes on the wire, 48 MB of real decode work) and a concurrent GET /health/live. Original code: 'cargo test --features torchscript --test reactor' H1 test FAILED with 'health finished 2 and classify 1 (health must be first); longest poll 1.818985s vs T_POLL 10ms: inference ran on the reactor'. Detector self-test (committed, T-REACT-0): a real handler that burns 30 ms of CPU inside one poll is flagged, ok. H5 allocation counter: allocation-counter 0.8.1 (thread-local, test crates only, so unsafe_code=forbid stays). Baseline of the original classify normalize over five fixture images (gradient PNG 64x48, JPEG 96x96, grey PNG 40x40, RGBA PNG 33x21, PNG 32x32) frozen in tests/unit/alloc_baseline.rs: channels 1 = 44 allocations / 186413 bytes, channels 3 = 74 / 402183, channels 4 = 84 / 448628. T_ALLOC = 40% of that count (17, 29, 33), frozen now. The H5 budget test run against the original code FAILED: 'H5 violated: channels 1: 44 allocations over the budget 17'. Copy baseline (tests/integration/test_copy_baseline.rs, T-COPY-0): one classify request carrying a 1080748-byte incompressible PNG allocated 6220717 bytes (5.76 payloads) on the request thread in the original code (this includes the decode the old handler ran there, plus the to_vec payload copy and the multipart copy). T_COPY frozen now: at most 1.25 payloads on the request thread after the change. The H1 and H5 budget tests are held back and committed with the tasks that make them pass (Tasks 3 and 4) so every commit stays green.
