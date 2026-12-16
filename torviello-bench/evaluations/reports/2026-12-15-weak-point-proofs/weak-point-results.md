# Weak-point proof results — old vs new engine (2026-12-16)

Ticket 0076. This report gives the result of every weak point found by the [2026-12-15 performance review](../2026-12-15-engine-process-eval/performance-review.md) and compares every evaluated process on the old and the new engine binary.

| | Old | New |
|---|---|---|
| Binary | `ec57b66a`, built at 3ff20016 (the 2026-12-15 report's binary) | `89114de5`, built at 20506286 |
| Runs | old-1, old-2, old-3 | new-1, new-2, new-3 |
| Order | alternated old, new, old, new, old, new on the same host, 03:36–03:53 on 2026-12-16 | |
| Host | Apple M4, 10 logical CPUs, load average 4–6, AC power | same |

**How to read the outcome column.** Each value is the median of three runs.
- **faster**: every new run beat every old run.
- **slower**: every new run was behind every old run.
- **overlap**: the runs overlap, and no claim is made, whatever the medians say.

A change of a few percent on a sub-millisecond row is within run-to-run noise on this host.

> **Warning: possible slowdown, not settled.** Several request paths the fixes did not change measured slower on the new binary: E30, E50, E52, E58 and E59 by +10% to +28% (overlapping runs), and most input-size sweep steps by +20% to +50% (single runs, a busier host for the new one). None of it is proven, and none of it is ruled out. See sections 2 and 4. A controlled interleaved rerun on a quiet host is needed before merge.

## 1. Weak points: result

| ID | Weak point | Old | New | Result | Commits |
|---|---|---|---|---|---|
| W1 | Body limit stuck at 2 MiB | 3.1 MB `/infer` JSON → 413 (plain text); 3.1 MB PNG on `/classify` → 400 | both → **200** with a 16 MiB limit; limit + 1 byte → 413 with the JSON envelope | **Fixed** | 21983166, 0f44af2f |
| W2 | CORS preflight refused | E75: 401 ×500 | E75: **204 ×500**, with CORS headers, no handler run | **Fixed** | 21983166 |
| W3 | Model load and download spend most CPU hashing | E16 load 94.5 ms, CPU 92.8 ms; E27 download 130 ms, CPU 120 ms | E16 **34.1 ms**, CPU 33.2 ms (-64%); E27 **49.2 ms**, CPU 40.7 ms (-66%). Digest 94.9 → 29.5 ms (3.2×) | **Improved**; target partly met (CPU −64% against a −76% bar) | 20506286 |
| W4 | `GET /models` costs far more than one entry | E33 CPU 0.128 ms/request; reads manifests from disk every request | E33 CPU **0.077 ms** (-40%); no file read on a cache hit; E33/E34 = 1.72 | **Improved**; target partly met (ratio above 1.5) | 08b8ca38 |
| W5 | Large images spend most prepare time in decode | E54 20.4 ms; decode is 84–90% of prepare | E54 21.7 ms (overlap) | **Blocked**: needs turbojpeg (not approved) and an image corpus (not supplied) | — |
| W6 | JSON tensor requests dominated by JSON work | E59 CPU 4.62 ms | E59 CPU 5.89 ms (overlap). Q3: parse 1.77 ms + encode 0.99 ms vs forward 0.055 ms | **Not fixed**: needs a new JSON number parser; one duplicate scan removed | 6380791c |
| W7 | Small requests mostly overhead | E50 CPU 0.061 ms | E50 CPU 0.068 ms (overlap). Q4: no frame outside the forward above 10% | **Not fixed**: no single cost worth cutting | — |
| W8 | More CPU per image with several images or clients | — | — | Out of this plan: ticket 0072 (batching, threads) | — |
| W9 | Overload shed at once instead of queued | — | — | Out of this plan: model lifecycle and admission plan | — |
| W10 | Memory stays high after a burst | — | — | Out of this plan: ticket 0061 (blocked on runner access) | — |
| W11 | Scaling instrument does not guard itself | started at load 75 without refusing; non-2xx codes lost | refuses a busy host (exit 3); keeps every status code; judges each level by other processes' CPU | **Fixed** | aa98783a, a0302998, add727bf |

**Summary:** 3 fixed (W1, W2, W11); 2 improved but short of their frozen targets (W3, W4); 2 not fixed (W6, W7); 1 blocked on your approval (W5); 3 out of this plan's scope (W8–W10).

## 2. Every process, old vs new

Wall = client round trip p50. CPU = engine CPU per operation. RSS peak from the run nearest the median (old-1, new-1).


### Lifecycle

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E01 | Process start: spawn to /health/live 200 | 114 → 115 | +1% | 86.4 → 85.6 | -1% | overlap / overlap | 88.5 → 88.7 | ok ×5 |
| E02 | Idle (no requests, 3 s window, no models loaded) | 3,000 → 3,000 | +0% | 0.000 → 0.000 | — | overlap / overlap | 88.5 → 88.7 | ok ×5 |
| E03 | Graceful shutdown: SIGTERM to process exit | 34.2 → 36.9 | +8% | 31.2 → 33.3 | +7% | overlap / overlap | 88.5 → 88.7 | ok ×5 |

### Model lifecycle

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E10 | Model load: engine-demo-torchscript | 0.613 → 1.41 | +131% | 2.02 → 2.67 | +32% | slower / overlap | 93.0 → 93.0 | load 202 ×5 |
| E11 | Model load: engine-demo-affine | 0.451 → 0.874 | +94% | 0.433 → 0.747 | +72% | overlap / overlap | 93.1 → 93.1 | load 202 ×5 |
| E12 | Model load: engine-demo-detector | 0.409 → 0.943 | +131% | 0.357 → 0.744 | +108% | slower / slower | 93.1 → 93.2 | load 202 ×5 |
| E13 | Model load: engine-demo-stt | 0.442 → 1.29 | +192% | 0.370 → 0.779 | +110% | overlap / overlap | 93.1 → 93.2 | load 202 ×5 |
| E14 | Model load: engine-demo-tts | 0.498 → 1.38 | +177% | 0.420 → 0.715 | +70% | overlap / overlap | 93.1 → 93.2 | load 202 ×5 |
| E15 | Model load: engine-demo-tensor | 0.207 → 0.441 | +113% | 0.130 → 0.241 | +86% | overlap / overlap | 93.1 → 93.2 | load 202 ×5 |
| E16 | Model load: bench-resnet18 | 94.5 → 34.1 | -64% | 92.8 → 33.2 | -64% | **faster** / **faster** | 139 → 141 | load 202 ×5 |
| E20 | Model unload: engine-demo-torchscript | 0.191 → 0.336 | +76% | 0.088 → 0.180 | +105% | slower / overlap | 93.0 → 93.0 | unload 202 ×5 |
| E21 | Model unload: engine-demo-affine | 0.151 → 0.368 | +144% | 0.056 → 0.149 | +165% | overlap / overlap | 93.1 → 93.1 | unload 202 ×5 |
| E22 | Model unload: engine-demo-detector | 0.140 → 0.381 | +172% | 0.054 → 0.153 | +182% | slower / slower | 93.1 → 93.2 | unload 202 ×5 |
| E23 | Model unload: engine-demo-stt | 0.138 → 0.407 | +195% | 0.057 → 0.155 | +173% | slower / slower | 93.1 → 93.2 | unload 202 ×5 |
| E24 | Model unload: engine-demo-tts | 0.144 → 0.254 | +77% | 0.054 → 0.097 | +81% | overlap / overlap | 93.1 → 93.2 | unload 202 ×5 |
| E25 | Model unload: engine-demo-tensor | 0.131 → 0.204 | +55% | 0.041 → 0.066 | +58% | overlap / overlap | 93.1 → 93.2 | unload 202 ×5 |
| E26 | Model unload: bench-resnet18 | 0.242 → 0.363 | +50% | 0.136 → 0.205 | +51% | overlap / overlap | 139 → 141 | unload 202 ×5 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E27 | Model download, local source: bench-resnet18 (44.6 MB copy + SHA-256 + activate) | 130 → 49.2 | -62% | 120 → 40.7 | -66% | **faster** / **faster** | 89.0 → 89.0 | 202 ready ×5 |

### Health

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E30 | GET /health/live (liveness) | 0.077 → 0.081 | +5% | 0.026 → 0.030 | +16% | overlap / overlap | 139 → 141 | 200 ×500 |
| E31 | GET /health (status) | 0.067 → 0.056 | -17% | 0.029 → 0.024 | -17% | overlap / overlap | 139 → 141 | 200 ×500 |
| E32 | GET /health/ready (readiness + accelerator) | 0.056 → 0.055 | -2% | 0.023 → 0.024 | +4% | overlap / overlap | 139 → 141 | 200 ×500 |

### Catalog

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E33 | GET /models (catalog list) | 0.163 → 0.109 | -33% | 0.128 → 0.077 | -40% | **faster** / **faster** | 139 → 141 | 200 ×500 |
| E34 | GET /models/{id} (catalog entry) | 0.078 → 0.081 | +3% | 0.045 → 0.045 | -1% | overlap / overlap | 139 → 141 | 200 ×500 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E35 | GET /models/{id}/status (acquisition status) | 0.093 → 0.090 | -3% | 0.056 → 0.058 | +3% | overlap / overlap | 139 → 141 | 200 ×500 |

### Observability

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E36 | GET /metrics (Prometheus render) | 0.082 → 0.079 | -5% | 0.047 → 0.047 | +0% | overlap / overlap | 139 → 141 | 200 ×500 |

### System

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E37 | GET /system (system info) | 0.161 → 0.101 | -37% | 0.125 → 0.071 | -43% | **faster** / **faster** | 139 → 141 | 200 ×500 |

### Docs

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E38 | GET /openapi.yaml (contract) | 0.058 → 0.062 | +6% | 0.023 → 0.024 | +5% | overlap / overlap | 139 → 141 | 200 ×200 |
| E39 | GET /docs (Scalar page) | 0.054 → 0.051 | -6% | 0.020 → 0.021 | +2% | overlap / overlap | 139 → 141 | 200 ×200 |
| E40 | GET /assets/scalar.js (static bundle) | 0.344 → 0.545 | +59% | 0.321 → 0.396 | +23% | overlap / overlap | 144 → 146 | 200 ×100 |

### Auth

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E41 | Auth reject: no bearer token (401) | 0.048 → 0.040 | -16% | 0.014 → 0.014 | -4% | overlap / overlap | 144 → 146 | 401 ×500 |
| E42 | Auth reject: bad HS256 signature (401) | 0.051 → 0.049 | -5% | 0.015 → 0.019 | +26% | overlap / overlap | 144 → 146 | 401 ×500 |

### Routing

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E43 | Unknown route (404 after auth) | 0.061 → 0.060 | -1% | 0.024 → 0.026 | +10% | overlap / overlap | 144 → 146 | 404 ×500 |
| E44 | Wrong method (405) | 0.060 → 0.057 | -5% | 0.023 → 0.025 | +8% | overlap / overlap | 144 → 146 | 405 ×500 |
| E45 | Not implemented route (501 /v1/chat/completions) | 0.063 → 0.073 | +16% | 0.030 → 0.036 | +20% | overlap / overlap | 144 → 146 | 501 ×500 |

### Transport limits

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E46 | Body over limit (413) | 2.56 → 3.52 | +37% | 3.09 → 3.63 | +18% | overlap / overlap | 178 → 186 | 413 ×10 |

### Validation

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E47 | Invalid image bytes (400 decode failure) | 0.083 → 0.085 | +2% | 0.045 → 0.049 | +10% | overlap / overlap | 179 → 187 | 400 ×200 |
| E48 | Task mismatch (409 detect on a classifier) | 0.075 → 0.083 | +11% | 0.038 → 0.044 | +14% | overlap / overlap | 179 → 187 | 409 ×200 |

### Rate limiting

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E49 | Rate limit reject (429, limit exhausted) | 0.079 → 0.092 | +16% | 0.022 → 0.021 | -2% | overlap / overlap | 88.6 → 87.9 | 429 ×100 |

### Classify

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E50 | POST /classify demo 32x32, 1 image | 0.092 → 0.099 | +8% | 0.061 → 0.068 | +10% | overlap / overlap | 183 → 191 | 200 ×200 |
| E51 | POST /classify demo 32x32, 8 images | 0.139 → 0.143 | +3% | 0.102 → 0.107 | +6% | overlap / overlap | 183 → 191 | 200 ×100 |
| E52 | POST /classify ResNet-18 224x224 JPEG, 1 image | 8.37 → 10.2 | +22% | 12.1 → 14.8 | +22% | overlap / overlap | 201 → 207 | 200 ×100 |
| E53 | POST /classify ResNet-18, 8 images in one request | 69.9 → 73.7 | +5% | 205 → 219 | +7% | overlap / overlap | 358 → 359 | 200 ×25 |
| E54 | POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy) | 20.4 → 21.7 | +6% | 26.0 → 26.5 | +2% | overlap / overlap | 350 → 299 | 200 ×25 |
| E55 | POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests) | 50.9 → 71.9 | +41% | 319 → 410 | +29% | overlap / overlap | 362 → 369 | 200 ×25 |
| E56 | POST /api/v1/classify alias (demo, 1 image) | 0.212 → 0.256 | +21% | 0.150 → 0.175 | +17% | overlap / overlap | 360 → 333 | 200 ×100 |

