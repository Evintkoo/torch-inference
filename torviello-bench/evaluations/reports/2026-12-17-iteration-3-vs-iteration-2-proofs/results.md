# Iteration 3 against iteration 2: the marked comparison

> **Warnings, read before any number below.**
>
> 1. **Almost no row is separated in these tables.** In six interleaved runs per binary, 125 of 126 rows overlap, one
>    (E30 CPU, ratio 0.62) is marked faster, none SLOWER. Sequential runs on a shared Mac cannot separate effects of
>    5% to 15%: two byte-identical binaries moved 0.84 to 1.47 against each other in iteration 3's spike 1. The
>    claims for this change therefore rest on the **paired measurement** (next section), not on the tables below.
> 2. **77 metrics moved by more than 10% in their medians** (`moved-over-10pct.json`). All overlap here, so each is
>    **not settled** by this table.
> 3. **"No regression" is shown only for the request rows in the paired run** (nine rows, two blocks, none slower).
>    The lifecycle rows, E01 (start-up) and scaling were not rerun for this change (it does not touch them).
>    Charts 05 to 09 (scaling) are not produced.
> 4. Old is `a5dccea0` (iteration 2's engine), new is `fix1` (iteration 3's `450fb71e`). Both are rebuilt binaries
>    (same source as the iteration 2 originals, different bytes), measured against each other on the same day.

## Weak points: old, new, result

Paired measurement: both engines live at once, every request sent to both in random order, 2000 pairs per row per
block, two blocks; "faster" only if the 95% interval of the median paired ratio excludes 1 in both blocks. Checked
first: identical binaries differ by at most 0.5% (interval half-width at most 1.1%), and known slowdowns of 6% to 13%
are caught. Data: `../2026-12-17-engine-iteration-3-proofs/paired/`.

| Weak point | Old (`a5dccea0`) | New (fix 1) | Result | Commits |
|---|---|---|---|---|
| W11: the shared state was deep-copied (config and access rules) on every request | E30 `/health/live`, E31 `/health`, E41 401, E50 and E51 classify demo, E60 and E61 stt, E63 tts | the same rows | ratio new/old, both blocks: E30 **0.87**, E31 **0.87**, E41 **0.90 to 0.91**, E50 **0.92 to 0.94**, E51 **0.94 to 0.95**, E60 **0.92 to 0.93**, E61 **0.98**, E63 **0.93 to 0.94**: every interval excludes 1, **faster**; E52 (ResNet-18, model bound) 1.00 to 1.00, overlap | `450fb71e`, `8c37ef0c` |
| The six rows of iteration 3's question (E50, E51, E52, E60, E61, E63), base `89114de5` against iteration 2's final | — | — | **not slower**: every row within 0.5% (paired, `paired/verdict/`); the +72% / +102% once drawn on chart 04 came from one run each | — |
| W3, W4 (iteration 2) | — | — | unchanged by this iteration | — |
| W5, W6 | — | — | **blocked**: dependency approvals from the owner (turbojpeg, a JSON parser) | — |
| W8 to W10 | — | — | **out of scope**: tickets 0072, the lifecycle plan, 0061 | — |

## Notes

- The cost was found with a symbolised stack sample of E50 (`spikes/spike2.md`): up to 20% of on-CPU samples in cloning and
  dropping state. The sample overestimated: the measured gain is 2% to 13%, which is why only the paired run counts.
  Chart 04 now draws the median of all runs and colours a change only when separated.
