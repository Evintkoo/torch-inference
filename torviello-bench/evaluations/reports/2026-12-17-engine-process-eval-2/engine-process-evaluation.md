# Engine per-process evaluation — tables

Markdown copy of `engine-process-evaluation.xlsx`, generated from `results.json` and `inventory.json` by `benchlib.process_eval.report`. Findings and context are in [README.md](README.md). Wall = client round trip; CPU = engine user+system time; CPU util is in percent of one core; RSS in MiB.

## Charts

![wall time per process](media/01-wall-time-per-process.png)

![engine cpu per process](media/02-engine-cpu-per-process.png)

![lifecycle wall vs cpu](media/03-lifecycle-wall-vs-cpu.png)

![inference stage shares](media/04-inference-stage-shares.png)

## Summary

| Item | Value |
|---|---|
| Date | 2026-12-17 |
| Host | Apple M4, 10 logical CPUs, 24.0 GiB, macOS 26.6.2 |
| Engine binary | /Users/evintleovonzko/.cache/torviello/candidate/torviello-engine-a5dccea0 (sha256 a5dccea090d2c477f2158c0551a283e9fbc66c27e09922bfb72ac4af910e4093) |
| Build | cargo build --release --locked --no-default-features --features torchscript -j 2 |
| Revision | 3c2e3adfb7dbab86d41614ae2d41aa0fa6cf4274 |
| libtorch | /Users/evintleovonzko/.cache/torviello/libtorch/torch/lib |
| Host load (1/5/15 min) | start (8.4, 6.9, 6.7); end (8.2, 7.1, 6.7) |
| Inventory | 168 processes. Direct: 32; Not in this build (feature off): 14; Not measured (needs network, OIDC issuer or config change): 9; Split out on the Stages sheet (engine debug log): 19; Stage of the Eval row (cost inside its totals): 85; Unwired: no runtime path calls it: 9 |
| Method | Black-box: the release binary is started with the bench's own engine assets (6 demo models + seeded ResNet-18), HS256 auth on, rate limit raised. Each operation runs N times sequentially on one keep-alive connection after a warmup. Wall = client round trip. Engine CPU = engine user+system time delta over the window / N. CPU util = that delta / window wall (100% = one core). RSS sampled every 2 ms; delta = peak minus RSS at window start. |
| Stages sheet | A second engine with RUST_LOG=torviello_engine=debug and TORCH_PREPARE_SLOTS=4 replays the inference rows; its inference_timing (wait_us = admitted to the start of the permit work, run_us = the permit work: for classify with prepare slots that is forward + softmax + top-k; for detect, stt and tts it also includes decode; On /infer the forward runs before the permit step, so its wait covers parse + forward and its permit work is response encoding.) and prepare_done (classify decode to tensor) events split each request. Phase B is a separate engine run, so its client wall differs from the Evaluation sheet's. Debug logging is never on for the Evaluation sheet. |
| Reading the Inventory sheet | Direct = the Eval row measures exactly this process. Stage = the process runs inside the Eval row; its cost is part of that row, not separable without a rebuild. Green cells are looked up from the Evaluation sheet by Eval ID. |
| Not measured | OIDC (needs an issuer), https/Hugging Face acquisition (network), persistence and telemetry (not compiled in), metal/vulkan/onnx/freeze-shim (not compiled in), unwired code. |
| Caveat | Single host, single run; not a release decision or a competitive claim. |

## Evaluation