### Detect

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E57 | POST /detect demo 64x64 (forward + NMS) | 0.256 → 0.252 | -2% | 0.165 → 0.181 | +10% | overlap / overlap | 360 → 333 | 200 ×200 |

### Tensor

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E58 | POST /infer affine float32 [1,1024] JSON | 0.306 → 0.347 | +14% | 0.233 → 0.268 | +15% | overlap / overlap | 360 → 320 | 200 ×200 |
| E59 | POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB) | 4.58 → 6.01 | +31% | 4.62 → 5.89 | +28% | overlap / overlap | 360 → 320 | 200 ×25 |

### Speech-to-text

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E60 | POST /stt demo, 1 s 16 kHz WAV | 0.142 → 0.205 | +45% | 0.084 → 0.127 | +51% | overlap / overlap | 320 → 319 | 200 ×100 |
| E61 | POST /stt demo, 10 s 16 kHz WAV | 0.289 → 0.417 | +44% | 0.254 → 0.362 | +43% | overlap / overlap | 320 → 319 | 200 ×25 |
| E62 | POST /stt demo, 1 s 44.1 kHz WAV (resample path) | 0.171 → 0.222 | +30% | 0.121 → 0.152 | +26% | overlap / overlap | 320 → 319 | 200 ×100 |