- Gates for the fix: fmt, clippy (default, `torchscript`, all features), 331 tests, line coverage 99.31%.
- Per-process correlation ids (`Uuid::new_v4()`, about 4% of E50's CPU) and clock reads (about 5%) were below the plan's
  10% floor and are not changed.

## Method

| | Old | New |
|---|---|---|
| Binary sha256 | `4b48e40c` | `0031d30b` |
| Runs | 6 (`after/old-*`) | 6 (`after/new-*`) |
| Host load at each run's start | 4.1, 5.9, 6.1, 5.7, 4.9, 3.2 | 4.2, 3.9, 5.5, 6.2, 4.1, 3.3 |

Old and new ran alternately on the same host. Each value is the median of the runs. **faster** or **SLOWER** means every new run was beyond every old run; **overlap** means the runs overlap and no claim is made, whatever the medians say.

## Charts

Old is grey and dashed, new is blue and solid. Marks on each process: **faster** (green), **SLOWER** (red), overlap (grey). Each scaling panel says whether new is higher or lower at every level, or mixed. Regenerate with `python -m benchlib.process_eval.compare_charts <this folder>`.

![Change per process, new / old](media/10-change-per-process.png)

![Wall time per process, old vs new](media/01-wall-time-per-process.png)

![Engine CPU per process, old vs new](media/02-engine-cpu-per-process.png)

![Lifecycle wall and CPU, old vs new](media/03-lifecycle-wall-vs-cpu.png)

![Inference stage shares, old vs new](media/04-inference-stage-shares.png)

## Every process, old vs new

Wall = client round trip p50. CPU = engine CPU per operation. RSS peak and statuses from the first run of each binary.


### Lifecycle

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E01 | Process start: spawn to /health/live 200 | 110 → 111 | +1% | 78.9 → 86.5 | +10% | overlap / overlap | 88.5 → 87.8 | ok ×5 |
| E02 | Idle (no requests, 3 s window, no models loaded) | 3,000 → 3,000 | +0% | 0.000 → 0.000 | — | overlap / overlap | 88.5 → 87.6 | ok ×5 |
| E03 | Graceful shutdown: SIGTERM to process exit | 33.9 → 41.8 | +23% | 31.2 → 41.1 | +32% | overlap / overlap | 88.5 → 87.8 | ok ×5 |

### Model lifecycle

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E10 | Model load: engine-demo-torchscript | 0.541 → 0.442 | -18% | 1.88 → 1.38 | -26% | overlap / overlap | 93.0 → 92.7 | load 202 ×5 |
| E11 | Model load: engine-demo-affine | 0.409 → 0.345 | -15% | 0.354 → 0.262 | -26% | overlap / overlap | 93.0 → 92.8 | load 202 ×5 |
| E12 | Model load: engine-demo-detector | 0.406 → 0.333 | -18% | 0.324 → 0.247 | -24% | overlap / overlap | 93.0 → 92.8 | load 202 ×5 |
| E13 | Model load: engine-demo-stt | 0.399 → 0.370 | -7% | 0.333 → 0.275 | -17% | overlap / overlap | 93.1 → 92.8 | load 202 ×5 |
| E14 | Model load: engine-demo-tts | 0.499 → 0.439 | -12% | 0.421 → 0.357 | -15% | overlap / overlap | 93.1 → 92.8 | load 202 ×5 |
| E15 | Model load: engine-demo-tensor | 0.193 → 0.173 | -10% | 0.113 → 0.092 | -19% | overlap / overlap | 93.1 → 92.8 | load 202 ×5 |
| E16 | Model load: bench-resnet18 | 33.3 → 28.0 | -16% | 32.6 → 28.4 | -13% | overlap / overlap | 139 → 138 | load 202 ×5 |
| E20 | Model unload: engine-demo-torchscript | 0.172 → 0.156 | -9% | 0.068 → 0.047 | -30% | overlap / overlap | 93.0 → 92.7 | unload 202 ×5 |
| E21 | Model unload: engine-demo-affine | 0.160 → 0.134 | -16% | 0.050 → 0.034 | -32% | overlap / overlap | 93.0 → 92.8 | unload 202 ×5 |
| E22 | Model unload: engine-demo-detector | 0.146 → 0.116 | -21% | 0.053 → 0.030 | -43% | overlap / overlap | 93.0 → 92.8 | unload 202 ×5 |
| E23 | Model unload: engine-demo-stt | 0.155 → 0.128 | -18% | 0.051 → 0.033 | -34% | overlap / overlap | 93.1 → 92.8 | unload 202 ×5 |
| E24 | Model unload: engine-demo-tts | 0.156 → 0.125 | -20% | 0.051 → 0.039 | -23% | overlap / overlap | 93.1 → 92.8 | unload 202 ×5 |
| E25 | Model unload: engine-demo-tensor | 0.147 → 0.120 | -18% | 0.043 → 0.030 | -30% | overlap / overlap | 93.1 → 92.8 | unload 202 ×5 |
| E26 | Model unload: bench-resnet18 | 0.256 → 0.240 | -6% | 0.124 → 0.113 | -9% | overlap / overlap | 139 → 138 | unload 202 ×5 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E27 | Model download, local source: bench-resnet18 (44.6 MB copy + SHA-256 + activate) | 50.1 → 51.1 | +2% | 40.1 → 40.3 | +1% | overlap / overlap | 89.3 → 88.2 | 202 ready ×5 |

### Health

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E30 | GET /health/live (liveness) | 0.085 → 0.071 | -17% | 0.030 → 0.018 | -38% | overlap / **faster** | 139 → 138 | 200 ×500 |
| E31 | GET /health (status) | 0.067 → 0.051 | -24% | 0.030 → 0.017 | -43% | overlap / overlap | 139 → 138 | 200 ×500 |
| E32 | GET /health/ready (readiness + accelerator) | 0.068 → 0.053 | -22% | 0.029 → 0.018 | -39% | overlap / overlap | 139 → 138 | 200 ×500 |

### Catalog

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E33 | GET /models (catalog list) | 0.116 → 0.092 | -21% | 0.074 → 0.055 | -26% | overlap / overlap | 139 → 138 | 200 ×500 |
| E34 | GET /models/{id} (catalog entry) | 0.099 → 0.078 | -22% | 0.058 → 0.040 | -30% | overlap / overlap | 139 → 138 | 200 ×500 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E35 | GET /models/{id}/status (acquisition status) | 0.118 → 0.094 | -21% | 0.076 → 0.058 | -24% | overlap / overlap | 139 → 138 | 200 ×500 |

### Observability

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E36 | GET /metrics (Prometheus render) | 0.104 → 0.083 | -20% | 0.062 → 0.047 | -25% | overlap / overlap | 139 → 138 | 200 ×500 |

### System

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E37 | GET /system (system info) | 0.112 → 0.096 | -14% | 0.072 → 0.058 | -20% | overlap / overlap | 139 → 138 | 200 ×500 |

### Docs

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E38 | GET /openapi.yaml (contract) | 0.072 → 0.062 | -14% | 0.028 → 0.019 | -34% | overlap / overlap | 139 → 138 | 200 ×200 |
| E39 | GET /docs (Scalar page) | 0.062 → 0.049 | -21% | 0.024 → 0.015 | -39% | overlap / overlap | 139 → 138 | 200 ×200 |
| E40 | GET /assets/scalar.js (static bundle) | 0.405 → 0.399 | -1% | 0.375 → 0.366 | -2% | overlap / overlap | 144 → 143 | 200 ×100 |

### Auth

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E41 | Auth reject: no bearer token (401) | 0.059 → 0.048 | -18% | 0.019 → 0.014 | -29% | overlap / overlap | 144 → 143 | 401 ×500 |
| E42 | Auth reject: bad HS256 signature (401) | 0.059 → 0.054 | -8% | 0.020 → 0.015 | -22% | overlap / overlap | 144 → 143 | 401 ×500 |

### Routing

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E43 | Unknown route (404 after auth) | 0.069 → 0.058 | -17% | 0.029 → 0.019 | -33% | overlap / overlap | 144 → 143 | 404 ×500 |
| E44 | Wrong method (405) | 0.067 → 0.058 | -13% | 0.027 → 0.019 | -31% | overlap / overlap | 144 → 143 | 405 ×500 |
| E45 | Not implemented route (501 /v1/chat/completions) | 0.074 → 0.065 | -12% | 0.034 → 0.026 | -25% | overlap / overlap | 144 → 143 | 501 ×500 |

### Transport limits

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E46 | Body over limit (413) | 2.41 → 2.08 | -14% | 2.81 → 2.52 | -10% | overlap / overlap | 179 → 183 | 413 ×10 |

### Validation

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E47 | Invalid image bytes (400 decode failure) | 0.094 → 0.088 | -7% | 0.053 → 0.046 | -14% | overlap / overlap | 179 → 183 | 400 ×200 |
| E48 | Task mismatch (409 detect on a classifier) | 0.090 → 0.083 | -8% | 0.048 → 0.038 | -20% | overlap / overlap | 179 → 183 | 409 ×200 |

### Rate limiting

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E49 | Rate limit reject (429, limit exhausted) | 0.085 → 0.085 | +0% | 0.023 → 0.020 | -14% | overlap / overlap | 88.4 → 87.6 | 429 ×100 |

### Classify

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E50 | POST /classify demo 32x32, 1 image | 0.119 → 0.111 | -7% | 0.084 → 0.070 | -16% | overlap / overlap | 184 → 187 | 200 ×200 |
| E51 | POST /classify demo 32x32, 8 images | 0.167 → 0.155 | -7% | 0.126 → 0.117 | -7% | overlap / overlap | 184 → 187 | 200 ×100 |
| E52 | POST /classify ResNet-18 224x224 JPEG, 1 image | 8.69 → 10.2 | +17% | 12.7 → 14.4 | +14% | overlap / overlap | 199 → 203 | 200 ×100 |
| E53 | POST /classify ResNet-18, 8 images in one request | 73.3 → 80.8 | +10% | 243 → 262 | +8% | overlap / overlap | 355 → 354 | 200 ×25 |
| E54 | POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy) | 23.4 → 22.6 | -3% | 28.2 → 27.2 | -3% | overlap / overlap | 355 → 336 | 200 ×25 |
| E55 | POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests) | 69.2 → 67.0 | -3% | 488 → 478 | -2% | overlap / overlap | 390 → 379 | 200 ×25 |
| E56 | POST /api/v1/classify alias (demo, 1 image) | 0.234 → 0.214 | -8% | 0.139 → 0.126 | -10% | overlap / overlap | 363 → 317 | 200 ×100 |

