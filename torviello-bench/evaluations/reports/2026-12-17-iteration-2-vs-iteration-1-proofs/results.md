# Engine iteration 2 against iteration 1: old 89114de5, new a5dccea0

> **Warnings, read before any number below.**
>
> 1. **No row is separated.** In six interleaved runs per binary, all 126 rows overlap: none is marked faster, none
>    SLOWER. The tables and charts below therefore support **no old-versus-new claim for any standard row**. The two
>    gains in this iteration rest on two dedicated measurements (next section), not on these tables.
> 2. **44 metrics moved by more than 10% in their medians** (list: `moved-over-10pct.json`). All overlap, so all are
>    **not settled**. They go both ways: E33 CPU 0.72 and E37 CPU 0.73 lower, unload rows up to 1.36 higher.
> 3. **"No regression" is not claimed.** The first three-run batch showed 11 SLOWER rows; an eight-run recheck of those
>    rows found none separated. In the second batch E01 (process start) was SLOWER by 3%, below the 5% `T_REGRESS`;
>    its later recheck (six rounds, rebuilt binaries with the same source) did not separate, so E01 stays not settled. Scaling for this pair was not measured.
> 4. **E68 cannot be judged.** The instrument check separated two byte-identical binaries on that row (ratio 1.45).
> 5. Old is `89114de5` (the engine iteration 1 produced); new is `a5dccea0`. Charts 05–09 (scaling) are not produced.

## Weak points: old, new, result

| Weak point | Old (`89114de5`) | New (`a5dccea0`) | Result | Commits |
|---|---|---|---|---|
| W3: load hashing, CPU of a reload of an asset older than 2 s | 26.37 ms median over 8 runs | 5.17 ms | **−80.4%**; the frozen bar is −80% (`T_DCACHE`). All 8 new runs are below all 8 old runs; a byte-identical copy of the old binary is not separated from it (−0%). Dedicated measurement (`reload/`), not the E16 row | `e61f918e` |
| W3 on the E16 row | 28.5 ms wall, 28.8 ms CPU | 28.5 ms, 28.8 ms (ratios 0.93, 1.01) | **no change, overlap**: the harness loads a fresh copy within 2 s, where reuse is excluded by design. The first load of an asset in a process always hashes | — |
| W4: catalog, E33 CPU / E34 CPU in the same run | 1.53, 1.47, 1.55, 1.60, 1.62, 1.53 (median 1.54) | 1.30, 1.22, 1.23, 1.25, 1.31, 1.33 (median 1.28) | **met** (`T_CATALOG` 1.5): every new ratio is below every old ratio. The price: an out-of-band change to a catalog entry is seen up to 250 ms late | `e61f918e` |
| W4 on E33 alone (CPU per request) | 0.083 ms | 0.060 ms | median ratio 0.72, **overlap: not settled** on its own across six runs | — |
| R1: untouched paths slowed by iteration 1 | — | — | **not shown**: 11 first-batch SLOWER rows (E03, E36, E60, E62, E72–E74 and others) overlapped in the eight-run recheck, the copy as control | — |

## Notes

- Reuse needs the asset's length, mtime, inode and ctime unchanged and the file older than 2 s. After a one-byte
  in-place write, with or without the mtime restored, the next load re-hashes and answers 409 (F3, F4). Disabling the
  cache needs `TORCH_DIGEST_CACHE=false`; `=0` is rejected at start-up like every env boolean.
- Gates for `e61f918e`: fmt, clippy (default, `torchscript`, all features), 424 tests, line coverage 99.31%, bench
  pytest 26 passed. Lint fixes in `9b2c5d96` came after the benchmarked build and change no behaviour.

## Method

| | Old | New |
|---|---|---|
| Binary sha256 | `89114de5` | `a5dccea0` |
| Runs | 6 (`after/old-*`) | 6 (`after/new-*`) |
| Host load at each run's start | 5.3, 6.1, 6.5, 8.4, 7.9, 7.6 | 6.5, 7.2, 6.5, 8.4, 7.9, 6.3 |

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
| E01 | Process start: spawn to /health/live 200 | 115 → 116 | +2% | 82.9 → 80.6 | -3% | overlap / overlap | 88.5 → 88.5 | ok ×5 |
| E02 | Idle (no requests, 3 s window, no models loaded) | 3,000 → 3,000 | +0% | 0.000 → 0.000 | — | overlap / overlap | 88.5 → 88.5 | ok ×5 |
| E03 | Graceful shutdown: SIGTERM to process exit | 35.4 → 35.2 | -1% | 34.2 → 36.0 | +5% | overlap / overlap | 88.5 → 88.5 | ok ×5 |