### Text-to-speech

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E63 | POST /tts demo, PCM (audio/L16) | 0.170 → 0.224 | +32% | 0.124 → 0.162 | +31% | overlap / overlap | 320 → 319 | 200 ×100 |
| E64 | POST /tts demo, WAV container | 0.156 → 0.230 | +48% | 0.116 → 0.174 | +50% | overlap / overlap | 320 → 319 | 200 ×100 |
| E65 | POST /tts/stream demo (chunked) | 0.167 → 0.233 | +40% | 0.121 → 0.171 | +41% | overlap / overlap | 320 → 319 | 200 ×100 |

### Wire

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E66 | POST /classify demo, protobuf wire (1 image) | 0.118 → 0.180 | +53% | 0.083 → 0.128 | +54% | overlap / overlap | 320 → 319 | 200 ×200 |
| E67 | POST /classify ResNet-18, protobuf wire (1 image) | 14.1 → 11.0 | -22% | 20.0 → 15.6 | -22% | overlap / overlap | 320 → 319 | 200 ×100 |

### Batching

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E68 | POST /classify ResNet-18, 8 concurrent clients, dynamic batching on | 63.7 → 86.0 | +35% | 199 → 290 | +46% | overlap / overlap | 304 → 412 | 200 ×25 |

### WebSocket

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E70 | WS /ws/classify session: connect + config + ready + close | 2.01 → 1.89 | -6% | 0.308 → 0.254 | -18% | overlap / overlap | 268 → 319 | ready ×100 |
| E71 | WS /ws/classify: one 32x32 image message round trip | 0.137 → 0.112 | -18% | 0.069 → 0.055 | -20% | overlap / overlap | 268 → 319 | classification ×200 |
| E72 | WS /ws/detect: one 64x64 image message round trip | 0.152 → 0.125 | -17% | 0.074 → 0.062 | -16% | overlap / overlap | 268 → 319 | detections ×200 |
| E73 | WS /ws/audio: one 0.5 s WAV message round trip | 0.126 → 0.108 | -14% | 0.050 → 0.045 | -9% | overlap / overlap | 268 → 319 | transcript ×200 |
| E74 | WS ping -> pong | 0.042 → 0.039 | -7% | 0.013 → 0.013 | -0% | overlap / overlap | 268 → 319 | pong ×500 |