### Detect

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E57 | POST /detect demo 64x64 (forward + NMS) | 0.218 → 0.190 | -13% | 0.148 → 0.125 | -16% | overlap / overlap | 363 → 317 | 200 ×200 |

### Tensor

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E58 | POST /infer affine float32 [1,1024] JSON | 0.290 → 0.252 | -13% | 0.233 → 0.199 | -15% | overlap / overlap | 363 → 317 | 200 ×200 |
| E59 | POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB) | 5.95 → 5.47 | -8% | 5.82 → 5.55 | -4% | overlap / overlap | 363 → 317 | 200 ×25 |

### Speech-to-text

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E60 | POST /stt demo, 1 s 16 kHz WAV | 0.172 → 0.157 | -9% | 0.097 → 0.082 | -15% | overlap / overlap | 363 → 317 | 200 ×100 |
| E61 | POST /stt demo, 10 s 16 kHz WAV | 0.333 → 0.309 | -7% | 0.304 → 0.278 | -8% | overlap / overlap | 363 → 317 | 200 ×25 |
| E62 | POST /stt demo, 1 s 44.1 kHz WAV (resample path) | 0.204 → 0.179 | -12% | 0.139 → 0.120 | -13% | overlap / overlap | 363 → 317 | 200 ×100 |

