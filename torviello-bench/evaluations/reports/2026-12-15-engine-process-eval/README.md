# Engine per-process evaluation — 2026-12-15

Ticket 0075. Every runtime process of the engine, and the wall time, engine CPU and resident
memory of each one that can be driven from outside. Local evidence on one host, one run; not a
release decision and not a competitive claim.

## Files

| File | Contents |
|---|---|
| `media/` | Nine charts, each as PNG (embedded in the workbook's **Charts** sheet) and SVG; rendered by `benchlib.process_eval.charts` from the JSON below |
| `scaling.json` | Raw concurrency and input-size scaling measurements |
| `engine-process-evaluation.xlsx` | **Summary** (method, host, binary, load), **Charts**, **Scaling - concurrency** and **Scaling - input size** (speedup, efficiency, ratios and exponent as formulas), **Inventory** (168 processes with source `path:line`, trigger, feature gate, the Eval row that measures it, and its measured cost pulled from Evaluation by formula), **Evaluation** (63 measured operations), **Stages** (engine-reported split of inference requests) |
| `engine-process-evaluation.md` | The same four tables as Markdown (generated from the same JSON) |
| `inventory.json` | The 168-process inventory with `eval_id` and `measurement` kind |
| `results.json` | Raw measurements and run metadata |
| `engine-phase-a.log` | Engine log of the main measurement run (info level) |

## Subject and conditions

- Binary: `target/release/torviello-engine`, sha256 `ec57b66a…9144c17`, built from `3ff20016` with
  `cargo build --release --locked --no-default-features --features torchscript -j 2` against libtorch 2.15.0
  (`torviello_engine.provision_libtorch`). No persistence, telemetry, onnx, freeze-shim, metal or vulkan.
- Host: Apple M4, 10 logical CPUs, 24 GiB, macOS 26.6. Load average 12.4–14.5 during the run: below the
  repository's 2×CPU limit but **not idle**, so wall times carry contention; CPU time and RSS are less affected.
- Harness: `torviello-bench/benchmarks/benchlib/process_eval` (method on the Summary sheet). Command:

```sh
cd torviello-bench/benchmarks
PYTHONPATH=.:contenders/_shared uv run --project contenders/_shared --with psutil --with websockets --with openpyxl \
  python -m benchlib.process_eval.run --binary ../../target/release/torviello-engine \
  --out ../evaluations/reports/2026-12-15-engine-process-eval -n 100 --warmup 10 --restarts 5 --load-cycles 5
python -m benchlib.process_eval.scaling --binary ../../target/release/torviello-engine \
  --out ../evaluations/reports/2026-12-15-engine-process-eval        # add --with matplotlib for the next step
python -m benchlib.process_eval.report ../evaluations/reports/2026-12-15-engine-process-eval <raw inventory json>
```

## Inventory coverage

| Measurement kind | Processes |
|---|---|
| Direct (an Eval row measures exactly this process) | 32 |
| Stage of an Eval row (cost inside that row) | 85 |
| Split out on the Stages sheet (engine debug log) | 19 |
| Not in this build (feature off) | 14 |
| Not measured (needs network, an OIDC issuer, or a config change) | 9 |
| Unwired (no runtime path calls it) | 9 |

Every source citation was re-checked by an independent pass: 167 matched, 1 pointed at the wrong
function (P164) and was corrected.

## Results (p50 wall; engine CPU per operation; RSS)

| Process | Wall p50 | Engine CPU / op | Memory |
|---|---|---|---|
| Process start → `/health/live` (E01) | 290 ms | 197 ms | 89 MiB at live |
| Idle, no models (E02) | — | 0.0 % of a core | 89 MiB |
| Graceful shutdown, SIGTERM → exit (E03) | 117 ms | 86 ms | — |
| Load ResNet-18, 44.6 MB (E16) | 231 ms | 223 ms | +45 MiB peak |
| Load a demo TorchScript model (E10–E14) | 1.4–1.7 ms | 1.2–4.8 ms | ≈0 |
| Unload any model (E20–E26) | 0.4–1.0 ms | 0.2–0.4 ms | — |
| Local download ResNet-18: copy + SHA-256 + activate (E27) | 217 ms | 201 ms | +0.6 MiB |
| Health, catalog, metrics, docs routes (E30–E39) | 0.15–0.59 ms | 0.06–0.42 ms | — |
| `/assets/scalar.js` (E40) | 2.1 ms | 1.5 ms | — |
| Auth reject / 404 / 405 / 501 / 429 (E41–E45, E49) | 0.10–0.24 ms | 0.03–0.10 ms | — |
| `/classify` demo 32×32, 1 image (E50) | 0.37 ms | 0.23 ms | — |
| `/classify` ResNet-18 224² JPEG, 1 image (E52) | 18.6 ms | 28.0 ms (1.4 cores) | — |
| `/classify` ResNet-18, 8 images in one request (E53) | 143 ms | 405 ms (2.7 cores) | +1.6 MiB |
| `/classify` ResNet-18, 1024² JPEG (E54) | 48 ms | 55 ms | — |
| 8 concurrent ResNet-18 clients, one wave (E55) | 202 ms | 489 ms | 428 MiB peak |
| Same wave, dynamic batching on (E68) | 100 ms | 327 ms | +25.5 MiB |
| `/detect` demo (E57) | 0.61 ms | 0.37 ms | — |
| `/infer` 1024 floats JSON (E58) / 49k floats, 1 MB JSON (E59) | 0.86 / 8.8 ms | 0.58 / 8.0 ms | — |
| `/stt` demo 1 s / 10 s / 1 s at 44.1 kHz (E60–E62) | 0.49 / 0.93 / 0.60 ms | 0.27 / 0.72 / 0.35 ms | — |
| `/tts`, WAV, stream (E63–E65) | 0.41–0.60 ms | 0.29–0.37 ms | — |
| WebSocket session setup (E70) | 1.9 ms | 0.28 ms | — |
| WebSocket message round trip, classify / detect / audio (E71–E73) | 0.14 / 0.27 / 0.16 ms | 0.08–0.14 ms | — |

Footprint with all seven models loaded: 229 MiB RSS, 43 threads.

Stages (separate debug-level run, `TORCH_PREPARE_SLOTS=4`): for ResNet-18 1 image, decode to tensor
0.45 ms and the work inside the permit (forward, softmax, top-k) 6.1 ms. For the 1024² JPEG,
decode and resize take 21.9 ms. For the 1 MB `/infer`, the forward is 2.2 ms of the 8.8 ms request,
so JSON decoding of the tensor dominates that route. Client wall for E52 was 6.9 ms in this run against
18.6 ms in the main run; the cause of that gap (host contention or the prepare-slot path) was not isolated.

## Performance review and plan

The weak points this evaluation exposes are ranked, checked against the source, and assigned an owner in
[`performance-review.md`](performance-review.md). The fixes are planned, test-first with falsifiable
hypotheses, in [`../../plans/2026-12-15-engine-weak-point-improvements.md`](../../plans/2026-12-15-engine-weak-point-improvements.md)
(ticket 0076).

## Charts

![Wall time per process](media/01-wall-time-per-process.png)

![Engine CPU per process](media/02-engine-cpu-per-process.png)

![Lifecycle wall vs CPU](media/03-lifecycle-wall-vs-cpu.png)

![Inference stage shares](media/04-inference-stage-shares.png)

![Throughput vs concurrent clients](media/05-scaling-throughput.png)

![p95 latency vs concurrent clients](media/06-scaling-latency-p95.png)

![Engine CPU vs concurrent clients](media/07-scaling-engine-cores.png)

![Engine memory vs concurrent clients](media/08-scaling-memory.png)

![Scaling with input size](media/09-scaling-input-size.png)

## Scaling

**Conditions: measured under heavy host contention.** The scaling run was started on request while the
host load average was 54–75 on 10 CPUs (other workloads), far above the repository's 2×CPU limit and
unlike the main run (12–14.5). Read throughput and speedup as lower bounds, not the engine's ceiling: the
engine never held more than 4.2 cores busy even with 64 clients queued, so it was starved of CPU, not
saturated by its own work. Engine CPU per request is the most robust column. RSS in this run is **not
reliable**: it fell to 27–50 MiB, below the 89 MiB idle footprint of the main run, which points to the OS
compressing or paging the process under memory pressure. Rerun on a quiet host before using the scaling
numbers for any decision.

Concurrency (`oha` closed loop, 1 s warmup + 4 s per level, engine queueing with a 2 s permit wait):

| Process | 1 client | Best | at clients | Speedup |
|---|---|---|---|---|
| GET /health/live (E30) | 2,775 req/s | 25,770 req/s | 32 | 9.3× |
| GET /models, auth + catalog (E33) | 709 | 3,624 | 8 | 5.1× |
| /classify demo 32×32 (E50) | 1,461 | 12,549 | 16 | 8.6× |
| /classify ResNet-18 224² (E52) | 21 | 65 | 32 | 3.0× |
| /detect demo (E57) | 1,254 | 14,506 | 64 | 11.6× |
| /infer 1,024 values (E58) | 953 | 4,526 | 32 | 4.7× |
| /stt demo 1 s (E60) | 729 | 12,873 | 64 | 17.6× |
| /tts demo (E63) | 1,289 | 5,481 | 8 | 4.3× |

Speedup above the client count at small C (for example 5.9× at 4 clients on E30) means the one-client
baseline is bound by the round trip on a contended host, not by engine work. Every level returned only
2xx except ResNet-18 at 64 clients, where 35 of 155 requests were non-2xx (p95 2.7 s; the 2 s permit
wait is the likely cause, not verified). `GET /models` and `/tts` peak at 8 clients and fall after,
while per-request CPU stays flat (0.42–0.52 ms and 0.31–0.46 ms), so the drop is contention, not extra
work per request.

Input size (one client; CPU exponent = log CPU ratio / log size ratio, 1 = linear):

| Sweep | Range | Engine CPU / request | Exponent |
|---|---|---|---|
| Images per /classify request, ResNet-18 | 1 → 8 images | 45.5 → 487.8 ms | 1.14 |
| Image resolution, ResNet-18 | 64² → 1024² | 46.1 → 69.5 ms | 0.07 |
| Audio length, /stt demo | 1 → 60 s | 0.31 → 3.62 ms | 0.60 |
| Tensor size, /infer JSON | 1,024 → 81,920 values | 0.48 → 12.6 ms | 0.75 |
| Text length, /tts demo | 11 → 191 chars | 0.38 → 1.71 ms | 0.53 |

Images per request scale linearly (each image is a forward). Resolution barely moves CPU because every
image is resized to the model's 224² input, so only the decode grows. A tensor above about 2 MB of JSON
is refused (finding 2), so that sweep stops at 81,920 values.

## Findings

1. **CORS preflight is rejected (defect).** `OPTIONS /classify` from the configured origin
   `https://console.torviello.local` returns 401 with no `Access-Control-*` headers, because the auth
   layer runs before the CORS layer. An authenticated `GET /models` from the same origin does return
   `access-control-allow-headers: authorization, …`. A browser on the console origin therefore cannot make
   any cross-origin call to a protected route. Reproduced on the HEAD binary (E75).
2. **Bodies over 2 MiB are refused below the configured cap (defect).** With
   `INFERENCE_MAX_BODY_BYTES` = 16 MiB, a 3.1 MB `/infer` JSON body gets 413 with the framework's plain-text
   message (not the error envelope), and a 3.1 MB PNG on `/classify` gets **400 invalid_input**. The axum
   extractors keep their 2 MiB default (no `DefaultBodyLimit` in the router). Reproduced on the HEAD binary.
3. **Nine processes have no runtime caller**: the resilience primitives (bulkhead, breaker, retry), the
   `timeout_ms` request timeout (only reported by `/system`), config reload and SIGHUP, TLS, request
   decompression, registry administration, and helpers in `security.rs` and `auth`. They cost nothing at
   runtime and protect nothing.
4. **Evaluation hygiene.** The previously built `target/release` binary dated from 2026-12-04 and predated
   the 12-09/12-10 engine changes; it was rebuilt. Running a libtorch-2.15 build against the torch 2.8
   libraries in the user Python crashed with SIGSEGV on model unload (an ABI mismatch, not an engine
   defect); the pinned libtorch must be used.

## Not measured

OIDC verification (needs an issuer and JWKS), https and Hugging Face acquisition (network), the SSE
progress stream, adaptive intra-op threads, persistence and telemetry (not compiled in), and the
metal, vulkan, onnx and freeze-shim paths. Stage rows share their parent row's cost: decode,
colour conversion and the two resize passes cannot be separated without instrumenting the engine.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