### Middleware

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E75 | CORS preflight (OPTIONS /classify with Origin) | 0.096 → 0.080 | -17% | 0.025 → 0.023 | -9% | overlap / overlap | 320 → 319 | 401 ×500 → **204 ×500** |

**Totals over 63 processes.** Wall: 4 faster, 5 slower, 54 overlap. CPU: 4 faster, 3 slower, 56 overlap.

**About the "slower" rows (E10, E12, E20, E22, E23: small-model load and unload).** Each has only 5 cycles per run. A dedicated recheck ran 8 runs per binary with 30 cycles each, in rotated order. It gave the same median load time for every binary: old 316 µs, a fresh copy of old 308 µs, new 310 µs. Both binaries fall into a slower mode under background load. These rows are host contention, not the change (`lifecycle-recheck.txt`).

**Open: overlap rows whose new medians are higher** (E30, E50, E52, E58, E59: +10% to +28%). The changes did not touch these paths, and no run separates them. A second interleaved batch on a quiet host would settle them; it has not been run.

## 3. Scaling with concurrent clients, old vs new

`oha` closed loop, 4 s per level. The old sweep ran right before the new one. **Every level on both sweeps had 2–8 cores of other work running** (Docker VM, Spotlight, `node`). Read the results as indicative only; ✓ marks a level that stayed under the 2-core validity limit.


