# Engine per-process evaluation — tables

Markdown copy of `engine-process-evaluation.xlsx`, generated from `results.json` and `inventory.json` by `benchlib.process_eval.report`. Findings and context are in [README.md](README.md). Wall = client round trip; CPU = engine user+system time; CPU util is in percent of one core; RSS in MiB.

## Summary

| Item | Value |
|---|---|
| Date | 2026-12-15 |
| Host | Apple M4, 10 logical CPUs, 24.0 GiB, macOS 26.6.2 |
| Engine binary | /Users/evintleovonzko/Documents/projects/evint/torch-inference/target/release/torviello-engine (sha256 ec57b66a0fca537c27db232f87f9a217dae5f14b14b449c436cb677dd9144c17) |
| Build | cargo build --release --locked --no-default-features --features torchscript -j 2 (LIBTORCH=libtorch 2.15.0 from torviello_engine.provision_libtorch) |
| Revision | 3ff200166e4fadb5ffef2f03f8e2aecbab0eb706 |
| libtorch | /Users/evintleovonzko/.cache/torviello/libtorch/torch/lib |
| Host load (1/5/15 min) | start (12.5, 17.7, 37.5); end (12.4, 16.7, 35.7) |
| Inventory | 168 processes. Direct: 32; Not in this build (feature off): 14; Not measured (needs network, OIDC issuer or config change): 9; Split out on the Stages sheet (engine debug log): 19; Stage of the Eval row (cost inside its totals): 85; Unwired: no runtime path calls it: 9 |
| Method | Black-box: the release binary is started with the bench's own engine assets (6 demo models + seeded ResNet-18), HS256 auth on, rate limit raised. Each operation runs N times sequentially on one keep-alive connection after a warmup. Wall = client round trip. Engine CPU = engine user+system time delta over the window / N. CPU util = that delta / window wall (100% = one core). RSS sampled every 2 ms; delta = peak minus RSS at window start. |
| Stages sheet | A second engine with RUST_LOG=torviello_engine=debug and TORCH_PREPARE_SLOTS=4 replays the inference rows; its inference_timing (wait_us = admitted to forward start, run_us = work inside the permit: for classify with prepare slots that is forward + softmax + top-k; for other routes it also includes decode) and prepare_done (classify decode to tensor) events split each request. Phase B is a separate engine run, so its client wall differs from the Evaluation sheet's. Debug logging is never on for the Evaluation sheet. |
| Reading the Inventory sheet | Direct = the Eval row measures exactly this process. Stage = the process runs inside the Eval row; its cost is part of that row, not separable without a rebuild. Green cells are looked up from the Evaluation sheet by Eval ID. |
| Not measured | OIDC (needs an issuer), https/Hugging Face acquisition (network), persistence and telemetry (not compiled in), metal/vulkan/onnx/freeze-shim (not compiled in), unwired code. |
| Caveat | Single host, single run; not a release decision or a competitive claim. |

## Evaluation