| ID | Operation | Area | N | Wall p50 ms | Wall p95 ms | Wall p99 ms | CPU ms/op | CPU util % | RSS peak | RSS Δ | Ops/s at c=1 | Statuses | Load 1m |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| E01 | Process start: spawn to /health/live 200 | Lifecycle | 5 | 120.525 | 168.970 | 168.970 | 96.614 | 70.4 | 88.7 | 88.7 | 7.3 | ok ×5 | 7.4 |
| E02 | Idle (no requests, 3 s window, no models loaded) | Lifecycle | 5 | 3,000.000 | 3,000.000 | 3,000.000 | 0.000 | 0.0 | 88.7 | 88.7 | 0.3 | ok ×5 | 7.4 |
| E03 | Graceful shutdown: SIGTERM to process exit | Lifecycle | 5 | 32.282 | 44.466 | 44.466 | 32.349 | 92.2 | 88.7 | 88.7 | 28.5 | ok ×5 | 7.4 |
| E10 | Model load: engine-demo-torchscript | Model lifecycle | 5 | 0.473 | 6.844 | 6.844 | 1.545 | 89.5 | 92.9 | 3.2 | 579.4 | load 202 ×5 | 7.4 |
| E11 | Model load: engine-demo-affine | Model lifecycle | 5 | 0.419 | 0.445 | 0.445 | 0.340 | 83.4 | 93.0 | 0.0 | 2,451.4 | load 202 ×5 | 7.4 |
| E12 | Model load: engine-demo-detector | Model lifecycle | 5 | 0.354 | 0.472 | 0.472 | 0.301 | 79.9 | 93.0 | 0.0 | 2,656.3 | load 202 ×5 | 7.4 |
| E13 | Model load: engine-demo-stt | Model lifecycle | 5 | 0.344 | 1.332 | 1.332 | 0.301 | 55.0 | 93.0 | 0.0 | 1,826.3 | load 202 ×5 | 7.4 |
| E14 | Model load: engine-demo-tts | Model lifecycle | 5 | 0.469 | 0.523 | 0.523 | 0.377 | 83.3 | 93.0 | 0.0 | 2,210.1 | load 202 ×5 | 7.4 |
| E15 | Model load: engine-demo-tensor | Model lifecycle | 5 | 0.158 | 0.260 | 0.260 | 0.102 | 57.7 | 93.0 | 0.0 | 5,679.1 | load 202 ×5 | 7.4 |
| E16 | Model load: bench-resnet18 | Model lifecycle | 5 | 28.535 | 39.370 | 39.370 | 28.836 | 94.0 | 138.5 | 44.5 | 32.6 | load 202 ×5 | 7.4 |
| E20 | Model unload: engine-demo-torchscript | Model lifecycle | 5 | 0.169 | 0.247 | 0.247 | 0.062 | 34.6 | 92.9 | 0.0 | 5,574.7 | unload 202 ×5 | 7.4 |
| E21 | Model unload: engine-demo-affine | Model lifecycle | 5 | 0.144 | 0.150 | 0.150 | 0.051 | 36.6 | 93.0 | 0.0 | 7,128.0 | unload 202 ×5 | 7.4 |
| E22 | Model unload: engine-demo-detector | Model lifecycle | 5 | 0.132 | 0.166 | 0.166 | 0.044 | 32.0 | 93.0 | 0.0 | 7,312.6 | unload 202 ×5 | 7.4 |
| E23 | Model unload: engine-demo-stt | Model lifecycle | 5 | 0.116 | 0.163 | 0.163 | 0.044 | 35.9 | 93.0 | 0.0 | 8,082.4 | unload 202 ×5 | 7.4 |
| E24 | Model unload: engine-demo-tts | Model lifecycle | 5 | 0.133 | 0.157 | 0.157 | 0.047 | 34.0 | 93.0 | 0.0 | 7,306.4 | unload 202 ×5 | 7.4 |
| E25 | Model unload: engine-demo-tensor | Model lifecycle | 5 | 0.121 | 0.143 | 0.143 | 0.037 | 31.3 | 93.0 | 0.0 | 8,353.0 | unload 202 ×5 | 7.4 |
| E26 | Model unload: bench-resnet18 | Model lifecycle | 5 | 0.227 | 0.240 | 0.240 | 0.116 | 52.1 | 138.5 | 0.0 | 4,485.6 | unload 202 ×5 | 7.4 |
| E27 | Model download, local source: bench-resnet18 (44.6 MB copy + SHA-256 + activate) | Acquisition | 5 | 91.045 | 196.941 | 196.941 | 53.052 | 46.9 | 89.0 | 0.4 | 8.8 | 202 ready ×5 | 8.4 |
| E30 | GET /health/live (liveness) | Health | 500 | 0.073 | 0.086 | 0.097 | 0.024 | 33.8 | 138.8 | 0.0 | 14,222.5 | 200 ×500 | 7.4 |
| E31 | GET /health (status) | Health | 500 | 0.057 | 0.068 | 0.075 | 0.024 | 41.6 | 138.8 | 0.0 | 17,559.6 | 200 ×500 | 7.4 |
| E32 | GET /health/ready (readiness + accelerator) | Health | 500 | 0.058 | 0.066 | 0.072 | 0.024 | 40.5 | 138.8 | 0.0 | 16,929.0 | 200 ×500 | 7.4 |
| E33 | GET /models (catalog list) | Catalog | 500 | 0.095 | 0.110 | 0.127 | 0.060 | 62.5 | 138.8 | 0.0 | 10,519.7 | 200 ×500 | 7.4 |
| E34 | GET /models/{id} (catalog entry) | Catalog | 500 | 0.084 | 0.095 | 0.109 | 0.048 | 56.1 | 138.8 | 0.0 | 11,792.6 | 200 ×500 | 7.4 |
| E35 | GET /models/{id}/status (acquisition status) | Acquisition | 500 | 0.105 | 0.143 | 0.220 | 0.068 | 61.5 | 138.8 | 0.0 | 9,126.5 | 200 ×500 | 7.4 |
| E36 | GET /metrics (Prometheus render) | Observability | 500 | 0.094 | 0.113 | 0.145 | 0.055 | 56.8 | 138.9 | 0.0 | 10,330.7 | 200 ×500 | 7.4 |
| E37 | GET /system (system info) | System | 500 | 0.107 | 0.128 | 0.145 | 0.068 | 62.8 | 138.9 | 0.0 | 9,275.4 | 200 ×500 | 7.4 |
| E38 | GET /openapi.yaml (contract) | Docs | 200 | 0.072 | 0.089 | 0.112 | 0.028 | 38.6 | 138.9 | 0.0 | 13,828.4 | 200 ×200 | 7.4 |
| E39 | GET /docs (Scalar page) | Docs | 200 | 0.056 | 0.069 | 0.084 | 0.023 | 40.4 | 138.9 | 0.0 | 17,302.6 | 200 ×200 | 7.4 |
| E40 | GET /assets/scalar.js (static bundle) | Docs | 100 | 0.424 | 0.500 | 0.544 | 0.392 | 91.1 | 143.3 | 0.0 | 2,327.3 | 200 ×100 | 7.4 |
| E41 | Auth reject: no bearer token (401) | Auth | 500 | 0.058 | 0.070 | 0.080 | 0.019 | 31.5 | 143.3 | 0.0 | 16,892.3 | 401 ×500 | 7.4 |
| E42 | Auth reject: bad HS256 signature (401) | Auth | 500 | 0.060 | 0.071 | 0.083 | 0.020 | 32.5 | 143.3 | 0.0 | 16,425.5 | 401 ×500 | 7.4 |
| E43 | Unknown route (404 after auth) | Routing | 500 | 0.073 | 0.088 | 0.103 | 0.030 | 40.8 | 143.3 | 0.0 | 13,461.4 | 404 ×500 | 7.4 |
| E44 | Wrong method (405) | Routing | 500 | 0.071 | 0.094 | 0.120 | 0.029 | 39.6 | 143.3 | 0.0 | 13,529.6 | 405 ×500 | 7.4 |
| E45 | Not implemented route (501 /v1/chat/completions) | Routing | 500 | 0.081 | 0.134 | 0.237 | 0.040 | 44.2 | 143.3 | 0.0 | 11,111.7 | 501 ×500 | 7.4 |
| E46 | Body over limit (413) | Transport limits | 10 | 2.353 | 3.090 | 3.090 | 2.931 | 116.7 | 176.7 | 3.0 | 398.5 | 413 ×10 | 7.4 |
| E47 | Invalid image bytes (400 decode failure) | Validation | 200 | 0.110 | 0.130 | 0.172 | 0.063 | 56.4 | 177.2 | 0.0 | 8,959.1 | 400 ×200 | 7.4 |
| E48 | Task mismatch (409 detect on a classifier) | Validation | 200 | 0.107 | 0.128 | 0.141 | 0.054 | 49.1 | 177.2 | 0.0 | 9,163.4 | 409 ×200 | 7.4 |
| E49 | Rate limit reject (429, limit exhausted) | Rate limiting | 100 | 0.086 | 0.123 | 0.133 | 0.024 | 26.5 | 88.5 | 0.0 | 11,033.7 | 429 ×100 | 8.6 |
| E50 | POST /classify demo 32x32, 1 image | Classify | 200 | 0.145 | 0.199 | 0.242 | 0.099 | 65.0 | 181.6 | 0.0 | 6,591.7 | 200 ×200 | 7.4 |
| E51 | POST /classify demo 32x32, 8 images | Classify | 100 | 0.215 | 0.265 | 0.291 | 0.163 | 74.0 | 181.7 | 0.0 | 4,547.9 | 200 ×100 | 7.4 |
| E52 | POST /classify ResNet-18 224x224 JPEG, 1 image | Classify | 100 | 10.995 | 22.220 | 25.217 | 18.174 | 139.2 | 186.7 | 2.2 | 76.6 | 200 ×100 | 7.4 |
| E53 | POST /classify ResNet-18, 8 images in one request | Classify | 25 | 88.249 | 117.333 | 117.984 | 292.663 | 320.1 | 339.8 | 0.0 | 10.9 | 200 ×25 | 7.9 |
| E54 | POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy) | Classify | 25 | 23.709 | 25.231 | 25.620 | 28.166 | 118.6 | 338.9 | 0.0 | 42.1 | 200 ×25 | 7.9 |
| E55 | POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests) | Classify | 25 | 75.690 | 86.123 | 106.755 | 417.605 | 556.4 | 385.0 | 16.5 | 13.3 | 200 ×25 | 8.6 |
| E56 | POST /api/v1/classify alias (demo, 1 image) | Classify | 100 | 0.282 | 0.508 | 1.026 | 0.198 | 61.3 | 349.9 | 0.0 | 3,111.3 | 200 ×100 | 8.6 |
| E57 | POST /detect demo 64x64 (forward + NMS) | Detect | 200 | 0.334 | 0.481 | 0.646 | 0.211 | 60.5 | 350.0 | 0.0 | 2,879.7 | 200 ×200 | 8.6 |
| E58 | POST /infer affine float32 [1,1024] JSON | Tensor | 200 | 0.521 | 0.773 | 1.071 | 0.357 | 66.7 | 350.2 | 0.0 | 1,876.0 | 200 ×200 | 8.6 |
| E59 | POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB) | Tensor | 25 | 8.018 | 8.739 | 9.153 | 7.369 | 91.9 | 350.2 | 0.0 | 124.8 | 200 ×25 | 8.6 |
| E60 | POST /stt demo, 1 s 16 kHz WAV | Speech-to-text | 100 | 0.303 | 0.442 | 0.524 | 0.169 | 56.2 | 350.2 | 0.0 | 3,325.4 | 200 ×100 | 8.6 |
| E61 | POST /stt demo, 10 s 16 kHz WAV | Speech-to-text | 25 | 0.590 | 0.752 | 0.825 | 0.491 | 79.2 | 350.3 | 0.0 | 1,617.6 | 200 ×25 | 8.6 |
| E62 | POST /stt demo, 1 s 44.1 kHz WAV (resample path) | Speech-to-text | 100 | 0.367 | 0.509 | 0.580 | 0.239 | 63.6 | 350.3 | 0.0 | 2,669.9 | 200 ×100 | 8.6 |
| E63 | POST /tts demo, PCM (audio/L16) | Text-to-speech | 100 | 0.350 | 0.541 | 0.659 | 0.232 | 64.4 | 350.7 | 0.0 | 2,780.4 | 200 ×100 | 8.6 |
| E64 | POST /tts demo, WAV container | Text-to-speech | 100 | 0.335 | 0.444 | 0.492 | 0.216 | 63.0 | 350.7 | 0.0 | 2,928.0 | 200 ×100 | 8.6 |
| E65 | POST /tts/stream demo (chunked) | Text-to-speech | 100 | 0.391 | 0.489 | 0.531 | 0.250 | 65.8 | 350.7 | 0.0 | 2,638.6 | 200 ×100 | 8.6 |
| E66 | POST /classify demo, protobuf wire (1 image) | Wire | 200 | 0.322 | 0.427 | 0.475 | 0.186 | 57.5 | 350.7 | 0.0 | 3,108.4 | 200 ×200 | 8.6 |
| E67 | POST /classify ResNet-18, protobuf wire (1 image) | Wire | 100 | 13.472 | 18.227 | 21.511 | 19.639 | 140.5 | 350.7 | 0.0 | 71.5 | 200 ×100 | 8.6 |
| E68 | POST /classify ResNet-18, 8 concurrent clients, dynamic batching on | Batching | 25 | 86.778 | 146.134 | 169.190 | 306.220 | 313.5 | 380.6 | 0.0 | 10.2 | 200 ×25 | 8.5 |
| E70 | WS /ws/classify session: connect + config + ready + close | WebSocket | 100 | 1.941 | 2.156 | 2.253 | 0.263 | 13.9 | 312.7 | 0.0 | 528.5 | ready ×100 | 8.6 |
| E71 | WS /ws/classify: one 32x32 image message round trip | WebSocket | 200 | 0.131 | 0.172 | 0.218 | 0.071 | 53.3 | 312.7 | 0.0 | 7,556.3 | classification ×200 | 8.6 |
| E72 | WS /ws/detect: one 64x64 image message round trip | WebSocket | 200 | 0.157 | 0.180 | 0.187 | 0.079 | 49.8 | 312.8 | 0.0 | 6,316.7 | detections ×200 | 8.6 |
| E73 | WS /ws/audio: one 0.5 s WAV message round trip | WebSocket | 200 | 0.134 | 0.177 | 0.287 | 0.057 | 39.8 | 312.8 | 0.0 | 7,056.2 | transcript ×200 | 8.6 |
| E74 | WS ping -> pong | WebSocket | 500 | 0.047 | 0.086 | 0.131 | 0.018 | 32.8 | 312.8 | 0.0 | 18,289.3 | pong ×500 | 8.6 |
| E75 | CORS preflight (OPTIONS /classify with Origin) | Middleware | 500 | 0.091 | 0.118 | 0.147 | 0.022 | 25.0 | 312.6 | 0.0 | 11,138.9 | 204 ×500 | 8.6 |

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
- **E16** — Resident memory kept after load (mean): 9.1 MiB. Read asset, verify SHA-256 against the manifest, TorchScript deserialize, warm-up/probe; synchronous (returns 202 with state ready).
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
- **E54** — Before 21983166 a 1024x1024 PNG (3.1 MB) was answered 400 invalid_input by the multipart extractor's 2 MiB default; since then the configured body limit applies to every extractor.
- **E55** — Wall per op = time for a wave of 8 parallel 1-image requests; CPU util shows cores used.
- **E59** — Before 21983166 [1,3,224,224] (3.1 MB JSON) was refused 413 by the Bytes extractor's 2 MiB default even with INFERENCE_MAX_BODY_BYTES=16 MiB; since then the configured limit applies.
- **E66** — application/x-protobuf ClassifyRequest; compare with E50 (multipart) for the wire cost.
- **E68** — Same wave as E55 with TORCH_PREPARE_SLOTS=10, TORCH_BATCH_MAX=8, TORCH_BATCH_WAIT_US=2000: prepare stage + batch gather + one batched forward. Separate engine instance.
- **E70** — Upgrade, bearer auth, torviello.v1 subprotocol, model bind.
- **E71** — Base64 JSON frame in, typed result frame out.
- **E72** — Base64 JSON frame in, typed result frame out.
- **E73** — Base64 JSON frame in, typed result frame out.
- **E74** — Protocol keepalive; no inference.
- **E75** — Origin = the configured cors_allowed_origin.