**E30 GET /health/live**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 17,151 → 16,295 | -5% | 0.126 → 0.120 | 0.026 → 0.029 | +9% | 200 ×65237 |
| 2 | 30,086 → 26,649 | -11% | 0.107 → 0.106 | 0.025 → 0.029 | +17% | 200 ×106668 |
| 4 | 33,322 → 30,125 | -10% | 0.190 → 0.209 | 0.052 → 0.057 | +11% | 200 ×120603 |
| 8 | 45,695 → 43,779 | -4% | 0.277 → 0.278 | 0.070 → 0.081 | +14% | 200 ×175258 |
| 16 | 62,839 → 62,515 | -1% | 0.455 → 0.452 | 0.073 → 0.080 | +10% | 200 ×250285 |
| 32 | 71,099 → 66,202 | -7% | 0.814 → 0.832 | 0.073 → 0.079 | +8% | 200 ×264963 |
| 64 | 69,048 → 66,050 | -4% | 1.66 → 1.71 | 0.070 → 0.076 | +9% | 200 ×264353 |

**E33 GET /models (auth + catalog)**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 3,424 → 4,459 | +30% | 0.477 → 0.431 | 0.229 → 0.120 | -47% | 200 ×17850 |
| 2 | 4,735 → 11,333 | +139% | 0.662 → 0.267 | 0.207 → 0.086 | -59% | 200 ×45372 |
| 4 | 7,557 → 13,989 | +85% | 0.806 → 0.423 | 0.371 → 0.173 | -53% | 200 ×56007 |
| 8 | 6,132 → 16,060 | +162% | 2.07 → 0.880 | 0.319 → 0.188 | -41% | 200 ×64274 |
| 16 | 6,015 → 13,319 | +121% | 3.85 → 1.88 | 0.291 → 0.181 | -38% | 200 ×53321 |
| 32 | 5,591 → 13,382 | +139% | 8.27 → 3.26 | 0.299 → 0.150 | -50% | 200 ×53544 |
| 64 | 8,091 → 12,671 | +57% | 10.7 → 7.44 | 0.203 → 0.164 | -19% | 200 ×50684 |