| ID | Operation | Area | N | Wall p50 ms | Wall p95 ms | Wall p99 ms | CPU ms/op | CPU util % | RSS peak | RSS Δ | Ops/s at c=1 | Statuses | Load 1m |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E01 | Process start: spawn to /health/live 200 | Lifecycle | 5 | 290.384 | 1,251.014 | 1,251.014 | 197.033 | 43.3 | 89.0 | 89.0 | 2.2 | ok ×5 | 13.1 |
| E02 | Idle (no requests, 3 s window, no models loaded) | Lifecycle | 5 | 3,000.000 | 3,000.000 | 3,000.000 | 0.000 | 0.0 | 88.9 | 88.9 | 0.3 | ok ×5 | 13.1 |
| E03 | Graceful shutdown: SIGTERM to process exit | Lifecycle | 5 | 117.440 | 290.650 | 290.650 | 86.195 | 59.5 | 89.0 | 89.0 | 6.9 | ok ×5 | 13.1 |
| E10 | Model load: engine-demo-torchscript | Model lifecycle | 5 | 1.448 | 46.004 | 46.004 | 4.805 | 46.7 | 93.1 | 4.0 | 97.2 | load 202 ×5 | 13.1 |
| E11 | Model load: engine-demo-affine | Model lifecycle | 5 | 1.511 | 2.445 | 2.445 | 1.202 | 71.8 | 93.2 | 0.0 | 597.6 | load 202 ×5 | 13.1 |
| E12 | Model load: engine-demo-detector | Model lifecycle | 5 | 1.478 | 2.440 | 2.440 | 1.168 | 71.3 | 93.2 | 0.0 | 610.1 | load 202 ×5 | 13.1 |
| E13 | Model load: engine-demo-stt | Model lifecycle | 5 | 1.579 | 1.719 | 1.719 | 1.218 | 77.4 | 93.2 | 0.0 | 635.7 | load 202 ×5 | 13.1 |
| E14 | Model load: engine-demo-tts | Model lifecycle | 5 | 1.747 | 2.138 | 2.138 | 1.336 | 73.0 | 93.3 | 0.0 | 546.1 | load 202 ×5 | 13.1 |
| E15 | Model load: engine-demo-tensor | Model lifecycle | 5 | 0.796 | 0.815 | 0.815 | 0.517 | 67.8 | 93.3 | 0.0 | 1,311.2 | load 202 ×5 | 13.1 |
| E16 | Model load: bench-resnet18 | Model lifecycle | 5 | 230.950 | 251.013 | 251.013 | 222.787 | 95.3 | 139.5 | 45.1 | 4.3 | load 202 ×5 | 13.1 |
| E20 | Model unload: engine-demo-torchscript | Model lifecycle | 5 | 0.536 | 0.732 | 0.732 | 0.203 | 37.2 | 93.1 | 0.0 | 1,834.9 | unload 202 ×5 | 13.1 |
| E21 | Model unload: engine-demo-affine | Model lifecycle | 5 | 0.490 | 0.710 | 0.710 | 0.198 | 37.7 | 93.2 | 0.0 | 1,902.6 | unload 202 ×5 | 13.1 |
| E22 | Model unload: engine-demo-detector | Model lifecycle | 5 | 0.528 | 0.686 | 0.686 | 0.197 | 36.6 | 93.2 | 0.0 | 1,854.1 | unload 202 ×5 | 13.1 |
| E23 | Model unload: engine-demo-stt | Model lifecycle | 5 | 0.441 | 0.748 | 0.748 | 0.186 | 36.7 | 93.2 | 0.0 | 1,978.0 | unload 202 ×5 | 13.1 |
| E24 | Model unload: engine-demo-tts | Model lifecycle | 5 | 0.510 | 0.899 | 0.899 | 0.224 | 38.4 | 93.3 | 0.0 | 1,715.3 | unload 202 ×5 | 13.1 |
| E25 | Model unload: engine-demo-tensor | Model lifecycle | 5 | 0.531 | 0.659 | 0.659 | 0.211 | 36.7 | 93.3 | 0.0 | 1,741.7 | unload 202 ×5 | 13.1 |
| E26 | Model unload: bench-resnet18 | Model lifecycle | 5 | 0.969 | 1.837 | 1.837 | 0.402 | 37.5 | 139.5 | 0.0 | 932.1 | unload 202 ×5 | 13.1 |
| E27 | Model download, local source: bench-resnet18 (44.6 MB copy + SHA-256 + activate) | Acquisition | 5 | 216.737 | 250.134 | 250.134 | 201.175 | 95.6 | 89.2 | 0.6 | 4.8 | 202 ready ×5 | 13.4 |
| E30 | GET /health/live (liveness) | Health | 500 | 0.158 | 0.276 | 0.429 | 0.062 | 34.7 | 143.0 | 0.0 | 5,631.3 | 200 ×500 | 13.1 |
| E31 | GET /health (status) | Health | 500 | 0.151 | 0.276 | 0.363 | 0.064 | 37.9 | 143.0 | 0.0 | 5,947.7 | 200 ×500 | 12.7 |
| E32 | GET /health/ready (readiness + accelerator) | Health | 500 | 0.186 | 0.350 | 0.480 | 0.075 | 36.8 | 143.0 | 0.0 | 4,913.3 | 200 ×500 | 12.7 |
| E33 | GET /models (catalog list) | Catalog | 500 | 0.540 | 0.868 | 1.556 | 0.379 | 64.5 | 143.0 | 0.0 | 1,705.6 | 200 ×500 | 12.7 |
| E34 | GET /models/{id} (catalog entry) | Catalog | 500 | 0.246 | 0.393 | 0.475 | 0.131 | 49.7 | 143.0 | 0.0 | 3,810.5 | 200 ×500 | 12.7 |
| E35 | GET /models/{id}/status (acquisition status) | Acquisition | 500 | 0.314 | 0.667 | 0.970 | 0.181 | 49.7 | 143.1 | 0.0 | 2,755.8 | 200 ×500 | 12.7 |
| E36 | GET /metrics (Prometheus render) | Observability | 500 | 0.286 | 0.480 | 0.683 | 0.143 | 46.8 | 143.2 | 0.0 | 3,278.6 | 200 ×500 | 12.7 |
| E37 | GET /system (system info) | System | 500 | 0.587 | 1.756 | 2.838 | 0.418 | 56.9 | 143.2 | 0.0 | 1,365.0 | 200 ×500 | 12.7 |
| E38 | GET /openapi.yaml (contract) | Docs | 200 | 0.250 | 0.821 | 2.017 | 0.083 | 25.0 | 129.3 | 0.0 | 3,015.4 | 200 ×200 | 12.7 |
| E39 | GET /docs (Scalar page) | Docs | 200 | 0.231 | 0.885 | 1.774 | 0.079 | 24.2 | 129.3 | 0.0 | 3,071.7 | 200 ×200 | 12.7 |
| E40 | GET /assets/scalar.js (static bundle) | Docs | 100 | 2.059 | 3.788 | 4.357 | 1.466 | 68.1 | 133.7 | 0.0 | 465.7 | 200 ×100 | 12.7 |
| E41 | Auth reject: no bearer token (401) | Auth | 500 | 0.182 | 0.383 | 0.584 | 0.059 | 28.5 | 133.7 | 0.0 | 4,875.7 | 401 ×500 | 12.7 |
| E42 | Auth reject: bad HS256 signature (401) | Auth | 500 | 0.209 | 1.752 | 5.583 | 0.064 | 13.2 | 133.7 | 0.0 | 2,083.9 | 401 ×500 | 12.7 |
| E43 | Unknown route (404 after auth) | Routing | 500 | 0.229 | 0.536 | 0.863 | 0.086 | 31.2 | 133.7 | 0.0 | 3,643.6 | 404 ×500 | 12.7 |
| E44 | Wrong method (405) | Routing | 500 | 0.223 | 0.743 | 1.742 | 0.075 | 23.7 | 133.7 | 0.0 | 3,179.4 | 405 ×500 | 12.7 |
| E45 | Not implemented route (501 /v1/chat/completions) | Routing | 500 | 0.237 | 0.444 | 0.624 | 0.097 | 37.4 | 133.8 | 0.1 | 3,878.1 | 501 ×500 | 12.7 |
| E46 | Body over limit (413) | Transport limits | 10 | 8.201 | 10.219 | 10.219 | 7.390 | 87.6 | 169.5 | 0.8 | 118.6 | 413 ×10 | 12.7 |
| E47 | Invalid image bytes (400 decode failure) | Validation | 200 | 0.277 | 0.445 | 0.668 | 0.142 | 47.0 | 169.7 | 0.0 | 3,322.2 | 400 ×200 | 12.7 |
| E48 | Task mismatch (409 detect on a classifier) | Validation | 200 | 0.242 | 0.420 | 0.720 | 0.116 | 43.2 | 169.8 | 0.0 | 3,719.8 | 409 ×200 | 12.7 |
| E49 | Rate limit reject (429, limit exhausted) | Rate limiting | 100 | 0.096 | 0.158 | 0.177 | 0.032 | 30.7 | 88.7 | 0.0 | 9,731.5 | 429 ×100 | 14.4 |
| E50 | POST /classify demo 32x32, 1 image | Classify | 200 | 0.373 | 0.616 | 0.770 | 0.233 | 58.8 | 175.3 | 0.0 | 2,526.6 | 200 ×200 | 12.7 |
| E51 | POST /classify demo 32x32, 8 images | Classify | 100 | 0.375 | 0.744 | 1.267 | 0.286 | 65.1 | 175.5 | 0.0 | 2,280.9 | 200 ×100 | 12.7 |
| E52 | POST /classify ResNet-18 224x224 JPEG, 1 image | Classify | 100 | 18.563 | 30.248 | 38.962 | 28.021 | 138.8 | 191.0 | 0.0 | 49.6 | 200 ×100 | 12.1 |
| E53 | POST /classify ResNet-18, 8 images in one request | Classify | 25 | 142.601 | 199.820 | 201.650 | 405.469 | 268.9 | 336.9 | 1.6 | 6.6 | 200 ×25 | 12.3 |
| E54 | POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy) | Classify | 25 | 47.843 | 61.437 | 83.036 | 54.631 | 112.4 | 337.0 | 0.0 | 20.6 | 200 ×25 | 12.3 |
| E55 | POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests) | Classify | 25 | 201.861 | 406.481 | 666.151 | 488.933 | 217.0 | 428.2 | 1.0 | 4.4 | 200 ×25 | 14.5 |
| E56 | POST /api/v1/classify alias (demo, 1 image) | Classify | 100 | 0.611 | 1.400 | 1.854 | 0.374 | 50.4 | 300.5 | 0.0 | 1,352.9 | 200 ×100 | 14.5 |
| E57 | POST /detect demo 64x64 (forward + NMS) | Detect | 200 | 0.609 | 1.669 | 2.709 | 0.368 | 49.1 | 302.0 | 0.0 | 1,336.4 | 200 ×200 | 14.5 |
| E58 | POST /infer affine float32 [1,1024] JSON | Tensor | 200 | 0.855 | 1.908 | 2.676 | 0.581 | 58.4 | 302.3 | 0.0 | 1,009.1 | 200 ×200 | 14.5 |
| E59 | POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB) | Tensor | 25 | 8.820 | 10.677 | 10.699 | 8.030 | 88.4 | 238.4 | 0.0 | 110.2 | 200 ×25 | 14.4 |
| E60 | POST /stt demo, 1 s 16 kHz WAV | Speech-to-text | 100 | 0.492 | 0.731 | 0.842 | 0.270 | 53.4 | 238.5 | 0.0 | 1,983.0 | 200 ×100 | 14.4 |
| E61 | POST /stt demo, 10 s 16 kHz WAV | Speech-to-text | 25 | 0.930 | 1.063 | 1.112 | 0.722 | 79.6 | 238.6 | 0.0 | 1,103.4 | 200 ×25 | 14.4 |
| E62 | POST /stt demo, 1 s 44.1 kHz WAV (resample path) | Speech-to-text | 100 | 0.603 | 1.263 | 2.363 | 0.348 | 50.8 | 238.6 | 0.0 | 1,464.8 | 200 ×100 | 14.4 |
| E63 | POST /tts demo, PCM (audio/L16) | Text-to-speech | 100 | 0.602 | 1.180 | 1.434 | 0.371 | 56.2 | 239.8 | 0.0 | 1,518.6 | 200 ×100 | 14.4 |
| E64 | POST /tts demo, WAV container | Text-to-speech | 100 | 0.407 | 0.706 | 0.770 | 0.290 | 66.8 | 239.8 | 0.0 | 2,308.4 | 200 ×100 | 14.4 |
| E65 | POST /tts/stream demo (chunked) | Text-to-speech | 100 | 0.548 | 0.696 | 0.917 | 0.346 | 64.8 | 239.8 | 0.0 | 1,876.5 | 200 ×100 | 14.4 |
| E66 | POST /classify demo, protobuf wire (1 image) | Wire | 200 | 0.470 | 0.794 | 1.753 | 0.279 | 53.7 | 239.8 | 0.0 | 1,933.7 | 200 ×200 | 14.4 |
| E67 | POST /classify ResNet-18, protobuf wire (1 image) | Wire | 100 | 16.589 | 31.137 | 69.637 | 25.036 | 120.0 | 239.7 | 0.0 | 47.9 | 200 ×100 | 14.4 |
| E68 | POST /classify ResNet-18, 8 concurrent clients, dynamic batching on | Batching | 25 | 100.433 | 137.104 | 145.483 | 327.187 | 322.1 | 431.7 | 25.5 | 9.8 | 200 ×25 | 13.4 |
| E70 | WS /ws/classify session: connect + config + ready + close | WebSocket | 100 | 1.871 | 2.138 | 2.424 | 0.276 | 15.4 | 239.8 | 0.0 | 556.7 | ready ×100 | 14.4 |
| E71 | WS /ws/classify: one 32x32 image message round trip | WebSocket | 200 | 0.142 | 0.443 | 0.837 | 0.100 | 50.1 | 239.8 | 0.0 | 5,006.8 | classification ×200 | 14.4 |
| E72 | WS /ws/detect: one 64x64 image message round trip | WebSocket | 200 | 0.265 | 0.618 | 0.734 | 0.140 | 45.2 | 235.2 | 0.0 | 3,231.9 | detections ×200 | 14.4 |
| E73 | WS /ws/audio: one 0.5 s WAV message round trip | WebSocket | 200 | 0.161 | 0.384 | 0.533 | 0.077 | 38.5 | 228.9 | 0.0 | 5,019.2 | transcript ×200 | 14.4 |
| E74 | WS ping -> pong | WebSocket | 500 | 0.046 | 0.076 | 0.144 | 0.016 | 30.6 | 228.9 | 0.0 | 19,640.0 | pong ×500 | 14.4 |
| E75 | CORS preflight (OPTIONS /classify with Origin) | Middleware | 500 | 0.084 | 0.125 | 0.154 | 0.025 | 28.7 | 239.7 | 0.0 | 11,315.6 | 401 ×500 | 14.4 |