### Model lifecycle

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E10 | Model load: engine-demo-torchscript | 0.525 → 0.490 | -7% | 1.90 → 1.55 | -18% | overlap / overlap | 92.5 → 93.5 | load 202 ×5 |
| E11 | Model load: engine-demo-affine | 0.434 → 0.429 | -1% | 0.363 → 0.328 | -10% | overlap / overlap | 92.6 → 93.6 | load 202 ×5 |
| E12 | Model load: engine-demo-detector | 0.394 → 0.389 | -1% | 0.328 → 0.339 | +3% | overlap / overlap | 92.6 → 93.6 | load 202 ×5 |
| E13 | Model load: engine-demo-stt | 0.377 → 0.418 | +11% | 0.319 → 0.347 | +9% | overlap / overlap | 92.6 → 93.6 | load 202 ×5 |
| E14 | Model load: engine-demo-tts | 0.436 → 0.454 | +4% | 0.389 → 0.374 | -4% | overlap / overlap | 92.7 → 93.7 | load 202 ×5 |
| E15 | Model load: engine-demo-tensor | 0.179 → 0.175 | -2% | 0.120 → 0.114 | -5% | overlap / overlap | 92.7 → 93.7 | load 202 ×5 |
| E16 | Model load: bench-resnet18 | 30.1 → 28.5 | -5% | 31.1 → 29.0 | -7% | overlap / overlap | 138 → 139 | load 202 ×5 |
| E20 | Model unload: engine-demo-torchscript | 0.152 → 0.153 | +1% | 0.063 → 0.061 | -4% | overlap / overlap | 92.5 → 93.5 | unload 202 ×5 |
| E21 | Model unload: engine-demo-affine | 0.132 → 0.144 | +9% | 0.050 → 0.061 | +22% | overlap / overlap | 92.6 → 93.6 | unload 202 ×5 |
| E22 | Model unload: engine-demo-detector | 0.132 → 0.154 | +16% | 0.044 → 0.060 | +36% | overlap / overlap | 92.6 → 93.6 | unload 202 ×5 |
| E23 | Model unload: engine-demo-stt | 0.128 → 0.143 | +12% | 0.044 → 0.054 | +22% | overlap / overlap | 92.6 → 93.6 | unload 202 ×5 |
| E24 | Model unload: engine-demo-tts | 0.126 → 0.143 | +13% | 0.045 → 0.051 | +12% | overlap / overlap | 92.7 → 93.7 | unload 202 ×5 |
| E25 | Model unload: engine-demo-tensor | 0.116 → 0.154 | +33% | 0.038 → 0.048 | +25% | overlap / overlap | 92.7 → 93.7 | unload 202 ×5 |
| E26 | Model unload: bench-resnet18 | 0.255 → 0.240 | -6% | 0.121 → 0.120 | -1% | overlap / overlap | 138 → 139 | unload 202 ×5 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E27 | Model download, local source: bench-resnet18 (44.6 MB copy + SHA-256 + activate) | 67.5 → 78.9 | +17% | 47.5 → 49.7 | +4% | overlap / overlap | 89.0 → 89.1 | 202 ready ×5 |

### Health

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E30 | GET /health/live (liveness) | 0.076 → 0.079 | +3% | 0.026 → 0.025 | -5% | overlap / overlap | 139 → 139 | 200 ×500 |
| E31 | GET /health (status) | 0.062 → 0.062 | +1% | 0.028 → 0.026 | -9% | overlap / overlap | 139 → 139 | 200 ×500 |
| E32 | GET /health/ready (readiness + accelerator) | 0.061 → 0.060 | -2% | 0.027 → 0.026 | -6% | overlap / overlap | 139 → 139 | 200 ×500 |

### Catalog

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E33 | GET /models (catalog list) | 0.121 → 0.096 | -21% | 0.083 → 0.060 | -28% | overlap / overlap | 139 → 139 | 200 ×500 |
| E34 | GET /models/{id} (catalog entry) | 0.097 → 0.084 | -13% | 0.055 → 0.047 | -14% | overlap / overlap | 139 → 139 | 200 ×500 |