**E50 POST /classify demo 32x32**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 12,144 → 6,438 | -47% | 0.103 → 0.294 | 0.061 → 0.117 | +93% | 200 ×25774 |
| 2 | 15,821 → 12,920 | -18% | 0.221 → 0.218 | 0.092 → 0.117 | +27% | 200 ×51715 |
| 4 | 20,829 → 15,606 | -25% | 0.290 → 0.347 | 0.136 → 0.183 | +34% | 200 ×62439 |
| 8 | 30,353 → 22,051 | -27% | 0.342 → 0.527 | 0.180 → 0.201 | +12% | 200 ×88229 |
| 16 | 39,005✓ → 30,440 | -22% | 0.673 → 0.963 | 0.181 → 0.194 | +7% | 200 ×121836 |
| 32 | 31,441 → 36,450 | +16% | 2.06 → 1.61 | 0.170 → 0.188 | +11% | 200 ×145872 |
| 64 | 32,021 → 33,933 | +6% | 3.67 → 3.49 | 0.173 → 0.189 | +9% | 200 ×135789 |

**E52 POST /classify ResNet-18 224x224**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 87.5 → 76.2 | -13% | 13.1 → 19.9 | 17.5 → 20.4 | +17% | 200 ×304 |
| 2 | 90.5 → 87.7 | -3% | 28.5 → 30.8 | 31.2 → 33.0 | +6% | 200 ×349 |
| 4 | 82.2 → 88.2 | +7% | 75.5 → 62.2 | 54.0 → 53.8 | -0% | 200 ×349 |
| 8 | 100 → 71.2 | -29% | 123 → 214 | 69.9 → 67.5 | -3% | 200 ×277 |
| 16 | 103 → 102 | -1% | 292 → 252 | 69.6 → 72.3 | +4% | 200 ×393 |
| 32 | 107 → 106 | -1% | 431 → 405 | 66.7 → 69.7 | +4% | 200 ×391 |
| 64 | 126✓ → 107 | -15% | 619 → 793 | 66.4 → 61.7 | -7% | 200 ×365 |

**E57 POST /detect demo 64x64**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 6,877 → 8,832 | +28% | 0.298 → 0.137 | 0.114 → 0.093 | -19% | 200 ×35347 |
| 2 | 9,348 → 10,885 | +16% | 0.374 → 0.287 | 0.151 → 0.138 | -8% | 200 ×43547 |
| 4 | 19,277 → 14,143 | -27% | 0.297 → 0.384 | 0.151 → 0.199 | +32% | 200 ×56609 |
| 8 | 24,693 → 22,666 | -8% | 0.404 → 0.528 | 0.206 → 0.214 | +4% | 200 ×90721 |
| 16 | 26,031 → 29,380 | +13% | 1.27 → 0.952 | 0.194 → 0.207 | +7% | 200 ×117597 |
| 32 | 30,409 → 19,989 | -34% | 2.14 → 3.69 | 0.190 → 0.193 | +2% | 200 ×80001 |
| 64 | 26,588 → 23,265 | -12% | 4.51 → 5.37 | 0.190 → 0.199 | +5% | 200 ×93106 |