## Stages

Engine debug-log split of inference requests (separate run, `TORCH_PREPARE_SLOTS=4`). Times in µs except wall. Permit work is the forward (plus decode on detect and stt, plus encoding on tts). On `/infer` the forward runs before the permit step, so its wait covers parse + forward and its permit work is response encoding.

| ID | Route | Samples | Client wall p50 ms | Decode+preprocess p50 | Admitted to permit work p50 | Permit work p50 | Permit work p95 | Outside logged stages p50 ms |
|---|---|---|---|---|---|---|---|---|
| E50 | /classify | 100 | 0.183 | 6 | 3 | 19 | 26 | 0.155 |
| E51 | /classify | 50 | 0.225 | 35 | 3 | 23 | 29 | 0.164 |
| E52 | /classify | 50 | 15.280 | 823 | 10 | 13,772 | 19,734 | 0.675 |
| E53 | /classify | 20 | 104.422 | 7,124 | 8 | 96,365 | 107,050 | 0.925 |
| E54 | /classify | 20 | 25.816 | 13,355 | 10 | 11,515 | 16,257 | 0.936 |
| E57 | /detect | 100 | 0.160 | — | 5 | 27 | 31 | 0.128 |
| E58 | /infer | 100 | 0.207 | — | 64 | 20 | 23 | 0.123 |
| E59 | /infer | 20 | 4.161 | — | 2,433 | 1,279 | 1,303 | 0.449 |
| E60 | /stt | 50 | 0.131 | — | 4 | 11 | 14 | 0.116 |
| E61 | /stt | 20 | 0.266 | — | 5 | 78 | 119 | 0.183 |
| E63 | /tts | 50 | 0.144 | — | 3 | 37 | 51 | 0.104 |