### Acquisition

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E35 | GET /models/{id}/status (acquisition status) | 0.114 → 0.102 | -10% | 0.074 → 0.067 | -9% | overlap / overlap | 139 → 140 | 200 ×500 |

### Observability

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E36 | GET /metrics (Prometheus render) | 0.103 → 0.092 | -10% | 0.062 → 0.054 | -13% | overlap / overlap | 139 → 140 | 200 ×500 |

### System

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E37 | GET /system (system info) | 0.131 → 0.103 | -22% | 0.088 → 0.064 | -27% | overlap / overlap | 139 → 140 | 200 ×500 |

### Docs

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E38 | GET /openapi.yaml (contract) | 0.075 → 0.069 | -7% | 0.030 → 0.027 | -9% | overlap / overlap | 139 → 139 | 200 ×200 |
| E39 | GET /docs (Scalar page) | 0.061 → 0.057 | -7% | 0.025 → 0.023 | -8% | overlap / overlap | 139 → 139 | 200 ×200 |
| E40 | GET /assets/scalar.js (static bundle) | 0.473 → 0.395 | -16% | 0.457 → 0.366 | -20% | overlap / overlap | 143 → 144 | 200 ×100 |

### Auth

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E41 | Auth reject: no bearer token (401) | 0.058 → 0.053 | -9% | 0.019 → 0.017 | -12% | overlap / overlap | 143 → 141 | 401 ×500 |
| E42 | Auth reject: bad HS256 signature (401) | 0.062 → 0.056 | -10% | 0.021 → 0.018 | -15% | overlap / overlap | 143 → 141 | 401 ×500 |

### Routing

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E43 | Unknown route (404 after auth) | 0.075 → 0.068 | -10% | 0.031 → 0.027 | -13% | overlap / overlap | 143 → 141 | 404 ×500 |
| E44 | Wrong method (405) | 0.073 → 0.064 | -12% | 0.029 → 0.026 | -12% | overlap / overlap | 143 → 141 | 405 ×500 |
| E45 | Not implemented route (501 /v1/chat/completions) | 0.084 → 0.072 | -15% | 0.039 → 0.033 | -17% | overlap / overlap | 143 → 141 | 501 ×500 |

### Transport limits

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E46 | Body over limit (413) | 2.53 → 2.26 | -11% | 2.98 → 2.70 | -9% | overlap / overlap | 179 → 170 | 413 ×10 |

### Validation

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E47 | Invalid image bytes (400 decode failure) | 0.101 → 0.093 | -8% | 0.061 → 0.052 | -14% | overlap / overlap | 174 → 171 | 400 ×200 |
| E48 | Task mismatch (409 detect on a classifier) | 0.097 → 0.091 | -6% | 0.052 → 0.046 | -13% | overlap / overlap | 174 → 171 | 409 ×200 |

### Rate limiting

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E49 | Rate limit reject (429, limit exhausted) | 0.078 → 0.089 | +14% | 0.023 → 0.023 | +2% | overlap / overlap | 88.5 → 88.6 | 429 ×100 |

### Classify

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E50 | POST /classify demo 32x32, 1 image | 0.133 → 0.118 | -11% | 0.092 → 0.079 | -14% | overlap / overlap | 179 → 176 | 200 ×200 |
| E51 | POST /classify demo 32x32, 8 images | 0.187 → 0.162 | -13% | 0.141 → 0.124 | -12% | overlap / overlap | 179 → 176 | 200 ×100 |
| E52 | POST /classify ResNet-18 224x224 JPEG, 1 image | 10.3 → 8.81 | -14% | 14.9 → 12.4 | -17% | overlap / overlap | 195 → 191 | 200 ×100 |
| E53 | POST /classify ResNet-18, 8 images in one request | 90.2 → 67.6 | -25% | 287 → 219 | -24% | overlap / overlap | 344 → 342 | 200 ×25 |
| E54 | POST /classify ResNet-18, 1024x1024 JPEG (decode + resize heavy) | 23.9 → 22.6 | -5% | 28.6 → 27.3 | -5% | overlap / overlap | 322 → 325 | 200 ×25 |
| E55 | POST /classify ResNet-18, 8 concurrent clients (one op = 8 requests) | 68.9 → 71.7 | +4% | 446 → 437 | -2% | overlap / overlap | 440 → 441 | 200 ×25 |
| E56 | POST /api/v1/classify alias (demo, 1 image) | 0.227 → 0.248 | +9% | 0.142 → 0.158 | +11% | overlap / overlap | 330 → 326 | 200 ×100 |