Notes per row:

- **E01** — Config load + schema validation, registry/catalog, accelerator plan, pool, persistence open+migrate, bind. CPU = engine CPU consumed by the moment it is live; wall includes the 2 ms-granularity readiness poll.
- **E02** — Background cost of an idle engine: timers, retention, pool. CPU per op = CPU over the 3 s window.
- **E03** — Drain + close store. RSS columns repeat the start RSS.
- **E10** — Resident memory kept after load (mean): 0.9 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E11** — Resident memory kept after load (mean): 0.0 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E12** — Resident memory kept after load (mean): 0.0 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E13** — Resident memory kept after load (mean): 0.0 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E14** — Resident memory kept after load (mean): 0.0 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E15** — Resident memory kept after load (mean): 0.0 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E16** — Resident memory kept after load (mean): 9.2 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
- **E20** — Reference-aware unload: drain in-flight users, drop the module.
- **E21** — Reference-aware unload: drain in-flight users, drop the module.
- **E22** — Reference-aware unload: drain in-flight users, drop the module.
- **E23** — Reference-aware unload: drain in-flight users, drop the module.
- **E24** — Reference-aware unload: drain in-flight users, drop the module.
- **E25** — Reference-aware unload: drain in-flight users, drop the module.
- **E26** — Reference-aware unload: drain in-flight users, drop the module.
- **E27** — POST /models/{id}/download {source: local}, then GET /status polled every 2 ms until the job settles. https/Hugging Face sources need the network and are not measured.
- **E46** — 17 MiB multipart vs 16 MiB INFERENCE_MAX_BODY_BYTES.
- **E49** — Separate engine with TORCH_RATE_LIMIT_PER_MINUTE=1.
- **E54** — A 1024x1024 PNG (3.1 MB) is answered 400 invalid_input: the multipart extractor's 2 MiB default limit, not 413; see report.
- **E55** — Wall per op = time for a wave of 8 parallel 1-image requests; CPU util shows cores used.
- **E59** — [1,3,224,224] (3.1 MB JSON) is refused 413 by the Bytes extractor default limit even with INFERENCE_MAX_BODY_BYTES=16 MiB; see report.
- **E66** — application/x-protobuf ClassifyRequest; compare with E50 (multipart) for the wire cost.
- **E68** — Same wave as E55 with TORCH_PREPARE_SLOTS=10, TORCH_BATCH_MAX=8, TORCH_BATCH_WAIT_US=2000: prepare stage + batch gather + one batched forward. Separate engine instance.
- **E70** — Upgrade, bearer auth, torviello.v1 subprotocol, model bind.
- **E71** — Base64 JSON frame in, typed result frame out.
- **E72** — Base64 JSON frame in, typed result frame out.
- **E73** — Base64 JSON frame in, typed result frame out.
- **E74** — Protocol keepalive; no inference.
- **E75** — Origin = the configured cors_allowed_origin.

## Stages

Engine debug-log split of inference requests (separate run, `TORCH_PREPARE_SLOTS=4`). Times in µs except wall.

| ID | Route | Samples | Client wall p50 ms | Decode+preprocess p50 | Admitted→forward start p50 | Work inside permit p50 | Work inside permit p95 | Outside logged stages p50 ms |
|---|---|---|---|---|---|---|---|---|
| E50 | /classify | 100 | 0.169 | 4 | 2 | 16 | 20 | 0.147 |
| E51 | /classify | 50 | 0.216 | 28 | 2 | 20 | 29 | 0.166 |
| E52 | /classify | 50 | 6.903 | 452 | 3 | 6,083 | 6,902 | 0.365 |
| E53 | /classify | 20 | 98.921 | 7,186 | 10 | 90,990 | 107,645 | 0.735 |
| E54 | /classify | 20 | 56.832 | 21,888 | 18 | 32,786 | 76,323 | 2.140 |
| E57 | /detect | 100 | 1.116 | — | 34 | 147 | 319 | 0.935 |
| E58 | /infer | 100 | 1.140 | — | 363 | 61 | 111 | 0.716 |
| E59 | /infer | 20 | 7.843 | — | 4,503 | 2,245 | 2,324 | 1.095 |
| E60 | /stt | 50 | 0.284 | — | 7 | 35 | 84 | 0.242 |
| E61 | /stt | 20 | 0.361 | — | 4 | 112 | 153 | 0.245 |
| E63 | /tts | 50 | 0.345 | — | 6 | 101 | 142 | 0.238 |

## Inventory

Measured columns come from the Eval row named in *Eval*; for a *Stage* row they are the parent operation's totals, not the stage alone.