**E58 POST /infer [1,1024]**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 4,871 → 1,825 | -63% | 0.338 → 1.05 | 0.182 → 0.384 | +110% | 200 ×7305 |
| 2 | 6,027 → 7,186 | +19% | 0.473 → 0.393 | 0.267 → 0.235 | -12% | 200 ×28765 |
| 4 | 9,766 → 10,669 | +9% | 0.578 → 0.477 | 0.307 → 0.296 | -4% | 200 ×42692 |
| 8 | 17,799 → 17,979 | +1% | 0.627 → 0.640 | 0.303 → 0.304 | +0% | 200 ×71962 |
| 16 | 11,370 → 24,867✓ | +119% | 4.19 → 1.04 | 0.292 → 0.297 | +2% | 200 ×99508 |
| 32 | 11,072 → 24,543✓ | +122% | 9.39 → 2.50 | 0.295 → 0.297 | +1% | 200 ×98244 |
| 64 | 19,015 → 22,723 | +19% | 5.59 → 5.21 | 0.294 → 0.299 | +2% | 200 ×90915 |

**E60 POST /stt demo 1 s**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 7,147 → 8,995 | +26% | 0.242 → 0.186 | 0.105 → 0.082 | -22% | 200 ×35987 |
| 2 | 11,806 → 14,286 | +21% | 0.276 → 0.183 | 0.118 → 0.101 | -14% | 200 ×57170 |
| 4 | 17,785 → 16,444 | -8% | 0.325 → 0.323 | 0.151 → 0.167 | +10% | 200 ×65799 |
| 8 | 27,130 → 24,662 | -9% | 0.401 → 0.475 | 0.180 → 0.186 | +3% | 200 ×98710 |
| 16 | 30,179 → 32,813 | +9% | 0.973 → 0.886 | 0.171 → 0.181 | +6% | 200 ×131294 |
| 32 | 30,253 → 37,402 | +24% | 2.18 → 1.57 | 0.164 → 0.174 | +6% | 200 ×149714 |
| 64 | 32,515 → 32,730 | +1% | 3.69 → 3.64 | 0.166 → 0.174 | +5% | 200 ×130935 |

**E63 POST /tts demo**

| Clients | req/s old → new | Δ | p95 ms old → new | CPU ms/request old → new | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| 1 | 5,555 → 4,557 | -18% | 0.249 → 0.372 | 0.182 → 0.215 | +18% | 200 ×18242 |
| 2 | 6,261 → 7,182 | +15% | 0.455 → 0.401 | 0.280 → 0.257 | -8% | 200 ×28738 |
| 4 | 10,993 → 11,963 | +9% | 0.502 → 0.426 | 0.322 → 0.315 | -2% | 200 ×47874 |
| 8 | 14,534 → 16,251 | +12% | 0.900 → 0.771 | 0.328 → 0.345 | +5% | 200 ×65016 |
| 16 | 19,654 → 17,627 | -10% | 1.46 → 1.72 | 0.321 → 0.323 | +1% | 200 ×70539 |
| 32 | 20,153 → 22,593 | +12% | 3.15 → 2.72 | 0.308 → 0.326 | +6% | 200 ×90440 |
| 64 | 21,677 → 20,743 | -4% | 5.49 → 6.16 | 0.311 → 0.325 | +4% | 200 ×82955 |

**What holds across all seven levels:** only `GET /models` (E33): 1.3–2.6× the throughput and roughly half the CPU per request at every level. Every other process moves in both directions from level to level.

## 4. Scaling with input size, old vs new