### Detect

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E57 | POST /detect demo 64x64 (forward + NMS) | 0.225 → 0.223 | -1% | 0.152 → 0.153 | +1% | overlap / overlap | 330 → 326 | 200 ×200 |

### Tensor

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E58 | POST /infer affine float32 [1,1024] JSON | 0.290 → 0.286 | -1% | 0.232 → 0.224 | -3% | overlap / overlap | 330 → 327 | 200 ×200 |
| E59 | POST /infer affine float32 [1,3,128,128] JSON (49k values, 1 MB) | 5.98 → 6.26 | +5% | 6.01 → 6.21 | +3% | overlap / overlap | 330 → 327 | 200 ×25 |

### Speech-to-text

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E60 | POST /stt demo, 1 s 16 kHz WAV | 0.178 → 0.181 | +2% | 0.105 → 0.107 | +2% | overlap / overlap | 330 → 327 | 200 ×100 |
| E61 | POST /stt demo, 10 s 16 kHz WAV | 0.365 → 0.355 | -3% | 0.333 → 0.324 | -3% | overlap / overlap | 330 → 327 | 200 ×25 |
| E62 | POST /stt demo, 1 s 44.1 kHz WAV (resample path) | 0.208 → 0.206 | -1% | 0.140 → 0.141 | +1% | overlap / overlap | 330 → 327 | 200 ×100 |

### Text-to-speech

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E63 | POST /tts demo, PCM (audio/L16) | 0.193 → 0.199 | +3% | 0.141 → 0.153 | +9% | overlap / overlap | 330 → 327 | 200 ×100 |
| E64 | POST /tts demo, WAV container | 0.190 → 0.182 | -4% | 0.140 → 0.138 | -2% | overlap / overlap | 330 → 327 | 200 ×100 |
| E65 | POST /tts/stream demo (chunked) | 0.189 → 0.189 | -0% | 0.141 → 0.139 | -2% | overlap / overlap | 330 → 327 | 200 ×100 |

### Wire

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E66 | POST /classify demo, protobuf wire (1 image) | 0.142 → 0.142 | +0% | 0.092 → 0.096 | +4% | overlap / overlap | 330 → 327 | 200 ×200 |
| E67 | POST /classify ResNet-18, protobuf wire (1 image) | 10.9 → 11.0 | +1% | 16.2 → 15.8 | -2% | overlap / overlap | 330 → 327 | 200 ×100 |

### Batching

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E68 | POST /classify ResNet-18, 8 concurrent clients, dynamic batching on | 90.9 → 82.3 | -9% | 287 → 274 | -4% | overlap / overlap | 399 → 321 | 200 ×25 |

### WebSocket

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E70 | WS /ws/classify session: connect + config + ready + close | 1.99 → 1.90 | -5% | 0.276 → 0.252 | -9% | overlap / overlap | 321 → 321 | ready ×100 |
| E71 | WS /ws/classify: one 32x32 image message round trip | 0.132 → 0.120 | -9% | 0.068 → 0.064 | -6% | overlap / overlap | 321 → 290 | classification ×200 |
| E72 | WS /ws/detect: one 64x64 image message round trip | 0.153 → 0.143 | -6% | 0.078 → 0.071 | -9% | overlap / overlap | 321 → 290 | detections ×200 |
| E73 | WS /ws/audio: one 0.5 s WAV message round trip | 0.138 → 0.129 | -7% | 0.056 → 0.054 | -4% | overlap / overlap | 321 → 290 | transcript ×200 |
| E74 | WS ping -> pong | 0.049 → 0.045 | -9% | 0.017 → 0.015 | -13% | overlap / overlap | 321 → 290 | pong ×500 |

### Middleware

| ID | Process | Wall old → new (ms) | Δ wall | CPU old → new (ms) | Δ CPU | Outcome (wall / CPU) | RSS peak old → new (MiB) | Status old → new |
|---|---|---|---|---|---|---|---|---|
| E75 | CORS preflight (OPTIONS /classify with Origin) | 0.087 → 0.087 | -0% | 0.023 → 0.022 | -4% | overlap / overlap | 321 → 327 | 204 ×500 |

**Totals over 63 processes.** Wall: 0 faster, 0 slower, 63 overlap. CPU: 0 faster, 0 slower, 63 overlap.

## Evidence

| Path | Contents |
|---|---|
| `after/old-*`, `after/new-*` | The interleaved runs behind every table above |