| ID | Area | Process | What it does | Source | Feature | Eval | Measurement | Wall p50 ms | CPU ms/op | RSS peak |
|---|---|---|---|---|---|---|---|---|---|---|
| P001 | Startup | Process start to listening | Wall time from exec of the binary until GET /health/live answers 200 (logging, config, state build, bind). | `main.rs:14; entry.rs:18; server.rs:12` | none | E01 | Direct | 290.384 | 197.033 | 89.0 |
| P002 | Startup | Logging init | Install the JSON tracing subscriber on stdout; level from RUST_LOG, default info. | `observability.rs:211` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P003 | Config | Config file lookup | Read TORCH_CONFIG, else torviello-engine/config/default.toml relative to cwd; an explicit missing path is rejected, a missing default falls back to built-in defaults. | `config.rs:134` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P004 | Config | Config schema validation | Validate the TOML (as JSON) against the JSON schema named by its own 'schema' key before any value is accepted. | `config/schema.rs:7` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P005 | Config | Config TOML parse | Deserialize into FileConfig with deny_unknown_fields. | `config.rs:149` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P006 | Config | Env overlay | Resolve every key as env > file > default (every config key incl. perf keys TORCH_INFERENCE_PERMITS, TORCH_PREPARE_SLOTS, TORCH_BATCH_*); auth_enabled=false is refused. | `config.rs:157; config/perf.rs:88; config/envvars.rs:7` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P007 | Config | Config cross-field validation | Check ceilings, loopback host in local auth mode, OIDC URLs, sqlite: URL, TLS literal '1.3', unsupported accelerators; run once at startup. | `config.rs:319; config/perf.rs:59` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P008 | Config | JWT secret load | Read TORCH_AUTH_JWT_SECRET once (>=32 bytes) into a HS256 key; shorter or absent means every token is refused (401). | `auth.rs:300; api/mod.rs:118` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P009 | Startup | Accelerator probe | Run a one-op tensor on Metal/Vulkan to prove the device; on a CPU-only build returns not_compiled without touching libtorch. | `runtime/probe.rs:109` | metal\|vulkan (CPU-only builds skip the op) | — | Not in this build (feature off) | — | — | — |
| P010 | Startup | Device planning | Pure planner: pick cpu/metal/vulkan from [accelerators] and probe results under accelerator_fallback cpu\|fail; fail refuses start with exit 2. | `runtime/device.rs:112; runtime/plan.rs:13` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P011 | Startup | Model registry load | Parse config/model-registry.toml and validate each record (id, sha256, https source, dims, unique labels). | `model.rs:67; model.rs:139` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P012 | Startup | Asset store init | Create model_root and .staging, canonicalize, refuse symlinked staging. | `asset.rs:42` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P013 | Startup | Acquisition service init | Build the reqwest client (timeout, redirect allowlist) and the download semaphore. | `acquisition.rs:50` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P014 | Startup | Model manager init | Create one unloaded slot per registry record and plan the device. | `runtime.rs:203` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P015 | Startup | Inference pool and stage config | Build the permit semaphore, apply libtorch intra-op threads, log pool_config and stage_config. | `api/mod.rs:91; runtime/pool.rs:111; runtime/pool.rs:275; runtime/batch.rs:203` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P016 | Startup | Prepare stage init | Create the decode-slot semaphore when TORCH_PREPARE_SLOTS>0, else none (decode stays inside the permit). | `runtime/prepare.rs:48` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P017 | Startup | Batcher init | Create the micro-batcher when TORCH_BATCH_MAX>1 (requires prepare slots). | `runtime/batch.rs:97` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P018 | Startup | Rate limiter, OIDC verifier and WS slot init | Build RateLimiter, OidcVerifier (oidc mode only), the WS session semaphore (size max_queue_depth) and ws ping interval. | `api/mod.rs:95; api/mod.rs:106; api/ws/mod.rs:360` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P019 | Startup | TCP bind and serve | Bind host:port (plain TCP, no TLS) and start axum::serve with graceful shutdown. | `server.rs:41; server.rs:44` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P020 | Startup | Router and middleware assembly | Register 36 route-method pairs and stack the four middleware layers plus the outer auth layer. | `api/mod.rs:127` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P021 | Middleware | Rate limit | Global fixed 60 s window counter (not per client), applied to every request including health and metrics; over limit returns 429 with Retry-After 60. | `security.rs:70; api/mod.rs:243` | none | E49 | Direct | 0.096 | 0.032 | 88.7 |
| P022 | Middleware | Route access policy | Decide from the matched path template whether the route needs a token (private > public > default_public). | `config/access.rs:98; api/mod.rs:449` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.540 | 0.379 | 143.0 |
| P023 | Auth | Local HS256 JWT verify | Parse Authorization: Bearer, verify HS256 signature and exp, require non-empty sub and roles. | `auth.rs:320; auth.rs:333; auth.rs:257` | none | E42 | Direct | 0.209 | 0.064 | 133.7 |
| P024 | Auth | OIDC token header checks | Decode JWT header, allow only ES256/RS256/PS256 with kid, reject jku/jwk/x5u/x5c. | `auth.rs:79; auth.rs:165` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P025 | Auth | OIDC JWKS fetch and cache | Single-flight fetch of the JWKS (5 s timeout, 1 MiB cap, 5 min TTL, 10 s unknown-kid retry gate). | `auth.rs:87; auth.rs:126` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P026 | Auth | OIDC signature and claim validation | Verify signature, iss, aud, exp, nbf with clock skew, require sub. | `auth.rs:183` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P027 | Auth | Role/scope authorization | Map route to (role, scope): /system* admin, POST .../download\|load\|unload operator, everything else inference; admin role always passes. | `api/mod.rs:259; api/mod.rs:277; auth.rs:367` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.540 | 0.379 | 143.0 |
| P028 | Middleware | Correlation id | Generate a UUID v4 per request, store it in request extensions, echo as x-request-id. | `api/mod.rs:263; observability.rs:196` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.540 | 0.379 | 143.0 |
| P029 | Middleware | HTTP metrics recording | Inc in-flight gauge, count the request by method, matched path and status, and observe its duration by method and matched path. | `api/mod.rs:192; observability.rs:131; observability.rs:135` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P030 | Middleware | Cache-control header | Add cache-control: no-store to every response except docs, openapi and scalar.js. | `api/mod.rs:361` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P031 | Middleware | CORS | Echo allowed origin headers only when Origin equals cors_allowed_origin; answer preflight OPTIONS with Access-Control-Request-Method with 204. | `api/mod.rs:317` | none | E75 | Direct | 0.084 | 0.025 | 239.7 |
| P032 | Middleware | Body limit and buffering | Reject gzip/br/deflate requests whose Content-Length exceeds decompression_max, then buffer the whole body up to max_body_bytes (413 beyond). No actual decompression exists. | `api/mod.rs:289` | none | E46 | Direct | 8.201 | 7.390 | 169.5 |
| P033 | Middleware | Error envelope | Map AppError to RFC 9457 application/problem+json with code, category, request_id and Retry-After. | `error.rs:250; error.rs:274` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P034 | Middleware | 404 and 405 fallbacks | Unmatched path returns 404 (401 first when unauthenticated since 'unmatched' is not public); wrong method returns 405. | `api/mod.rs:353; api/mod.rs:357` | none | E43 | Direct | 0.229 | 0.086 | 133.7 |
| P035 | Middleware | Not-implemented routes | Return 501 for /system/logs (GET, DELETE), /v1/chat/completions, POST /api/v1/models, DELETE /api/v1/models/{modelId}. | `api/mod.rs:151; api/mod.rs:158; api/mod.rs:234` | none | E45 | Direct | 0.237 | 0.097 | 133.8 |
| P036 | Wire | Request encoding detection | Choose protobuf by Content-Type application/x-protobuf\|application/protobuf, else JSON/multipart. | `api/wire/mod.rs:60` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P037 | Wire | Response negotiation | Pick protobuf or JSON by Accept q-values; tie keeps the request's own wire. | `api/wire/mod.rs:81` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P038 | Wire | Protobuf decode | prost-decode the body with zero-copy bytes fields; failure is 400 and logs wire_rejected without content. | `api/wire/mod.rs:126` | none | E66 | Direct | 0.470 | 0.279 | 239.8 |
| P039 | Wire | Protobuf encode | Encode the response message as application/x-protobuf. | `api/wire/mod.rs:169` | none | E66 | Direct | 0.470 | 0.279 | 239.8 |
| P040 | Wire | Wire metric | Count each inference request body by route, wire and decoded\|rejected. | `api/wire/mod.rs:140; observability.rs:188` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P041 | Wire | Response envelope | Wrap data with meta (latency_ms, model_id, backend, version, request_id). | `api/schemas/mod.rs:56` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.151 | 0.064 | 143.0 |
| P042 | Meta | GET /health | Aggregate status with uptime, version and subsystem list (also /api/v1/health); recomputes readiness each call. | `api/health/mod.rs:14` | none | E31 | Direct | 0.151 | 0.064 | 143.0 |
| P043 | Meta | GET /health/live | Static liveness body; no state touched. | `api/health/mod.rs:41` | none | E30 | Direct | 0.158 | 0.062 | 143.0 |
| P044 | Meta | GET /health/ready | Readiness (200 when >=1 model loaded else 503 Retry-After 5) with backend, loaded count and accelerator decision. | `api/health/mod.rs:45` | none | E32 | Direct | 0.186 | 0.075 | 143.0 |
| P045 | Meta | Readiness computation | Per call: config.validate(), optional audit ping, then registry scan with a disk manifest read per record to find assets. | `api/health/mod.rs:71` | none | E32 | Stage of the Eval row (cost inside its totals) | 0.186 | 0.075 | 143.0 |
| P046 | Meta | GET /models and /api/v1/models | List all registry models; per record read manifest from disk, download state and load state. | `api/catalog/mod.rs:10; api/catalog/mod.rs:40` | none | E33 | Direct | 0.540 | 0.379 | 143.0 |
| P047 | Meta | GET /models/{modelId} | One model detail incl. asset digest and provenance. | `api/catalog/mod.rs:26` | none | E34 | Direct | 0.246 | 0.131 | 143.0 |
| P048 | Meta | GET /system | Effective runtime info and limits; needs admin role. | `api/system/mod.rs:27` | none | E37 | Direct | 0.587 | 0.418 | 143.2 |
| P049 | Meta | GET /metrics | Gather and text-encode the Prometheus registry. | `api/metrics/mod.rs:7; observability.rs:243` | none | E36 | Direct | 0.286 | 0.143 | 143.2 |
| P050 | Meta | GET /docs, /openapi.yaml, /assets/scalar.js | Serve embedded static HTML, OpenAPI YAML and the Scalar JS bundle. | `api/docs.rs:22; api/docs.rs:26; api/docs.rs:33` | none | E39 | Direct | 0.231 | 0.079 | 129.3 |
| P051 | Lifecycle | POST /models/{modelId}/download | Parse the JSON source request, audit it, and start an acquisition job (202 with the job). | `api/models/mod.rs:19` | none | E27 | Direct | 216.737 | 201.175 | 89.2 |
| P052 | Lifecycle | Download request validation | Look up the registry record, check the optional expected digest against the registry hash, validate the source. | `acquisition.rs:82; acquisition.rs:379; acquisition.rs:201` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P053 | Lifecycle | Local source validation | Require a normal relative path under model_root, no symlink components, regular file under max_model_bytes. | `asset.rs:63; asset.rs:201; asset.rs:242` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P054 | Lifecycle | HTTPS source validation | Require https on port 443, no userinfo, host in model_source_allowlist (wildcards *.x allowed). | `acquisition.rs:393; acquisition/source.rs:7` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P055 | Lifecycle | Hugging Face URL build | Compose and validate a huggingface.co resolve URL from repository, revision and file. | `acquisition/source.rs:70` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P056 | Lifecycle | Job admission and dedup | Reject a second active job for the model (409), return the existing ready job or an installed job, cap tracked jobs at max_queue_depth (429), spawn the runner. | `acquisition.rs:82; acquisition.rs:409` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P057 | Lifecycle | Job runner and concurrency gate | Background task takes a download_concurrency permit, moves state queued->downloading->verifying->ready\|failed. | `acquisition.rs:243` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P058 | Lifecycle | Local copy to staging | Copy the source file into .staging/<task>.part with a size bound. | `asset.rs:118; asset.rs:256` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P059 | Lifecycle | HTTPS streaming download | Stream the body to staging with redirect allowlist, content-length check and per-chunk size bound, updating job progress. | `acquisition.rs:298; acquisition/source.rs:35` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P060 | Lifecycle | Digest verify and atomic commit | SHA-256 the staged file, compare with the registry content_hash, rename to asset.bin and write manifest.json atomically. | `asset.rs:135; asset.rs:148; asset.rs:280` | none | E27 | Stage of the Eval row (cost inside its totals) | 216.737 | 201.175 | 89.2 |
| P061 | Lifecycle | GET /models/{modelId}/status | Return the in-memory job, else durable history, else an installed job, else 409. | `api/models/mod.rs:41; acquisition.rs:155` | none | E35 | Direct | 0.314 | 0.181 | 143.1 |
| P062 | Lifecycle | GET /models/{modelId}/download/progress | SSE stream polling the job every 200 ms with 15 s keep-alive until a terminal state. | `api/models/mod.rs:51; acquisition.rs:170` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P063 | Lifecycle | POST /models/{modelId}/load | Synchronously load the model and answer 202 with the slot (blocks until Ready or error). | `api/models/mod.rs:65` | none | E16 | Direct | 230.950 | 222.787 | 139.5 |
| P064 | Lifecycle | Load single-flight and capacity policy | Mark queued, serialize per model on load_lock, return if already Ready, refuse beyond max_loaded_models (409). | `runtime.rs:280; runtime.rs:292` | none | E16 | Stage of the Eval row (cost inside its totals) | 230.950 | 222.787 | 139.5 |
| P065 | Lifecycle | Asset variant selection | Resolve asset.bin or a sibling plain\|frozen\|channels_last\|fused file named in the manifest; missing variant serves plain. | `asset/variant.rs:69; runtime.rs:297` | none | E16 | Stage of the Eval row (cost inside its totals) | 230.950 | 222.787 | 139.5 |
| P066 | Lifecycle | Load-time digest check | Re-hash the asset on the blocking pool and compare with the manifest; variant mismatch logs asset_digest_mismatch. | `runtime.rs:320; runtime/variant.rs:13` | none | E16 | Stage of the Eval row (cost inside its totals) | 230.950 | 222.787 | 139.5 |
| P067 | Lifecycle | Freeze at load | Freeze a plain TorchScript asset once through the native shim and cache it next to the asset. | `runtime/freeze.rs:20` | freeze-shim | — | Not in this build (feature off) | — | — | — |
| P068 | Lifecycle | Runtime dispatch | Pick reference, TorchScript or ONNX adapter by registry format; unknown or uncompiled format is 503 model.backend_unavailable. | `runtime/loader.rs:13` | none | E16 | Stage of the Eval row (cost inside its totals) | 230.950 | 222.787 | 139.5 |
| P069 | Lifecycle | TorchScript module load | Check size and label/spec bounds, load the module on CPU with libtorch, move to Metal/Vulkan when selected. | `runtime/torchscript.rs:16; runtime/torchscript.rs:103; runtime/torchscript.rs:93` | torchscript | E16 | Stage of the Eval row (cost inside its totals) | 230.950 | 222.787 | 139.5 |
| P070 | Lifecycle | Reference classifier load | Parse the JSON linear-classifier asset (engine-demo-tensor) and validate its dimensions. | `runtime/reference.rs:30` | none | E15 | Stage of the Eval row (cost inside its totals) | 0.796 | 0.517 | 93.3 |
| P071 | Lifecycle | ONNX load | Load an ONNX model through ort with intra-op threads. | `runtime/onnx.rs:44` | onnx | — | Not in this build (feature off) | — | — | — |
| P072 | Lifecycle | POST /models/{modelId}/unload | Move Ready->Draining, poll every 10 ms until no request holds the model or download_timeout_ms elapses (409 busy), then drop the runtime. | `runtime.rs:353; api/models/mod.rs:82` | none | E26 | Direct | 0.969 | 0.402 | 139.5 |
| P073 | Lifecycle | Model guard acquire | Per request: validate id, find slot, require Ready, bump the reference count (RAII guard drops it). | `runtime.rs:387` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P074 | Lifecycle | Model id validation | Allow only [A-Za-z0-9._-] starting alphanumeric, at most 128 bytes. | `model.rs:192` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P075 | Admission | Permit admission | Take an inference permit without waiting (WS) or after a bounded wait of inference_queue_wait_ms with at most max_queue_depth waiters; otherwise shed 429. | `runtime/pool.rs:154; runtime/pool.rs:164` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P076 | Admission | Blocking inference run | Run the handler's CPU work on a spawn_blocking thread holding the permit; observe permit hold and (debug) wait_us and run_us. | `runtime/pool.rs:355` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P077 | Admission | Multi-step permit use | Run parse, forward and serialize as three blocking steps under one permit (/infer only). | `runtime/pool.rs:337` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.855 | 0.581 | 302.3 |
| P078 | Admission | Adaptive intra-op threads | Set libtorch threads per request from an even share of the budget when adaptive_threads is on. | `runtime/pool.rs:314` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P079 | Admission | Prepare stage | Bounded blocking stage for classify decode and normalize outside the permit (slot wait recorded, shed 429). | `runtime/prepare.rs:71; runtime/prepare.rs:88` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P080 | Batching | Batch queue submit | Queue a prepared tensor for the same model; shed 429 when the queue is full; start the flusher task. | `runtime/batch.rs:144` | none | E68 | Stage of the Eval row (cost inside its totals) | 100.433 | 327.187 | 431.7 |
| P081 | Batching | Batch gather and wait | Wait up to batch_wait_us for company, select same-model rows up to batch_max. | `runtime/batch.rs:216; runtime/batch.rs:238` | none | E68 | Stage of the Eval row (cost inside its totals) | 100.433 | 327.187 | 431.7 |
| P082 | Batching | Batched forward and per-request ranking | One forward over concatenated rows, then split and rank each request with its own top_k. | `runtime/batch.rs:278; runtime/batch.rs:326; runtime/batch.rs:342` | none | E68 | Stage of the Eval row (cost inside its totals) | 100.433 | 327.187 | 431.7 |
| P083 | Classify | POST /classify (and /api/v1/classify) | Full request: parse, decode, preprocess, admit, forward, softmax, top-k, respond. | `api/classify/mod.rs:142` | none | E52 | Direct | 18.563 | 28.021 | 191.0 |
| P084 | Classify | Form read and wire select | Pick protobuf or multipart reading from Content-Type. | `api/classify/mod.rs:129` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P085 | Classify | Multipart parse | Stream fields images (image/* only, max max_batch_size clamp 1..128), model_id, top_k; each part read with at most one copy. | `api/classify/mod.rs:58; api/upload.rs:18` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P086 | Classify | Protobuf form parse | Decode ClassifyRequest and enforce the image count. | `api/classify/mod.rs:99` | none | E67 | Stage of the Eval row (cost inside its totals) | 16.589 | 25.036 | 239.7 |
| P087 | Classify | Form validation | Require valid model_id, 1..limit non-empty images, top_k 1..=1000 (default 5). | `api/classify/mod.rs:112` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P088 | Classify | Model acquire and task check | Acquire the guard and require task classification (409 task_mismatch otherwise). | `api/classify/mod.rs:158` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P089 | Classify | Inference orchestration | Pick path: permit-first (default), or prepare stage then permit, or prepare stage then batcher; begin and finish audit. | `api/classify/prepared.rs:142` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P090 | Classify | Image decode | Guess format and decode JPEG/PNG with dimension 8192 and 256 MiB allocation limits. | `api/classify/mod.rs:258` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P091 | Classify | Colour conversion | Convert to the model's channel count (1, 3 or 4) only when the source layout differs. | `api/classify/preprocess.rs:317` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P092 | Classify | Resize vertical pass | Triangle-filter vertical resample into an f32 scratch buffer reused across the batch. | `api/classify/preprocess.rs:145` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P093 | Classify | Resize horizontal pass and normalize | Horizontal resample, round to u8, write [0,1] floats in NCHW or channels-last. | `api/classify/preprocess.rs:169` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P094 | Classify | Batch tensor assembly | Collect normalized rows into one [N,C,H,W] buffer and shape. | `api/classify/prepared.rs:51` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P095 | Classify | Forward pass with softmax | Validate shape and finiteness, build the tensor, run the TorchScript module under no_grad, read back, softmax each row in place. | `api/classify/prepared.rs:103; runtime/torchscript.rs:206; runtime/output.rs:28` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P096 | Classify | Top-k ranking | Select top_k scores per row with ties broken by class index. | `api/classify/mod.rs:207; api/classify/prepared.rs:119` | none | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P097 | Classify | Classify response build | Wrap in envelope or encode ClassifyResponse protobuf and set latency_ms. | `api/classify/mod.rs:166` | none | E52 | Stage of the Eval row (cost inside its totals) | 18.563 | 28.021 | 191.0 |
| P098 | Detect | POST /detect (and /api/v1/detect) | Full request: parse, decode, normalize, forward, threshold, NMS, respond. | `api/detect/mod.rs:312` | none | E57 | Direct | 0.609 | 0.368 | 302.0 |
| P099 | Detect | Form parse and validate | Multipart or protobuf read; thresholds in [0,1], max_detections 1..=1000. | `api/detect/mod.rs:210; api/detect/mod.rs:251; api/detect/mod.rs:300` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.609 | 0.368 | 302.0 |
| P100 | Detect | Model acquire and permit | Acquire guard (task detection), take a permit with bounded wait. | `api/detect/mod.rs:324; api/detect/mod.rs:328` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.609 | 0.368 | 302.0 |
| P101 | Detect | Image decode and normalize | Decode and resize/normalize to the detector's 3x64x64 input. | `api/detect/mod.rs:375; api/classify/preprocess.rs:333` | none | E57 | Split out on the Stages sheet (engine debug log) | 0.609 | 0.368 | 302.0 |
| P102 | Detect | Detector forward | Run the TorchScript detector returning [1,N,5+K] rows. | `runtime/torchscript.rs:206` | torchscript | E57 | Split out on the Stages sheet (engine debug log) | 0.609 | 0.368 | 302.0 |
| P103 | Detect | Candidate scoring and rescale | Score objectness times best class, threshold, rescale boxes to source image and clamp. | `api/detect/mod.rs:148` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.609 | 0.368 | 302.0 |
| P104 | Detect | Non-maximum suppression | Sort by confidence then index, greedy per-class IoU suppression, cap at max_detections. | `api/detect/mod.rs:86; api/detect/mod.rs:187` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.609 | 0.368 | 302.0 |
| P105 | Detect | Detect response build | Envelope or DetectResponse protobuf with boxes. | `api/detect/mod.rs:336` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.609 | 0.368 | 302.0 |
| P106 | Tensor | POST /infer | Generic float32 tensor inference (JSON or protobuf), three blocking steps under one permit. | `api/tensor/mod.rs:111` | none | E58 | Direct | 0.855 | 0.581 | 302.3 |
| P107 | Tensor | Content-Type dispatch | Protobuf or application/json, otherwise 415. | `api/tensor/mod.rs:118` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.855 | 0.581 | 302.3 |
| P108 | Tensor | Body decode and validation | Decode JSON or InferRequest, validate dtype float32, rank<=8, elements<=1,048,576, finite data. | `api/tensor/mod.rs:41; api/tensor/mod.rs:63; api/tensor/mod.rs:80` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.855 | 0.581 | 302.3 |
| P109 | Tensor | Tensor forward | Acquire guard (task tensor) and run the module on the data. | `api/tensor/mod.rs:134; runtime/torchscript.rs:206` | torchscript | E58 | Split out on the Stages sheet (engine debug log) | 0.855 | 0.581 | 302.3 |
| P110 | Tensor | Response serialize | Build envelope and serialize to JSON or protobuf on the blocking pool. | `api/tensor/mod.rs:91; api/tensor/mod.rs:153` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.855 | 0.581 | 302.3 |
| P111 | STT | POST /stt (and /api/v1/stt) | Full request: parse, WAV decode, resample, forward, CTC decode, respond. | `api/stt/mod.rs:115` | none | E60 | Direct | 0.492 | 0.270 | 238.5 |
| P112 | STT | Form parse and validate | Multipart file part read and model_id, response_format check. | `api/stt/mod.rs:40; api/stt/mod.rs:83` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.492 | 0.270 | 238.5 |
| P113 | STT | WAV parse and downmix | Walk RIFF chunks, accept PCM 8/16/24/32 and float32, average channels to mono, bound by 120 s and 8 channels. | `audio.rs:38` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.492 | 0.270 | 238.5 |
| P114 | STT | Audio resample | Linear-interpolation resample to the model rate (16 kHz). | `audio.rs:147` | none | E62 | Stage of the Eval row (cost inside its totals) | 0.603 | 0.348 | 238.6 |
| P115 | STT | CTC forward | Run the speech module on [1,samples] to [1,frames,vocab] logits. | `api/stt/mod.rs:165; runtime/torchscript.rs:206` | torchscript | E60 | Split out on the Stages sheet (engine debug log) | 0.492 | 0.270 | 238.5 |
| P116 | STT | CTC greedy decode | Argmax per frame, collapse repeats, drop blank and special labels, '\|' to space. | `audio.rs:206` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.492 | 0.270 | 238.5 |
| P117 | STT | STT response build | JSON envelope, plain text, or TranscribeResponse protobuf. | `api/stt/mod.rs:139` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.492 | 0.270 | 238.5 |
| P118 | TTS | POST /tts and POST /tts/stream (and /api/v1 aliases) | Full request: decode, validate, tokenize, forward, resample to 24 kHz, PCM16/WAV or chunked stream. | `api/tts/mod.rs:169; api/tts/mod.rs:188` | none | E63 | Direct | 0.602 | 0.371 | 239.8 |
| P119 | TTS | Request decode and validation | JSON or SynthesizeRequest; text 1..5000 chars; speed/pitch must be 1.0, voice default, sample_rate 24000; format pcm_s16le or wav. | `api/tts/mod.rs:50; api/tts/mod.rs:85` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.602 | 0.371 | 239.8 |
| P120 | TTS | Text tokenization | Map text to vocabulary ids (word-start piece, unk runs, end token), max 400 tokens. | `api/tts/text.rs:24` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.602 | 0.371 | 239.8 |
| P121 | TTS | Synthesis forward | Run the TorchScript synthesizer ([1,tokens] ids to [1,samples]); reject empty or >60 s output. | `api/tts/mod.rs:120; runtime/torchscript.rs:206` | torchscript | E63 | Split out on the Stages sheet (engine debug log) | 0.602 | 0.371 | 239.8 |
| P122 | TTS | Output resample | Linear resample from the model rate to 24 kHz. | `audio.rs:147` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.602 | 0.371 | 239.8 |
| P123 | TTS | PCM16 encode | Clamp and convert floats to little-endian i16. | `audio.rs:167` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.602 | 0.371 | 239.8 |
| P124 | TTS | WAV wrap | Prefix a 44-byte header when format is wav. | `audio.rs:184` | none | E64 | Stage of the Eval row (cost inside its totals) | 0.407 | 0.290 | 239.8 |
| P125 | TTS | Stream chunking | Slice the finished PCM into 9,600-byte chunks sharing one buffer and stream them (synthesis completes before the first chunk). | `api/tts/mod.rs:206` | none | E65 | Direct | 0.548 | 0.346 | 239.8 |
| P126 | WebSocket | WS upgrade handshake | Validate the upgrade, require Sec-WebSocket-Protocol torviello.v1, take a session slot (max_queue_depth, else 503), set message and frame size to 4x max_frame_bytes. | `api/ws/mod.rs:60` | none | E70 | Direct | 1.871 | 0.276 | 239.8 |
| P127 | WebSocket | Session loop | select over the ping ticker and incoming frames until close or error. | `api/ws/mod.rs:129` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.871 | 0.276 | 239.8 |
| P128 | WebSocket | Ping and missed-pong close | Send a Ping every TORCH_WS_PING_INTERVAL_MS (default 20 s); close 1001 'no pong' after two missed pongs. | `api/ws/mod.rs:144; api/ws/mod.rs:360` | none | E74 | Direct | 0.046 | 0.016 | 228.9 |
| P129 | WebSocket | Frame classification | Binary frame closes 1003; text over max_frame_bytes closes 1009; pong resets the missed counter. | `api/ws/mod.rs:159; api/ws/mod.rs:163` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.142 | 0.100 | 239.8 |
| P130 | WebSocket | Message parse | Parse JSON object with v=1, optional id (<=64 printable bytes), type config\|ping\|close\|audio\|image; fatal violations answer error and close 4400. | `api/ws/protocol.rs:135` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.142 | 0.100 | 239.8 |
| P131 | WebSocket | Base64 decode and option bounds | Decode STANDARD base64 data (non-empty); top_k and max_detections 1..=1000, thresholds in [0,1]. | `api/ws/protocol.rs:162` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.142 | 0.100 | 239.8 |
| P132 | WebSocket | Config handshake | Acquire the model, require the task for the socket kind, reply 'ready' with backend; failure replies an error message and clears the model. | `api/ws/mod.rs:236` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.871 | 0.276 | 239.8 |
| P133 | WebSocket | Media message inference | Acquire guard, take a permit without waiting (429 error message when busy), run compute on the blocking pool, send reply. | `api/ws/mod.rs:293` | none | E71 | Direct | 0.142 | 0.100 | 239.8 |
| P134 | WebSocket | WS audio compute | WAV parse, resample, forward, CTC via the same stt::run. | `api/ws/mod.rs:319` | none | E73 | Stage of the Eval row (cost inside its totals) | 0.161 | 0.077 | 228.9 |
| P135 | WebSocket | WS classify compute | One image through classify_images (always permit-first; the prepare stage and batcher are not used). | `api/ws/mod.rs:328` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.142 | 0.100 | 239.8 |
| P136 | WebSocket | WS detect compute | detect::run with per-message thresholds. | `api/ws/mod.rs:334` | none | E72 | Stage of the Eval row (cost inside its totals) | 0.265 | 0.140 | 235.2 |
| P137 | WebSocket | Reply serialization | Build the versioned message with correlation_id and echo id, send as a text frame. | `api/ws/protocol.rs:188; api/ws/mod.rs:98` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.142 | 0.100 | 239.8 |
| P138 | WebSocket | Close handshake | Send Close with a code, then read until the client's Close or a 2 s grace. | `api/ws/mod.rs:112` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.871 | 0.276 | 239.8 |
| P139 | Runtime | Input validation before forward | Check element count equals shape product, head-specific shape rules and all values finite. | `runtime/torchscript.rs:206; runtime/output.rs:43` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P140 | Runtime | Tensor build and device move | Copy the f32 slice into a libtorch tensor, reshape/permute for layout, move to the device. | `runtime/torchscript.rs:263` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P141 | Runtime | Module forward | forward_ts under no_grad on the blocking thread; threads from libtorch default or TORCH_INTRA_THREADS. | `runtime/torchscript.rs:236` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P142 | Runtime | Output readback | Cast to f32, move to CPU, flatten, check shape against labels and finiteness. | `runtime/torchscript.rs:238` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 18.563 | 28.021 | 191.0 |
| P143 | Runtime | Reference linear classifier forward | Dense dot products plus softmax for engine-demo-tensor (format torviello-tensor-v1, no image spec). | `runtime/reference.rs:72` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P144 | Observability | Metrics registry init | Lazily register eight Prometheus families on first use. | `observability.rs:26` | none | E01 | Stage of the Eval row (cost inside its totals) | 290.384 | 197.033 | 89.0 |
| P145 | Observability | Inference counters | Record shed counts, permit hold ms, prepare wait ms, batch size and wire counters. | `observability.rs:159; observability.rs:164; observability.rs:172; observability.rs:178` | none | E50 | Stage of the Eval row (cost inside its totals) | 0.373 | 0.233 | 175.3 |
| P146 | Observability | JSON log emission | One JSON object per event on stdout; info by default, debug via RUST_LOG. | `observability.rs:211` | none | E50 | Stage of the Eval row (cost inside its totals) | 0.373 | 0.233 | 175.3 |
| P147 | Persistence | SQLite connect | Open the pool (WAL, synchronous normal, 5 s busy timeout, up to 8 connections), creating the file. | `persistence.rs:223` | persistence | — | Not in this build (feature off) | — | — | — |
| P148 | Persistence | Schema migrations | Run sqlx migrations 0001_init, 0002_audit_context, 0003_acquisition_job under a 60 s timeout. | `persistence.rs:237` | persistence | — | Not in this build (feature off) | — | — | — |
| P149 | Persistence | Interrupted job recovery | Mark queued/downloading/verifying jobs from a previous run failed with model.interrupted. | `persistence.rs:277` | persistence | — | Not in this build (feature off) | — | — | — |
| P150 | Persistence | Retention purge and size cap | Delete audit and job rows older than retention_max_age_days at startup and every 3600 s; enforce max_size_bytes by deleting oldest. | `persistence.rs:256; persistence.rs:312; server.rs:76` | persistence | — | Not in this build (feature off) | — | — | — |
| P151 | Persistence | Audit begin/finish | Insert a pending audit row before each inference, download, load and unload, then update its outcome. | `api/mod.rs:390; api/mod.rs:428; persistence.rs:168; persistence.rs:187` | persistence | — | Not in this build (feature off) | — | — | — |
| P152 | Persistence | Acquisition job history | Save the job snapshot at each state change and read the latest on status. | `persistence.rs:91; persistence.rs:118` | persistence | — | Not in this build (feature off) | — | — | — |
| P153 | Persistence | Readiness DB ping | SELECT 1 with a 1 s timeout on every /health and /health/ready call. | `persistence.rs:204; api/health/mod.rs:77` | persistence | — | Not in this build (feature off) | — | — | — |
| P154 | Telemetry | OTLP init | Build OTLP/HTTP-JSON trace and metric exporters when TORCH_OTLP_ENDPOINT is set. | `telemetry.rs:68` | telemetry | — | Not in this build (feature off) | — | — | — |
| P155 | Telemetry | Per-request span and metrics | Create a server span (traceparent honoured) and record request counter and duration; never blocks. | `telemetry.rs:145; api/mod.rs:219` | telemetry | — | Not in this build (feature off) | — | — | — |
| P156 | Telemetry | Background export | Batch span and periodic metric export on background threads (3 s timeout). | `telemetry.rs:80` | telemetry | — | Not in this build (feature off) | — | — | — |
| P157 | Shutdown | Signal handling | Resolve on SIGINT or SIGTERM. | `entry.rs:51` | none | E03 | Direct | 117.440 | 86.195 | 89.0 |
| P158 | Shutdown | Graceful shutdown with deadline | Stop accepting, wait for in-flight requests up to shutdown_timeout_ms (default 15000), then log 'graceful shutdown timed out' and return. | `server.rs:43; server.rs:51` | none | E03 | Direct | 117.440 | 86.195 | 89.0 |
| P159 | Shutdown | Background cleanup and telemetry flush | Abort the purge task and flush telemetry exporters (3 s bound). | `server.rs:64; server.rs:67` | persistence\|telemetry | — | Not in this build (feature off) | — | — | — |
| P160 | Unwired | domain::classify demo path | Stub classification with a fresh bulkhead and breaker per call; no route calls it. | `domain.rs:34` | none | — | Unwired: no runtime path calls it | — | — | — |
| P161 | Unwired | Resilience primitives (bulkhead, circuit breaker, retry, with_timeout) | Only domain::classify uses them, so no request path has a breaker or retry. | `resilience.rs:9; resilience.rs:121` | none | — | Unwired: no runtime path calls it | — | — | — |
| P162 | Unwired | timeout_ms request timeout | The value is validated and reported by /system but no handler or layer enforces it. | `config.rs:208; api/system/mod.rs:82` | none | — | Unwired: no runtime path calls it | — | — | — |
| P163 | Unwired | Config reload and SIGHUP | reload_config, install_sighup_handler and watch_config are never called. | `config.rs:439; config.rs:445; config.rs:450` | none | — | Unwired: no runtime path calls it | — | — | — |
| P164 | Unwired | security.rs helpers | Only RateLimiter is used; sanitize_input, confine_path, decompress_bounded, PageRequest and idempotency_key are not. | `security.rs:14; security.rs:29; security.rs:39; security.rs:105; security.rs:128` | none | — | Unwired: no runtime path calls it | — | — | — |
| P165 | Unwired | TLS termination | tls_min_version is only validated; the listener is plain TCP and TORCH_TLS_CERT/KEY are never read. | `config.rs:364; server.rs:41` | none | — | Unwired: no runtime path calls it | — | — | — |
| P166 | Unwired | Request decompression | Content-Encoding gzip/br/deflate is only checked against Content-Length; the body is never decompressed. | `api/mod.rs:295` | none | — | Unwired: no runtime path calls it | — | — | — |
| P167 | Unwired | Registry register/update/delete | ModelRegistry mutation methods and audit events have no caller. | `model.rs:81; model.rs:98; model.rs:111` | none | — | Unwired: no runtime path calls it | — | — | — |
| P168 | Unwired | auth helpers and log helpers | verify_password_hash, require_role, require_auth, redact_secret, retention_policy and rotate_logs are not called by any route. | `auth.rs:356; auth.rs:381; observability.rs:236; observability.rs:252` | none | — | Unwired: no runtime path calls it | — | — | — |