### Text-to-speech

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E63 | POST /tts demo, PCM (audio/L16) | 0.179 → 0.167 | -6% | 0.137 → 0.122 | -11% | overlap / overlap | 364 → 318 | 200 ×100 |
| E64 | POST /tts demo, WAV container | 0.179 → 0.165 | -8% | 0.139 → 0.121 | -13% | overlap / overlap | 364 → 318 | 200 ×100 |
| E65 | POST /tts/stream demo (chunked) | 0.184 → 0.172 | -7% | 0.136 → 0.121 | -11% | overlap / overlap | 364 → 318 | 200 ×100 |

### Wire

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E66 | POST /classify demo, protobuf wire (1 image) | 0.136 → 0.122 | -10% | 0.090 → 0.075 | -17% | overlap / overlap | 364 → 318 | 200 ×200 |
| E67 | POST /classify ResNet-18, protobuf wire (1 image) | 10.4 → 10.3 | -1% | 15.4 → 15.0 | -3% | overlap / overlap | 364 → 318 | 200 ×100 |

### Batching

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E68 | POST /classify ResNet-18, 8 concurrent clients, dynamic batching on | 72.3 → 78.3 | +8% | 250 → 273 | +9% | overlap / overlap | 359 → 316 | 200 ×25 |

### WebSocket

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E70 | WS /ws/classify session: connect + config + ready + close | 1.81 → 1.79 | -1% | 0.255 → 0.139 | -45% | overlap / overlap | 305 → 318 | ready ×100 |
| E71 | WS /ws/classify: one 32x32 image message round trip | 0.131 → 0.125 | -5% | 0.063 → 0.062 | -2% | overlap / overlap | 299 → 318 | classification ×200 |
| E72 | WS /ws/detect: one 64x64 image message round trip | 0.136 → 0.135 | -1% | 0.068 → 0.069 | +1% | overlap / overlap | 300 → 318 | detections ×200 |
| E73 | WS /ws/audio: one 0.5 s WAV message round trip | 0.126 → 0.124 | -2% | 0.051 → 0.050 | -2% | overlap / overlap | 300 → 318 | transcript ×200 |
| E74 | WS ping -> pong | 0.042 → 0.042 | -0% | 0.014 → 0.014 | -3% | overlap / overlap | 300 → 318 | pong ×500 |

### Middleware

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E75 | CORS preflight (OPTIONS /classify with Origin) | 0.095 → 0.088 | -8% | 0.023 → 0.018 | -23% | overlap / overlap | 305 → 318 | 204 ×500 |

**Totals over 63 processes.** Wall: 0 faster, 0 slower, 63 overlap. CPU: 1 faster, 0 slower, 62 overlap.

## Evidence

| Path | Contents |
|---|---|
| `after/old-*`, `after/new-*` | The interleaved runs behind every table above |
