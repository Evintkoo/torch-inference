# Engine per-process evaluation — 2026-12-16 (after the weak-point fixes)

Ticket 0076. This report repeats the [2026-12-15 evaluation](../2026-12-15-engine-process-eval/README.md) on the
engine built after the weak-point fixes. It covers the same 168-process inventory and the same 63 measured
operations, plus one more scaling sweep. A before/after section compares the new binary with the old one, run
alternately on the same host the same morning. This is local evidence from one host; it is not a release decision
and not a competitive claim.

**Do not compare this report's absolute numbers with the 2026-12-15 report.** That run was at host load 12–14.5;
this one is at 4–6. Almost every row is faster here, including rows no change touched. Every before/after claim
below comes from the interleaved old/new runs, not from a comparison of the two reports.

## Files

| File | Contents |
|---|---|
| `media/` | Nine charts, as PNG (embedded in the workbook's **Charts** sheet) and SVG, rendered by `benchlib.process_eval.charts` |
| `engine-process-evaluation.xlsx` | Same sheets as the 2026-12-15 workbook: **Summary**, **Charts**, **Inventory**, **Evaluation**, **Stages**, **Scaling - concurrency**, **Scaling - input size**. Formulas recalculated: 1,341 formulas, 0 errors |
| `engine-process-evaluation.md` | The same tables in Markdown, generated from the same JSON |
| `inventory.json` | The 168-process inventory. Eight rows are re-described for this build: P031, P032, P045, P046, P060, P066, P108, P139 |
| `results.json` | Raw measurements and run metadata for the presented run (`new-1`, see below) |
| `scaling.json` | Raw concurrency and input-size scaling for the new binary |
| `engine-phase-a.log` | Engine log of the presented run (info level) |
| `before-after-interleaved.json` | Old vs new for every row and metric: the three values each, the medians, the ratio and the outcome |

## Subject and conditions

**Binary.**

- sha256 `89114de5…eaf57c34b`, built at `20506286` with
  `cargo build --release --locked --no-default-features --features torchscript -j 2` against libtorch 2.15.0.
- Run from a byte-identical copy at `~/.cache/torviello/candidate/torviello-engine-89114de5`.
- The comparison baseline is `ec57b66a…9144c17`, built at `3ff20016`, the binary of the 2026-12-15 report.

**What changed in the engine.**

| Commit | Change |
|---|---|
| 21983166, 0f44af2f | The configured body limit now applies to every POST body extractor; CORS preflight is answered before auth |
| 08b8ca38 | Validated manifests are served from a cache keyed on file stamps |
| 6380791c | Per-step timing for image decode/resize and for `/infer`; one input finiteness scan on `/infer` instead of two |
| 20506286 | Model assets are hashed with hardware SHA-256 (sha2 0.11) |

**Host.**

- Apple M4, 10 logical CPUs, 24 GiB, macOS 26.6.2, on AC power.
- Load average 4.0 at the start and 5.9 at the end of the presented run.
- The host gate (load1 ≤ 20 and CPU busy ≤ 60%) passed for 120 s straight before every run.
- Other processes still used 2–7 cores during the scaling sweep (see Scaling).

**Runs.**

- Six full evaluations alternated old and new: old-1, new-1, old-2, new-2, old-3, new-3. They ran between 03:36 and
  03:53.
- The tables, workbook and charts present **new-1**. It is the most typical of the three new runs: the median, over
  all rows and both metrics, of its distance from the three-run median is 0.
- The other runs and the old runs are in `../2026-12-15-weak-point-proofs/after/`.

**Commands.**

```sh
cd torviello-bench/benchmarks
PYTHONPATH=.:contenders/_shared uv run --project contenders/_shared --with psutil --with websockets --with openpyxl --with matplotlib \
  python -m benchlib.process_eval.run --binary <binary> --out <dir> --build "<cargo command>"
python -m benchlib.process_eval.scaling --binary <binary> --out <dir>
python -m benchlib.process_eval.report ../evaluations/reports/2026-12-16-engine-process-eval <raw inventory json>
python -m benchlib.process_eval.compare interleaved <out.json> --old <old-1> <old-2> <old-3> --new <new-1> <new-2> <new-3>
```

## Before and after (interleaved old vs new, 3 runs each)

A row is **faster** or **slower** only when every one of the three new runs is beyond every one of the three old
runs. Otherwise it is **overlap**, and no claim is made. Values are the medians of the three runs.

| Process | Wall p50, old → new | Engine CPU per op, old → new | Outcome (wall / CPU) |
|---|---|---|---|
| Model load: ResNet-18, 44.6 MB (E16) | 94.5 → 34.1 ms | 92.8 → 33.2 ms (−64%) | faster / faster |
| Local download of ResNet-18: copy, SHA-256, activate (E27) | 130.0 → 49.2 ms | 120.3 → 40.7 ms (−66%) | faster / faster |
| `GET /models` (catalog list) (E33) | 0.163 → 0.109 ms | 0.128 → 0.077 ms (−40%) | faster / faster |
| `GET /system` (E37) | 0.161 → 0.101 ms | 0.125 → 0.071 ms (−43%) | faster / faster |
| CORS preflight (E75) | **401 ×500 → 204 ×500** | 0.025 → 0.023 ms | overlap / overlap (status fixed) |
| `GET /models/{id}` (E34) | 0.078 → 0.081 ms | 0.045 → 0.045 ms | overlap / overlap |
| Process start → live (E01) | 114.1 → 115.0 ms | 86.4 → 85.6 ms | overlap / overlap |
| `GET /health/live` (E30) | 0.077 → 0.081 ms | 0.026 → 0.030 ms | overlap / overlap |
| `/classify` demo 32×32 (E50) | 0.092 → 0.099 ms | 0.061 → 0.068 ms | overlap / overlap |
| `/classify` ResNet-18 224² (E52) | 8.37 → 10.2 ms | 12.1 → 14.8 ms | overlap / overlap |
| `/classify` ResNet-18 1024² JPEG (E54) | 20.4 → 21.7 ms | 26.0 → 26.5 ms | overlap / overlap |
| `/infer` 1,024 floats (E58) | 0.306 → 0.347 ms | 0.233 → 0.268 ms | overlap / overlap |
| `/infer` 49k floats, 1 MB JSON (E59) | 4.58 → 6.01 ms | 4.62 → 5.89 ms | overlap / overlap |
| Model load / unload, small demo models (E10, E12, E20, E22, E23) | e.g. E22 unload 0.140 → 0.381 ms | e.g. E22 0.054 → 0.153 ms | slower in this batch; **host contention, see below** |

**Across all 63 rows:**

- **Wall:** 4 faster, 5 slower, 54 overlap.
- **CPU:** 4 faster, 3 slower, 56 overlap.

**Fixed defects (2026-12-15 findings 1 and 2).**

- **CORS preflight.** A preflight from the configured origin now gets 204 with CORS headers, and no handler runs.
- **Body limit.** A 3.1 MB JSON `/infer` body and a 3.1 MB multipart image are accepted under a 16 MiB limit.
  Contract tests T-BODY-01 and T-BODY-02 cover this. The scaling sweep still stops `/infer` at 81,920 values so the
  old binary can run the same sweep.
- Bodies over the limit still get the 413 JSON error envelope (E46: 413 ×10).

**The small-model load/unload "slowdown" is host contention, not the change.** Each of those rows has only 5 load
cycles. A dedicated recheck (`../2026-12-15-weak-point-proofs/lifecycle-recheck.txt`) ran 30 cycles per run, 8 runs
per binary, in rotated order, at load 3.6. It gave the same median load time for:

| Binary | Median load |
|---|---|
| old | 316 µs |
| a fresh copy of old | 308 µs |
| an intermediate build | 306 µs |
| new | 310 µs |

Health-check and unload times agreed as well. Under background load, both binaries sometimes fall into a slow mode
of about 0.55 ms per load; in that mode CPU per operation rises along with wall time.

**Open question: overlapping rows whose new medians are higher.** Several rows that no change touched overlap
between the binaries, yet their new medians are 10–28% higher: E30, E50, E52, E58 and E59. No run separates them, so
this is neither a regression nor nothing. A second interleaved batch of 3 + 3 runs would settle it, and was not run
for this report. Q3 timing of `/infer` on the new binary (parse 32 µs, forward 7 µs, encode 16 µs for E58) shows no
added step.

## Results (p50 wall; engine CPU per operation; RSS), presented run new-1

| Process | Wall p50 | Engine CPU / op | Memory |
|---|---|---|---|
| Process start → `/health/live` (E01) | 113 ms | 86 ms | 89 MiB at live |
| Idle, no models (E02) | — | 0.0 % of a core | 89 MiB |
| Graceful shutdown, SIGTERM → exit (E03) | 37 ms | 33 ms | — |
| Load ResNet-18, 44.6 MB (E16) | 34.1 ms | 33.2 ms | +45.5 MiB peak |
| Load a demo TorchScript model (E10–E15) | 0.66–1.9 ms | 0.30–2.7 ms | ≈0 |
| Unload any model (E20–E26) | 0.34–0.46 ms | 0.14–0.23 ms | — |
| Local download of ResNet-18: copy, SHA-256, activate (E27) | 49 ms | 41 ms | +0.4 MiB |
| Health, catalog, metrics, docs routes (E30–E39) | 0.053–0.109 ms | 0.023–0.076 ms | — |
| `/assets/scalar.js` (E40) | 0.55 ms | 0.48 ms | — |
| Auth reject / 404 / 405 / 501 / 429 (E41–E45, E49) | 0.069–0.119 ms | 0.021–0.045 ms | — |
| CORS preflight, now 204 (E75) | 0.080 ms | 0.023 ms | — |
| `/classify` demo 32×32, 1 image (E50) | 0.099 ms | 0.068 ms | — |
| `/classify` ResNet-18 224² JPEG, 1 image (E52) | 12.3 ms | 17.1 ms (1.4 cores) | — |
| `/classify` ResNet-18, 8 images in one request (E53) | 74 ms | 219 ms (3.0 cores) | +0.3 MiB |
| `/classify` ResNet-18, 1024² JPEG (E54) | 21.7 ms | 26.5 ms | — |
| 8 concurrent ResNet-18 clients, one wave (E55) | 72 ms | 384 ms (5.0 cores) | 370 MiB peak |
| Same wave, dynamic batching on (E68) | 86 ms | 290 ms | +95.9 MiB |
| `/detect` demo (E57) | 0.41 ms | 0.27 ms | — |
| `/infer` 1,024 floats JSON (E58) / 49k floats, 1 MB JSON (E59) | 0.58 / 6.0 ms | 0.41 / 5.9 ms | — |
| `/stt` demo 1 s / 10 s / 1 s at 44.1 kHz (E60–E62) | 0.25 / 0.51 / 0.24 ms | 0.16 / 0.45 / 0.16 ms | — |
| `/tts`, WAV, stream (E63–E65) | 0.27–0.30 ms | 0.19–0.20 ms | — |
| WebSocket session setup (E70) | 1.9 ms | 0.25 ms | — |
| WebSocket message round trip, classify / detect / audio (E71–E73) | 0.11 / 0.13 / 0.11 ms | 0.045–0.062 ms | — |

With all seven models loaded the engine uses 319 MiB RSS and 43 threads.

**Stages** (a separate debug-level run with `TORCH_PREPARE_SLOTS=4`; the full table is on the **Stages** sheet):

- **ResNet-18, 1 image:** decode to tensor takes 0.64 ms and the work inside the permit takes 9.7 ms.
- **1024² JPEG:** decode and resize take 13.3 ms.
- **1 MB `/infer`:** parse plus forward is 2.3 ms and response encoding 1.2 ms of the 4.1 ms request.
- **Spike Q2:** decode is 84–90% of prepare time at 224², 512² and 1024².
- **Spike Q3:** for E59, JSON parsing is 1.77 ms and encoding 0.99 ms, against a forward of 55 µs.

Both spikes are recorded in `../2026-12-15-weak-point-proofs/proof-log.md`.

## Scaling

**Conditions.** The sweep started at load 4.7 with 35% of the CPU busy. The harness now records other processes' CPU
per level: system busy CPU minus the engine and the load generator. Other work used 2–7 cores during the sweep,
mainly the Docker VM, `fseventsd`, `kernel_task`, VS Code and a `node` process. Only 2 of 56 levels stayed under the
2-core validity limit: E58 at 16 and 32 clients. The charts draw invalid levels hollow, and the workbook leaves their
speedup blank. Read throughput as a lower bound.

A calibration with known busy processes confirmed that the instrument tracks real load (proof log).

Concurrency (`oha` closed loop, 1 s warmup + 4 s per level):

| Process | 1 client | Best | at clients | Best / 1 client | Valid levels |
|---|---|---|---|---|---|
| GET /health/live (E30) | 16,295 req/s | 66,202 req/s | 32 | 4.1× | 0 / 7 |
| GET /models, auth + catalog (E33) | 4,459 | 16,060 | 8 | 3.6× | 0 / 7 |
| /classify demo 32×32 (E50) | 6,438 | 36,450 | 32 | 5.7× | 0 / 7 |
| /classify ResNet-18 224² (E52) | 76 | 107 | 64 | 1.4× | 0 / 7 |
| /detect demo (E57) | 8,832 | 29,380 | 16 | 3.3× | 0 / 7 |
| /infer 1,024 values (E58) | 1,825 | 24,867 | 16 | 13.6× | 2 / 7 |
| /stt demo 1 s (E60) | 8,995 | 37,402 | 32 | 4.2× | 0 / 7 |
| /tts demo (E63) | 4,557 | 22,593 | 32 | 5.0× | 0 / 7 |

Every level returned only 2xx; status histograms are on the sheet.

The old binary was swept right before this one, under the same kind of background load
(`../2026-12-15-weak-point-proofs/after/scaling-old/`). Only one difference holds at all seven concurrency levels:
`GET /models` (E33) has 1.3–2.6× the throughput, and its CPU per request is roughly halved. Every other row moves in
both directions across levels.

The E58 one-client figure (1,825 req/s) is an outlier: 7.8 foreign cores were busy at that level.

Input size (one client; CPU exponent = log CPU ratio / log size ratio, 1 = linear):

| Sweep | Range | Engine CPU / request | Exponent at the last step |
|---|---|---|---|
| Images per /classify request, ResNet-18 | 1 → 8 images | 17.6 → 275 ms | 1.32 |
| Image resolution, ResNet-18 | 64² → 1024² | 16.1 → 31.0 ms | 0.12 |
| Audio length, /stt demo | 1 → 60 s | 0.25 → 1.92 ms | 0.49 |
| Tensor size, /infer JSON | 1,024 → 81,920 values | 0.37 → 8.5 ms | 0.72 |
| Text length, /tts demo | 11 → 191 chars | 0.13 → 0.59 ms | 0.53 |

## Targets from the 2026-12-15 performance review

| Weak point | Target | Outcome |
|---|---|---|
| W1 body limit | bodies up to the configured limit accepted on every route; 413 with the JSON envelope beyond it | **met**: contract tests T-BODY-01/02/03; E46 is 413 ×10 |
| W2 preflight | 204 with CORS headers; no handler runs | **met**: E75 is 204 ×500; T-CORS-01..04 pass |
| W3 hashing | ≥ 3× faster with digests identical to `shasum`; E16 CPU drops by at least 0.8 × the hash share | **partly met**: 3.2× faster with identical digests; E16 CPU −61% to −64% against the frozen bar of −76% |
| W4 catalog | `GET /models` CPU ≤ 1.5× `GET /models/{id}`; no file read while nothing changed | **partly met**: −40% CPU and no read on a cache hit (T-CACHE-01), but still 1.6–1.7× E34. The two `stat` calls per model that keep the cache fresh are 38% of the remaining samples |
| W5 decode | E54 decode ≤ 0.5× behind a flag, top-1 within bound | **blocked**: decode is 84–90% of prepare; the fix needs turbojpeg (a C dependency not approved) and an image corpus that was not supplied |
| W6 JSON tensors | E59 CPU ≤ 0.8× | **not met**: 82% of the handler is `serde_json` number parse and format; no faster parser within the approved dependencies |
| W7 small requests | E50 CPU ≤ 0.8× | **not met**: no frame outside the forward exceeds 10% (Q4 profile) |
| All | no row regresses beyond its A/A noise band | see Before and after: no row is a separated regression after the lifecycle recheck; the higher medians on overlapping rows are an open question |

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

## Not measured

The same gaps as the 2026-12-15 report remain unmeasured:

- OIDC verification, which needs an issuer and JWKS.
- https and Hugging Face acquisition, which need the network.
- The SSE progress stream.
- Adaptive intra-op threads.
- Persistence and telemetry, which are not compiled into this build.
- The metal, vulkan, onnx and freeze-shim paths.

The full proof record for the fixes is in [`../2026-12-15-weak-point-proofs/proof-log.md`](../2026-12-15-weak-point-proofs/proof-log.md):

- the A/A baseline
- the fault injections and mutation checks
- the spikes Q1–Q4
- the hardware SHA-256 measurement
- the debugging records
- the gates

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