| Sweep | Step | Wall p50 old → new (ms) | Δ | CPU old → new (ms) | Δ CPU | Status new |
|---|---|---|---|---|---|---|
| Images per /classify request (ResNet-18, 224x224 JPEG) | 1 image | 8.54 → 11.7 | +38% | 11.9 → 17.6 | +47% | 200 ×60 |
| Images per /classify request (ResNet-18, 224x224 JPEG) | 2 images | 14.5 → 31.9 | +119% | 26.8 → 57.6 | +115% | 200 ×60 |
| Images per /classify request (ResNet-18, 224x224 JPEG) | 4 images | 28.5 → 40.1 | +40% | 82.9 → 129 | +55% | 200 ×15 |
| Images per /classify request (ResNet-18, 224x224 JPEG) | 8 images | 65.1 → 86.4 | +33% | 212 → 275 | +30% | 200 ×15 |
| Image resolution on /classify (ResNet-18, 1 JPEG) | 64x64 | 10.4 → 11.2 | +7% | 15.1 → 16.1 | +7% | 200 ×60 |
| Image resolution on /classify (ResNet-18, 1 JPEG) | 128x128 | 10.3 → 10.1 | -2% | 15.0 → 14.3 | -5% | 200 ×60 |
| Image resolution on /classify (ResNet-18, 1 JPEG) | 224x224 | 9.57 → 9.82 | +3% | 13.5 → 14.0 | +4% | 200 ×60 |
| Image resolution on /classify (ResNet-18, 1 JPEG) | 512x512 | 11.5 → 12.6 | +9% | 15.3 → 16.8 | +10% | 200 ×15 |
| Image resolution on /classify (ResNet-18, 1 JPEG) | 1024x1024 | 28.0 → 23.7 | -15% | 35.8 → 31.0 | -13% | 200 ×15 |
| Audio length on /stt (demo CTC, 16 kHz WAV) | 1 s | 0.267 → 0.444 | +66% | 0.164 → 0.254 | +54% | 200 ×60 |
| Audio length on /stt (demo CTC, 16 kHz WAV) | 5 s | 0.321 → 0.578 | +80% | 0.303 → 0.409 | +35% | 200 ×60 |
| Audio length on /stt (demo CTC, 16 kHz WAV) | 10 s | 0.507 → 0.786 | +55% | 0.457 → 0.576 | +26% | 200 ×60 |
| Audio length on /stt (demo CTC, 16 kHz WAV) | 30 s | 0.876 → 1.28 | +47% | 0.880 → 1.22 | +39% | 200 ×60 |
| Audio length on /stt (demo CTC, 16 kHz WAV) | 60 s | 1.33 → 1.62 | +21% | 1.41 → 1.92 | +36% | 200 ×60 |
| Tensor size on /infer (affine, JSON float32) | 1,024 values | 0.410 → 0.507 | +24% | 0.302 → 0.368 | +22% | 200 ×60 |
| Tensor size on /infer (affine, JSON float32) | 16,384 values | 2.02 → 2.38 | +18% | 1.85 → 2.20 | +19% | 200 ×60 |
| Tensor size on /infer (affine, JSON float32) | 65,536 values | 6.42 → 8.23 | +28% | 6.28 → 8.13 | +29% | 200 ×60 |
| Tensor size on /infer (affine, JSON float32) | 81,920 values | 6.84 → 8.73 | +28% | 6.84 → 8.52 | +25% | 200 ×60 |
| Text length on /tts (demo) | 11 chars | 0.159 → 0.185 | +17% | 0.107 → 0.131 | +23% | 200 ×60 |
| Text length on /tts (demo) | 47 chars | 0.214 → 0.276 | +29% | 0.163 → 0.214 | +31% | 200 ×60 |
| Text length on /tts (demo) | 191 chars | 0.477 → 0.586 | +23% | 0.470 → 0.593 | +26% | 200 ×60 |

**This sweep points to a slowdown that is not resolved.** On 18 of 21 steps the new binary is slower, mostly by 20–50% and up to +119% (2 ResNet-18 images). That covers /classify with several images, /stt, /infer and /tts, none of which the fixes changed on purpose. It is one run per binary, the new sweep ran at load 4.5–5.0 against 3.9 for the old one, and other work used 2–8 cores. So it is not proof, but it points the same way as the overlap rows in section 2. **No regression can be ruled out until a controlled rerun (interleaved, quiet host) settles it.**

## 5. Where the evidence is

| File | Contents |
|---|---|
| `README.md` | The verdict on each plan hypothesis (H1–H9), commits, mutation checks, gates, decisions needed |
| `proof-log.md` | The full chronological proof record |
| `interleaved.json` | All three old and three new values for every row and metric |
| `after/old-*`, `after/new-*`, `after/scaling-*` | The raw runs behind the tables in this report |
| `lifecycle-recheck.txt` | The small-model load/unload recheck |
| [`../2026-12-16-engine-process-eval/`](../2026-12-16-engine-process-eval/README.md) | The full per-process evaluation of the new binary, with workbook and charts |