## Inventory

Measured columns come from the Eval row named in *Eval*; for a *Stage* row they are the parent operation's totals, not the stage alone.

| ID | Area | Process | What it does | Source | Feature | Eval | Measurement | Wall p50 ms | CPU ms/op | RSS peak |
|---|---|---|---|---|---|---|---|---|---|---|
| P001 | Startup | Process start to listening | Wall time from exec of the binary until GET /health/live answers 200 (logging, config, state build, bind). | `main.rs:14; entry.rs:18; server.rs:12` | none | E01 | Direct | 120.525 | 96.614 | 88.7 |
| P002 | Startup | Logging init | Install the JSON tracing subscriber on stdout; level from RUST_LOG, default info. | `observability.rs:211` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P003 | Config | Config file lookup | Read TORCH_CONFIG, else torviello-engine/config/default.toml relative to cwd; an explicit missing path is rejected, a missing default falls back to built-in defaults. | `config.rs:134` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P004 | Config | Config schema validation | Validate the TOML (as JSON) against the JSON schema named by its own 'schema' key before any value is accepted. | `config/schema.rs:7` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P005 | Config | Config TOML parse | Deserialize into FileConfig with deny_unknown_fields. | `config.rs:149` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P006 | Config | Env overlay | Resolve every key as env > file > default (every config key incl. perf keys TORCH_INFERENCE_PERMITS, TORCH_PREPARE_SLOTS, TORCH_BATCH_*); auth_enabled=false is refused. | `config.rs:157; config/perf.rs:88; config/envvars.rs:7` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P007 | Config | Config cross-field validation | Check ceilings, loopback host in local auth mode, OIDC URLs, sqlite: URL, TLS literal '1.3', unsupported accelerators; run once at startup. | `config.rs:319; config/perf.rs:59` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P008 | Config | JWT secret load | Read TORCH_AUTH_JWT_SECRET once (>=32 bytes) into a HS256 key; shorter or absent means every token is refused (401). | `auth.rs:300; api/mod.rs:118` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P009 | Startup | Accelerator probe | Run a one-op tensor on Metal/Vulkan to prove the device; on a CPU-only build returns not_compiled without touching libtorch. | `runtime/probe.rs:109` | metal\|vulkan (CPU-only builds skip the op) | — | Not in this build (feature off) | — | — | — |
| P010 | Startup | Device planning | Pure planner: pick cpu/metal/vulkan from [accelerators] and probe results under accelerator_fallback cpu\|fail; fail refuses start with exit 2. | `runtime/device.rs:112; runtime/plan.rs:13` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P011 | Startup | Model registry load | Parse config/model-registry.toml and validate each record (id, sha256, https source, dims, unique labels). | `model.rs:67; model.rs:139` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P012 | Startup | Asset store init | Create model_root and .staging, canonicalize, refuse symlinked staging. | `asset.rs:42` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P013 | Startup | Acquisition service init | Build the reqwest client (timeout, redirect allowlist) and the download semaphore. | `acquisition.rs:50` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P014 | Startup | Model manager init | Create one unloaded slot per registry record and plan the device. | `runtime.rs:203` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P015 | Startup | Inference pool and stage config | Build the permit semaphore, apply libtorch intra-op threads, log pool_config and stage_config. | `api/mod.rs:91; runtime/pool.rs:111; runtime/pool.rs:275; runtime/batch.rs:203` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P016 | Startup | Prepare stage init | Create the decode-slot semaphore when TORCH_PREPARE_SLOTS>0, else none (decode stays inside the permit). | `runtime/prepare.rs:48` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P017 | Startup | Batcher init | Create the micro-batcher when TORCH_BATCH_MAX>1 (requires prepare slots). | `runtime/batch.rs:97` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P018 | Startup | Rate limiter, OIDC verifier and WS slot init | Build RateLimiter, OidcVerifier (oidc mode only), the WS session semaphore (size max_queue_depth) and ws ping interval. | `api/mod.rs:95; api/mod.rs:106; api/ws/mod.rs:360` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P019 | Startup | TCP bind and serve | Bind host:port (plain TCP, no TLS) and start axum::serve with graceful shutdown. | `server.rs:41; server.rs:44` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P020 | Startup | Router and middleware assembly | Register 36 route-method pairs and stack the four middleware layers plus the outer auth layer. | `api/mod.rs:127` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P021 | Middleware | Rate limit | Global fixed 60 s window counter (not per client), applied to every request including health and metrics; over limit returns 429 with Retry-After 60. | `security.rs:70; api/mod.rs:243` | none | E49 | Direct | 0.086 | 0.024 | 88.5 |
| P022 | Middleware | Route access policy | Decide from the matched path template whether the route needs a token (private > public > default_public). | `config/access.rs:98; api/mod.rs:449` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.095 | 0.060 | 138.8 |
| P023 | Auth | Local HS256 JWT verify | Parse Authorization: Bearer, verify HS256 signature and exp, require non-empty sub and roles. | `auth.rs:320; auth.rs:333; auth.rs:257` | none | E42 | Direct | 0.060 | 0.020 | 143.3 |
| P024 | Auth | OIDC token header checks | Decode JWT header, allow only ES256/RS256/PS256 with kid, reject jku/jwk/x5u/x5c. | `auth.rs:79; auth.rs:165` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P025 | Auth | OIDC JWKS fetch and cache | Single-flight fetch of the JWKS (5 s timeout, 1 MiB cap, 5 min TTL, 10 s unknown-kid retry gate). | `auth.rs:87; auth.rs:126` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P026 | Auth | OIDC signature and claim validation | Verify signature, iss, aud, exp, nbf with clock skew, require sub. | `auth.rs:183` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P027 | Auth | Role/scope authorization | Map route to (role, scope): /system* admin, POST .../download\|load\|unload operator, everything else inference; admin role always passes. | `api/mod.rs:259; api/mod.rs:277; auth.rs:367` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.095 | 0.060 | 138.8 |
| P028 | Middleware | Correlation id | Generate a UUID v4 per request, store it in request extensions, echo as x-request-id. | `api/mod.rs:263; observability.rs:196` | none | E33 | Stage of the Eval row (cost inside its totals) | 0.095 | 0.060 | 138.8 |
| P029 | Middleware | HTTP metrics recording | Inc in-flight gauge, count the request by method, matched path and status, and observe its duration by method and matched path. | `api/mod.rs:192; observability.rs:131; observability.rs:135` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P030 | Middleware | Cache-control header | Add cache-control: no-store to every response except docs, openapi and scalar.js. | `api/mod.rs:361` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P031 | Middleware | CORS | Echo allowed origin headers only when Origin equals cors_allowed_origin. A preflight (OPTIONS with Access-Control-Request-Method) from that origin is answered 204 in authorize_request after the rate limiter and before auth; no handler runs; debug event cors_preflight. | `api/mod.rs:263; api/mod.rs:363; api/mod.rs:406` | none | E75 | Direct | 0.091 | 0.022 | 312.6 |
| P032 | Middleware | Body limit and buffering | Reject gzip/br/deflate requests whose Content-Length exceeds decompression_max, then buffer the whole body up to max_body_bytes (413 beyond, info event body_limit_exceeded). Every POST body route carries DefaultBodyLimit::max(max_body_bytes), so Bytes, Json and Multipart extractors read up to the configured limit, not axum's 2 MiB default. No actual decompression exists. | `api/mod.rs:209; api/mod.rs:321` | none | E46 | Direct | 2.353 | 2.931 | 176.7 |
| P033 | Middleware | Error envelope | Map AppError to RFC 9457 application/problem+json with code, category, request_id and Retry-After. | `error.rs:250; error.rs:274` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P034 | Middleware | 404 and 405 fallbacks | Unmatched path returns 404 (401 first when unauthenticated since 'unmatched' is not public); wrong method returns 405. | `api/mod.rs:353; api/mod.rs:357` | none | E43 | Direct | 0.073 | 0.030 | 143.3 |
| P035 | Middleware | Not-implemented routes | Return 501 for /system/logs (GET, DELETE), /v1/chat/completions, POST /api/v1/models, DELETE /api/v1/models/{modelId}. | `api/mod.rs:151; api/mod.rs:158; api/mod.rs:234` | none | E45 | Direct | 0.081 | 0.040 | 143.3 |
| P036 | Wire | Request encoding detection | Choose protobuf by Content-Type application/x-protobuf\|application/protobuf, else JSON/multipart. | `api/wire/mod.rs:60` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P037 | Wire | Response negotiation | Pick protobuf or JSON by Accept q-values; tie keeps the request's own wire. | `api/wire/mod.rs:81` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P038 | Wire | Protobuf decode | prost-decode the body with zero-copy bytes fields; failure is 400 and logs wire_rejected without content. | `api/wire/mod.rs:126` | none | E66 | Direct | 0.322 | 0.186 | 350.7 |
| P039 | Wire | Protobuf encode | Encode the response message as application/x-protobuf. | `api/wire/mod.rs:169` | none | E66 | Direct | 0.322 | 0.186 | 350.7 |
| P040 | Wire | Wire metric | Count each inference request body by route, wire and decoded\|rejected. | `api/wire/mod.rs:140; observability.rs:188` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P041 | Wire | Response envelope | Wrap data with meta (latency_ms, model_id, backend, version, request_id). | `api/schemas/mod.rs:56` | none | E31 | Stage of the Eval row (cost inside its totals) | 0.057 | 0.024 | 138.8 |
| P042 | Meta | GET /health | Aggregate status with uptime, version and subsystem list (also /api/v1/health); recomputes readiness each call. | `api/health/mod.rs:14` | none | E31 | Direct | 0.057 | 0.024 | 138.8 |
| P043 | Meta | GET /health/live | Static liveness body; no state touched. | `api/health/mod.rs:41` | none | E30 | Direct | 0.073 | 0.024 | 138.8 |
| P044 | Meta | GET /health/ready | Readiness (200 when >=1 model loaded else 503 Retry-After 5) with backend, loaded count and accelerator decision. | `api/health/mod.rs:45` | none | E32 | Direct | 0.058 | 0.024 | 138.8 |
| P045 | Meta | Readiness computation | Per call: config.validate(), optional audit ping, then registry scan; each record's manifest comes from the stamped cache (one lstat of the asset and one stat of manifest.json; a read and parse only when the stamp changed). | `api/health/mod.rs:71; asset.rs:152` | none | E32 | Stage of the Eval row (cost inside its totals) | 0.058 | 0.024 | 138.8 |
| P046 | Meta | GET /models and /api/v1/models | List all registry models; per record the manifest comes from the stamped cache: a checked entry is served without a stat call for 250 ms (CATALOG_REVALIDATE, owner decision D3, ticket 0078), then the two stat calls re-check it; no manifest read while nothing changed on disk. An out-of-band change is seen at most 250 ms late. Plus download state and load state. | `api/catalog/mod.rs:10; api/catalog/mod.rs:40; asset.rs:29; asset.rs:261` | none | E33 | Direct | 0.095 | 0.060 | 138.8 |
| P047 | Meta | GET /models/{modelId} | One model detail incl. asset digest and provenance. | `api/catalog/mod.rs:26` | none | E34 | Direct | 0.084 | 0.048 | 138.8 |
| P048 | Meta | GET /system | Effective runtime info and limits; needs admin role. | `api/system/mod.rs:27` | none | E37 | Direct | 0.107 | 0.068 | 138.9 |
| P049 | Meta | GET /metrics | Gather and text-encode the Prometheus registry. | `api/metrics/mod.rs:7; observability.rs:243` | none | E36 | Direct | 0.094 | 0.055 | 138.9 |
| P050 | Meta | GET /docs, /openapi.yaml, /assets/scalar.js | Serve embedded static HTML, OpenAPI YAML and the Scalar JS bundle. | `api/docs.rs:22; api/docs.rs:26; api/docs.rs:33` | none | E39 | Direct | 0.056 | 0.023 | 138.9 |
| P051 | Lifecycle | POST /models/{modelId}/download | Parse the JSON source request, audit it, and start an acquisition job (202 with the job). | `api/models/mod.rs:19` | none | E27 | Direct | 91.045 | 53.052 | 89.0 |
| P052 | Lifecycle | Download request validation | Look up the registry record, check the optional expected digest against the registry hash, validate the source. | `acquisition.rs:82; acquisition.rs:379; acquisition.rs:201` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P053 | Lifecycle | Local source validation | Require a normal relative path under model_root, no symlink components, regular file under max_model_bytes. | `asset.rs:63; asset.rs:201; asset.rs:242` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P054 | Lifecycle | HTTPS source validation | Require https on port 443, no userinfo, host in model_source_allowlist (wildcards *.x allowed). | `acquisition.rs:393; acquisition/source.rs:7` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P055 | Lifecycle | Hugging Face URL build | Compose and validate a huggingface.co resolve URL from repository, revision and file. | `acquisition/source.rs:70` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P056 | Lifecycle | Job admission and dedup | Reject a second active job for the model (409), return the existing ready job or an installed job, cap tracked jobs at max_queue_depth (429), spawn the runner. | `acquisition.rs:82; acquisition.rs:409` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P057 | Lifecycle | Job runner and concurrency gate | Background task takes a download_concurrency permit, moves state queued->downloading->verifying->ready\|failed. | `acquisition.rs:243` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P058 | Lifecycle | Local copy to staging | Copy the source file into .staging/<task>.part with a size bound. | `asset.rs:118; asset.rs:256` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P059 | Lifecycle | HTTPS streaming download | Stream the body to staging with redirect allowlist, content-length check and per-chunk size bound, updating job progress. | `acquisition.rs:298; acquisition/source.rs:35` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P060 | Lifecycle | Digest verify and atomic commit | SHA-256 the staged file (hardware SHA-2 instructions via sha2 0.11 when present; info event digest_impl at startup names the backend; debug event asset_digest with bytes and micros), compare with the registry content_hash, rename to asset.bin, write manifest.json atomically and drop the cached manifest entry. | `asset.rs:251; asset.rs:386; asset.rs:437; asset.rs:445` | none | E27 | Stage of the Eval row (cost inside its totals) | 91.045 | 53.052 | 89.0 |
| P061 | Lifecycle | GET /models/{modelId}/status | Return the in-memory job, else durable history, else an installed job, else 409. | `api/models/mod.rs:41; acquisition.rs:155` | none | E35 | Direct | 0.105 | 0.068 | 138.8 |
| P062 | Lifecycle | GET /models/{modelId}/download/progress | SSE stream polling the job every 200 ms with 15 s keep-alive until a terminal state. | `api/models/mod.rs:51; acquisition.rs:170` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P063 | Lifecycle | POST /models/{modelId}/load | Synchronously load the model and answer 202 with the slot (blocks until Ready or error). | `api/models/mod.rs:65` | none | E16 | Direct | 28.535 | 28.836 | 138.5 |
| P064 | Lifecycle | Load single-flight and capacity policy | Mark queued, serialize per model on load_lock, return if already Ready, refuse beyond max_loaded_models (409). | `runtime.rs:280; runtime.rs:292` | none | E16 | Stage of the Eval row (cost inside its totals) | 28.535 | 28.836 | 138.5 |
| P065 | Lifecycle | Asset variant selection | Resolve asset.bin or a sibling plain\|frozen\|channels_last\|fused file named in the manifest; missing variant serves plain. | `asset/variant.rs:69; runtime.rs:297` | none | E16 | Stage of the Eval row (cost inside its totals) | 28.535 | 28.836 | 138.5 |
| P066 | Lifecycle | Load-time digest check | Digest the asset on the blocking pool (hardware SHA-256; debug event asset_digest, phase load) and compare with the manifest; a mismatch refuses the load (409 model.digest_mismatch, slot failed); variant mismatch logs asset_digest_mismatch. A digest computed earlier in the same process is reused (debug event asset_digest_reused) while the asset's length, mtime, inode and ctime are unchanged and the file is older than 2 s (owner decision D2, ticket 0078); the first load of an asset in a process always hashes. TORCH_DIGEST_CACHE=false hashes on every load. | `runtime.rs:323; asset.rs:186; asset.rs:94; runtime/variant.rs:13` | none | E16 | Stage of the Eval row (cost inside its totals) | 28.535 | 28.836 | 138.5 |
| P067 | Lifecycle | Freeze at load | Freeze a plain TorchScript asset once through the native shim and cache it next to the asset. | `runtime/freeze.rs:20` | freeze-shim | — | Not in this build (feature off) | — | — | — |
| P068 | Lifecycle | Runtime dispatch | Pick reference, TorchScript or ONNX adapter by registry format; unknown or uncompiled format is 503 model.backend_unavailable. | `runtime/loader.rs:13` | none | E16 | Stage of the Eval row (cost inside its totals) | 28.535 | 28.836 | 138.5 |
| P069 | Lifecycle | TorchScript module load | Check size and label/spec bounds, load the module on CPU with libtorch, move to Metal/Vulkan when selected. | `runtime/torchscript.rs:16; runtime/torchscript.rs:103; runtime/torchscript.rs:93` | torchscript | E16 | Stage of the Eval row (cost inside its totals) | 28.535 | 28.836 | 138.5 |
| P070 | Lifecycle | Reference classifier load | Parse the JSON linear-classifier asset (engine-demo-tensor) and validate its dimensions. | `runtime/reference.rs:30` | none | E15 | Stage of the Eval row (cost inside its totals) | 0.158 | 0.102 | 93.0 |
| P071 | Lifecycle | ONNX load | Load an ONNX model through ort with intra-op threads. | `runtime/onnx.rs:44` | onnx | — | Not in this build (feature off) | — | — | — |
| P072 | Lifecycle | POST /models/{modelId}/unload | Move Ready->Draining, poll every 10 ms until no request holds the model or download_timeout_ms elapses (409 busy), then drop the runtime. | `runtime.rs:353; api/models/mod.rs:82` | none | E26 | Direct | 0.227 | 0.116 | 138.5 |
| P073 | Lifecycle | Model guard acquire | Per request: validate id, find slot, require Ready, bump the reference count (RAII guard drops it). | `runtime.rs:387` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P074 | Lifecycle | Model id validation | Allow only [A-Za-z0-9._-] starting alphanumeric, at most 128 bytes. | `model.rs:192` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P075 | Admission | Permit admission | Take an inference permit without waiting (WS) or after a bounded wait of inference_queue_wait_ms with at most max_queue_depth waiters; otherwise shed 429. | `runtime/pool.rs:154; runtime/pool.rs:164` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P076 | Admission | Blocking inference run | Run the handler's CPU work on a spawn_blocking thread holding the permit; observe permit hold and (debug) wait_us and run_us. | `runtime/pool.rs:355` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P077 | Admission | Multi-step permit use | Run parse, forward and serialize as three blocking steps under one permit (/infer only). | `runtime/pool.rs:337` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.521 | 0.357 | 350.2 |
| P078 | Admission | Adaptive intra-op threads | Set libtorch threads per request from an even share of the budget when adaptive_threads is on. | `runtime/pool.rs:314` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P079 | Admission | Prepare stage | Bounded blocking stage for classify decode and normalize outside the permit (slot wait recorded, shed 429). | `runtime/prepare.rs:71; runtime/prepare.rs:88` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P080 | Batching | Batch queue submit | Queue a prepared tensor for the same model; shed 429 when the queue is full; start the flusher task. | `runtime/batch.rs:144` | none | E68 | Stage of the Eval row (cost inside its totals) | 86.778 | 306.220 | 380.6 |
| P081 | Batching | Batch gather and wait | Wait up to batch_wait_us for company, select same-model rows up to batch_max. | `runtime/batch.rs:216; runtime/batch.rs:238` | none | E68 | Stage of the Eval row (cost inside its totals) | 86.778 | 306.220 | 380.6 |
| P082 | Batching | Batched forward and per-request ranking | One forward over concatenated rows, then split and rank each request with its own top_k. | `runtime/batch.rs:278; runtime/batch.rs:326; runtime/batch.rs:342` | none | E68 | Stage of the Eval row (cost inside its totals) | 86.778 | 306.220 | 380.6 |
| P083 | Classify | POST /classify (and /api/v1/classify) | Full request: parse, decode, preprocess, admit, forward, softmax, top-k, respond. | `api/classify/mod.rs:142` | none | E52 | Direct | 10.995 | 18.174 | 186.7 |
| P084 | Classify | Form read and wire select | Pick protobuf or multipart reading from Content-Type. | `api/classify/mod.rs:129` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P085 | Classify | Multipart parse | Stream fields images (image/* only, max max_batch_size clamp 1..128), model_id, top_k; each part read with at most one copy. | `api/classify/mod.rs:58; api/upload.rs:18` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P086 | Classify | Protobuf form parse | Decode ClassifyRequest and enforce the image count. | `api/classify/mod.rs:99` | none | E67 | Stage of the Eval row (cost inside its totals) | 13.472 | 19.639 | 350.7 |
| P087 | Classify | Form validation | Require valid model_id, 1..limit non-empty images, top_k 1..=1000 (default 5). | `api/classify/mod.rs:112` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P088 | Classify | Model acquire and task check | Acquire the guard and require task classification (409 task_mismatch otherwise). | `api/classify/mod.rs:158` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P089 | Classify | Inference orchestration | Pick path: permit-first (default), or prepare stage then permit, or prepare stage then batcher; begin and finish audit. | `api/classify/prepared.rs:142` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P090 | Classify | Image decode | Guess format and decode JPEG/PNG with dimension 8192 and 256 MiB allocation limits. | `api/classify/mod.rs:258` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P091 | Classify | Colour conversion | Convert to the model's channel count (1, 3 or 4) only when the source layout differs. | `api/classify/preprocess.rs:317` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P092 | Classify | Resize vertical pass | Triangle-filter vertical resample into an f32 scratch buffer reused across the batch. | `api/classify/preprocess.rs:145` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P093 | Classify | Resize horizontal pass and normalize | Horizontal resample, round to u8, write [0,1] floats in NCHW or channels-last. | `api/classify/preprocess.rs:169` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P094 | Classify | Batch tensor assembly | Collect normalized rows into one [N,C,H,W] buffer and shape. | `api/classify/prepared.rs:51` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P095 | Classify | Forward pass with softmax | Validate shape and finiteness, build the tensor, run the TorchScript module under no_grad, read back, softmax each row in place. | `api/classify/prepared.rs:103; runtime/torchscript.rs:206; runtime/output.rs:28` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P096 | Classify | Top-k ranking | Select top_k scores per row with ties broken by class index. | `api/classify/mod.rs:207; api/classify/prepared.rs:119` | none | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P097 | Classify | Classify response build | Wrap in envelope or encode ClassifyResponse protobuf and set latency_ms. | `api/classify/mod.rs:166` | none | E52 | Stage of the Eval row (cost inside its totals) | 10.995 | 18.174 | 186.7 |
| P098 | Detect | POST /detect (and /api/v1/detect) | Full request: parse, decode, normalize, forward, threshold, NMS, respond. | `api/detect/mod.rs:312` | none | E57 | Direct | 0.334 | 0.211 | 350.0 |
| P099 | Detect | Form parse and validate | Multipart or protobuf read; thresholds in [0,1], max_detections 1..=1000. | `api/detect/mod.rs:210; api/detect/mod.rs:251; api/detect/mod.rs:300` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.334 | 0.211 | 350.0 |
| P100 | Detect | Model acquire and permit | Acquire guard (task detection), take a permit with bounded wait. | `api/detect/mod.rs:324; api/detect/mod.rs:328` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.334 | 0.211 | 350.0 |
| P101 | Detect | Image decode and normalize | Decode and resize/normalize to the detector's 3x64x64 input. | `api/detect/mod.rs:375; api/classify/preprocess.rs:333` | none | E57 | Split out on the Stages sheet (engine debug log) | 0.334 | 0.211 | 350.0 |
| P102 | Detect | Detector forward | Run the TorchScript detector returning [1,N,5+K] rows. | `runtime/torchscript.rs:206` | torchscript | E57 | Split out on the Stages sheet (engine debug log) | 0.334 | 0.211 | 350.0 |
| P103 | Detect | Candidate scoring and rescale | Score objectness times best class, threshold, rescale boxes to source image and clamp. | `api/detect/mod.rs:148` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.334 | 0.211 | 350.0 |
| P104 | Detect | Non-maximum suppression | Sort by confidence then index, greedy per-class IoU suppression, cap at max_detections. | `api/detect/mod.rs:86; api/detect/mod.rs:187` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.334 | 0.211 | 350.0 |
| P105 | Detect | Detect response build | Envelope or DetectResponse protobuf with boxes. | `api/detect/mod.rs:336` | none | E57 | Stage of the Eval row (cost inside its totals) | 0.334 | 0.211 | 350.0 |
| P106 | Tensor | POST /infer | Generic float32 tensor inference (JSON or protobuf), three blocking steps under one permit. | `api/tensor/mod.rs:111` | none | E58 | Direct | 0.521 | 0.357 | 350.2 |
| P107 | Tensor | Content-Type dispatch | Protobuf or application/json, otherwise 415. | `api/tensor/mod.rs:118` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.521 | 0.357 | 350.2 |
| P108 | Tensor | Body decode and validation | Decode JSON or InferRequest, validate dtype float32, rank<=8, elements<=1,048,576, finite data (the only input finiteness scan on /infer; the input is marked validated). Debug event infer_steps splits parse, infer and encode. | `api/tensor/mod.rs:41; api/tensor/mod.rs:56` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.521 | 0.357 | 350.2 |
| P109 | Tensor | Tensor forward | Acquire guard (task tensor) and run the module on the data. | `api/tensor/mod.rs:134; runtime/torchscript.rs:206` | torchscript | E58 | Split out on the Stages sheet (engine debug log) | 0.521 | 0.357 | 350.2 |
| P110 | Tensor | Response serialize | Build envelope and serialize to JSON or protobuf on the blocking pool. | `api/tensor/mod.rs:91; api/tensor/mod.rs:153` | none | E58 | Stage of the Eval row (cost inside its totals) | 0.521 | 0.357 | 350.2 |
| P111 | STT | POST /stt (and /api/v1/stt) | Full request: parse, WAV decode, resample, forward, CTC decode, respond. | `api/stt/mod.rs:115` | none | E60 | Direct | 0.303 | 0.169 | 350.2 |
| P112 | STT | Form parse and validate | Multipart file part read and model_id, response_format check. | `api/stt/mod.rs:40; api/stt/mod.rs:83` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.303 | 0.169 | 350.2 |
| P113 | STT | WAV parse and downmix | Walk RIFF chunks, accept PCM 8/16/24/32 and float32, average channels to mono, bound by 120 s and 8 channels. | `audio.rs:38` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.303 | 0.169 | 350.2 |
| P114 | STT | Audio resample | Linear-interpolation resample to the model rate (16 kHz). | `audio.rs:147` | none | E62 | Stage of the Eval row (cost inside its totals) | 0.367 | 0.239 | 350.3 |
| P115 | STT | CTC forward | Run the speech module on [1,samples] to [1,frames,vocab] logits. | `api/stt/mod.rs:165; runtime/torchscript.rs:206` | torchscript | E60 | Split out on the Stages sheet (engine debug log) | 0.303 | 0.169 | 350.2 |
| P116 | STT | CTC greedy decode | Argmax per frame, collapse repeats, drop blank and special labels, '\|' to space. | `audio.rs:206` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.303 | 0.169 | 350.2 |
| P117 | STT | STT response build | JSON envelope, plain text, or TranscribeResponse protobuf. | `api/stt/mod.rs:139` | none | E60 | Stage of the Eval row (cost inside its totals) | 0.303 | 0.169 | 350.2 |
| P118 | TTS | POST /tts and POST /tts/stream (and /api/v1 aliases) | Full request: decode, validate, tokenize, forward, resample to 24 kHz, PCM16/WAV or chunked stream. | `api/tts/mod.rs:169; api/tts/mod.rs:188` | none | E63 | Direct | 0.350 | 0.232 | 350.7 |
| P119 | TTS | Request decode and validation | JSON or SynthesizeRequest; text 1..5000 chars; speed/pitch must be 1.0, voice default, sample_rate 24000; format pcm_s16le or wav. | `api/tts/mod.rs:50; api/tts/mod.rs:85` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.350 | 0.232 | 350.7 |
| P120 | TTS | Text tokenization | Map text to vocabulary ids (word-start piece, unk runs, end token), max 400 tokens. | `api/tts/text.rs:24` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.350 | 0.232 | 350.7 |
| P121 | TTS | Synthesis forward | Run the TorchScript synthesizer ([1,tokens] ids to [1,samples]); reject empty or >60 s output. | `api/tts/mod.rs:120; runtime/torchscript.rs:206` | torchscript | E63 | Split out on the Stages sheet (engine debug log) | 0.350 | 0.232 | 350.7 |
| P122 | TTS | Output resample | Linear resample from the model rate to 24 kHz. | `audio.rs:147` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.350 | 0.232 | 350.7 |
| P123 | TTS | PCM16 encode | Clamp and convert floats to little-endian i16. | `audio.rs:167` | none | E63 | Stage of the Eval row (cost inside its totals) | 0.350 | 0.232 | 350.7 |
| P124 | TTS | WAV wrap | Prefix a 44-byte header when format is wav. | `audio.rs:184` | none | E64 | Stage of the Eval row (cost inside its totals) | 0.335 | 0.216 | 350.7 |
| P125 | TTS | Stream chunking | Slice the finished PCM into 9,600-byte chunks sharing one buffer and stream them (synthesis completes before the first chunk). | `api/tts/mod.rs:206` | none | E65 | Direct | 0.391 | 0.250 | 350.7 |
| P126 | WebSocket | WS upgrade handshake | Validate the upgrade, require Sec-WebSocket-Protocol torviello.v1, take a session slot (max_queue_depth, else 503), set message and frame size to 4x max_frame_bytes. | `api/ws/mod.rs:60` | none | E70 | Direct | 1.941 | 0.263 | 312.7 |
| P127 | WebSocket | Session loop | select over the ping ticker and incoming frames until close or error. | `api/ws/mod.rs:129` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.941 | 0.263 | 312.7 |
| P128 | WebSocket | Ping and missed-pong close | Send a Ping every TORCH_WS_PING_INTERVAL_MS (default 20 s); close 1001 'no pong' after two missed pongs. | `api/ws/mod.rs:144; api/ws/mod.rs:360` | none | E74 | Direct | 0.047 | 0.018 | 312.8 |
| P129 | WebSocket | Frame classification | Binary frame closes 1003; text over max_frame_bytes closes 1009; pong resets the missed counter. | `api/ws/mod.rs:159; api/ws/mod.rs:163` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.131 | 0.071 | 312.7 |
| P130 | WebSocket | Message parse | Parse JSON object with v=1, optional id (<=64 printable bytes), type config\|ping\|close\|audio\|image; fatal violations answer error and close 4400. | `api/ws/protocol.rs:135` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.131 | 0.071 | 312.7 |
| P131 | WebSocket | Base64 decode and option bounds | Decode STANDARD base64 data (non-empty); top_k and max_detections 1..=1000, thresholds in [0,1]. | `api/ws/protocol.rs:162` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.131 | 0.071 | 312.7 |
| P132 | WebSocket | Config handshake | Acquire the model, require the task for the socket kind, reply 'ready' with backend; failure replies an error message and clears the model. | `api/ws/mod.rs:236` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.941 | 0.263 | 312.7 |
| P133 | WebSocket | Media message inference | Acquire guard, take a permit without waiting (429 error message when busy), run compute on the blocking pool, send reply. | `api/ws/mod.rs:293` | none | E71 | Direct | 0.131 | 0.071 | 312.7 |
| P134 | WebSocket | WS audio compute | WAV parse, resample, forward, CTC via the same stt::run. | `api/ws/mod.rs:319` | none | E73 | Stage of the Eval row (cost inside its totals) | 0.134 | 0.057 | 312.8 |
| P135 | WebSocket | WS classify compute | One image through classify_images (always permit-first; the prepare stage and batcher are not used). | `api/ws/mod.rs:328` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.131 | 0.071 | 312.7 |
| P136 | WebSocket | WS detect compute | detect::run with per-message thresholds. | `api/ws/mod.rs:334` | none | E72 | Stage of the Eval row (cost inside its totals) | 0.157 | 0.079 | 312.8 |
| P137 | WebSocket | Reply serialization | Build the versioned message with correlation_id and echo id, send as a text frame. | `api/ws/protocol.rs:188; api/ws/mod.rs:98` | none | E71 | Stage of the Eval row (cost inside its totals) | 0.131 | 0.071 | 312.7 |
| P138 | WebSocket | Close handshake | Send Close with a code, then read until the client's Close or a 2 s grace. | `api/ws/mod.rs:112` | none | E70 | Stage of the Eval row (cost inside its totals) | 1.941 | 0.263 | 312.7 |
| P139 | Runtime | Input validation before forward | Check element count equals shape product, head-specific shape rules and all values finite; the finiteness scan is skipped for inputs the API already validated (/infer). | `runtime/torchscript.rs:231; runtime/output.rs:43` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P140 | Runtime | Tensor build and device move | Copy the f32 slice into a libtorch tensor, reshape/permute for layout, move to the device. | `runtime/torchscript.rs:263` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P141 | Runtime | Module forward | forward_ts under no_grad on the blocking thread; threads from libtorch default or TORCH_INTRA_THREADS. | `runtime/torchscript.rs:236` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P142 | Runtime | Output readback | Cast to f32, move to CPU, flatten, check shape against labels and finiteness. | `runtime/torchscript.rs:238` | torchscript | E52 | Split out on the Stages sheet (engine debug log) | 10.995 | 18.174 | 186.7 |
| P143 | Runtime | Reference linear classifier forward | Dense dot products plus softmax for engine-demo-tensor (format torviello-tensor-v1, no image spec). | `runtime/reference.rs:72` | none | — | Not measured (needs network, OIDC issuer or config change) | — | — | — |
| P144 | Observability | Metrics registry init | Lazily register eight Prometheus families on first use. | `observability.rs:26` | none | E01 | Stage of the Eval row (cost inside its totals) | 120.525 | 96.614 | 88.7 |
| P145 | Observability | Inference counters | Record shed counts, permit hold ms, prepare wait ms, batch size and wire counters. | `observability.rs:159; observability.rs:164; observability.rs:172; observability.rs:178` | none | E50 | Stage of the Eval row (cost inside its totals) | 0.145 | 0.099 | 181.6 |
| P146 | Observability | JSON log emission | One JSON object per event on stdout; info by default, debug via RUST_LOG. | `observability.rs:211` | none | E50 | Stage of the Eval row (cost inside its totals) | 0.145 | 0.099 | 181.6 |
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
| P157 | Shutdown | Signal handling | Resolve on SIGINT or SIGTERM. | `entry.rs:51` | none | E03 | Direct | 32.282 | 32.349 | 88.7 |
| P158 | Shutdown | Graceful shutdown with deadline | Stop accepting, wait for in-flight requests up to shutdown_timeout_ms (default 15000), then log 'graceful shutdown timed out' and return. | `server.rs:43; server.rs:51` | none | E03 | Direct | 32.282 | 32.349 | 88.7 |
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
