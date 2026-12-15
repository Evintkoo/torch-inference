# Engine performance review (2026-12-15)

This review is based on the per-process evaluation in this directory (`results.json`, `scaling.json`) and a
reading of the engine source at commit 3ff20016. Every code claim below was checked by an independent
read-only reviewer that tried to refute it. All nine claims held, three of them with corrections, which are
included here. The improvement plan is
[`../../plans/2026-12-15-engine-weak-point-improvements.md`](../../plans/2026-12-15-engine-weak-point-improvements.md).

How to read the numbers:

- **The main run is trustworthy.** It ran at host load 12.4 to 14.5 on 10 CPUs.
- **The scaling run is not.** It ran at load 54 to 75, so its throughput figures are lower bounds and its
  RSS figures are unreliable. Where a weak point rests on scaling data, it says so.
- **"Engine CPU" means CPU time spent by the engine process.** It is the sum of user and system time,
  divided by the number of operations.

## Verdict

The engine is fast where the model's forward pass is the work. It loses most where fixed work surrounds a
small forward pass, and in a few places it reads or hashes bytes it does not need to. Two of the weak points
are correctness defects that also cap performance. Ranked by impact and by how certain we are:

| # | Weak point | Evidence | Cause (verified in code) | Owner |
|---|---|---|---|---|
| W1 | The body limit is stuck at 2 MiB | `/infer` with 3.1 MB returns a plain-text 413; a 3.1 MB PNG on `/classify` returns 400. Both fail even with `INFERENCE_MAX_BODY_BYTES` = 16 MiB | No `DefaultBodyLimit` anywhere in `src`. axum's 2 MiB default (`axum-core-0.5.6/src/ext_traits/request.rs:316-327`) caps the `Bytes` extractor (`/infer`, JSON and protobuf) and `Multipart` (`/classify`, `/detect`, `/stt`). Protobuf requests on classify, detect and stt are unaffected because they go through `wire::body` | this plan |
| W2 | CORS preflight is refused | `OPTIONS /classify` with an `Origin` header returns 401 with no CORS headers (E75, 500 out of 500) | `authorize_request` is layered outside `apply_cors` (`src/api/mod.rs:175-187`), and there is no OPTIONS exemption (`mod.rs:444-464`). Production forces auth on (`config.rs:163-169`). The contract test at `tests/contract/test_transport_limits.rs:150` runs with auth off, so it never sees this | this plan |
| W3 | Model load and download spend about 200 ms of CPU on a 44.6 MB file | E16 ResNet-18 load: 231 ms wall, 223 ms CPU. E27 local download: 217 ms wall, 201 ms CPU | `digest_file` hashes the whole asset on every load (`runtime.rs:320`) and again at commit (`asset.rs:157`), so a download followed by a load hashes it twice. sha2 0.10.9 without its `asm` feature runs the **software** SHA-256 on aarch64 (`sha2-0.10.9/src/sha256.rs:19`). sha2 0.11 detects the ARMv8 SHA2 instructions at runtime by default and is already in `Cargo.lock`. How much of the 223 ms is hashing is **not measured yet** (plan spike Q1) | this plan |
| W4 | `GET /models` costs 6x the CPU of a liveness probe | E33: 0.38 ms CPU per request, against 0.13 ms for E34 (one entry) and 0.062 ms for E30. In the contended scaling run it plateaued at 8 clients (3,624 req/s) while per-request CPU stayed flat | For every registered model on every request, `summary` calls `is_ready`, which calls `manifest` (`asset.rs:85-99`). That does a synchronous `fs::read_to_string`, a `serde_json` parse and an `fs::symlink_metadata` on the async worker thread, with no cache and no `spawn_blocking`. `/system` does the same. `/health` and `/health/ready` do it only while no model is loaded, and stop at the first ready one | this plan |
| W5 | Large images spend 39% of the request in decode | E54 (1024x1024 JPEG): decode and preprocess take 21.9 ms of a 56.8 ms p50. In the resolution sweep, engine CPU went from 46 ms (64x64) to 70 ms (1024x1024) while the forward pass stayed the same | `decode_image` (`classify/mod.rs:258-270`) decodes at full resolution. The resize is a scalar Triangle port that must stay bit-identical to `image::imageops::resize` (`preprocess.rs:7-12`). Neither zune-jpeg 0.5.15 nor image 0.25.10 offers a DCT-scaled decode. Whether decode or resize dominates is **not measured yet** (plan spike Q2) | this plan |
| W6 | A JSON tensor request is dominated by JSON work and fixed hops, not the model | E59 (49,152 values, 7.8 ms p50): 4.5 ms from admission to the last step (parse **plus** the forward, in two blocking hops) and 2.2 ms in that last step, which on `/infer` is only the response encoding to JSON. E58 (1,024 values): 363 µs and 61 µs. CPU grows as size^0.75. *Corrected 2026-12-15: an earlier version of this row read the 4.5 ms as time before the forward; the forward is inside it* | `/infer` makes three `spawn_blocking` hops (parse, forward, encode; `tensor/mod.rs`). `serde_json` builds a `Vec<f32>` (`tensor/mod.rs:33-37`). `all_finite` scans the input twice, in `validate` (`tensor/mod.rs:56`) and in `TorchScriptModel::infer` (`torchscript.rs:231`). `Tensor::from_slice` copies it (`torchscript.rs:263-271`). The split between parse, forward and the hops is **not measured yet** (plan spike Q3) | raw-bytes field: plan 2026-12-10 throughput (ticket 0072, Task 7). JSON path: this plan |
| W7 | Small requests are mostly overhead outside the stages the engine logs | E50 demo classify: 0.37 ms p50 with a 16 µs forward. Time outside the logged stages is 63-87% of wall on every demo route. Per-request CPU is 0.23-0.58 ms, against 0.062 ms for liveness | Unprofiled. Candidates are JWT verify, multipart parsing, envelope serialization, metrics, and the `spawn_blocking` hop (plan spike Q4) | this plan |
| W8 | Several images or clients per ResNet-18 forward cost 1.8-2.2x more CPU per image | Per image: 28 ms alone (E52), 51 ms in an 8-image request (E53), 61 ms with 8 concurrent clients (E55), and 41 ms with batching on (E68, which also halves wall time). The engine never kept more than 4.2 of 10 cores busy at 64 clients (contended run) | Permits default to `available_parallelism` (10), and intra-op threads default to libtorch's own default, which oversubscribes. Batching is off by default | plan 2026-12-10 throughput (ticket 0072: batching per model, adaptive threads, OMP policy). Hand-off H-1 below |
| W9 | By default the engine refuses overload instead of queuing it | With the default `inference_queue_wait_ms` = 0, a request that finds all 10 permits busy is shed at once with 429 (`pool.rs:164-170`), and `max_queue_depth` (32) never takes effect. With a 2 s wait, 35 of 155 ResNet-18 requests at 64 clients still failed (status codes not recorded) | Default policy | plan 2026-12-10 model lifecycle and admission (per-model lanes). This plan records the status codes |
| W10 | Memory stays high after a burst | RSS rose from 191 to 335 MiB for one 8-image ResNet-18 request (E53) and to 428 MiB with 8 clients (E55). It was 302 MiB a few rows later | Allocator retention, or libtorch caching. Unproven | ticket 0061 (allocator decision, blocked on runner access) |
| W11 | The scaling instrument does not guard itself | The scaling run started at load 75 with no refusal. Non-2xx responses were counted but their codes were not kept | `benchlib/process_eval/scaling.py` has no host-load gate and keeps only an error count | this plan, first task |

Not weak points (checked and ruled out):

- **The global rate-limit mutex** (`authorize_request` takes a `std::sync::Mutex` on every route) does not
  limit throughput at these rates. `/health/live` passes through the same lock and reached 25,770 req/s.
- **The audio paths scale sub-linearly.** `/stt` went from 1 to 60 s of audio at 0.31 to 3.6 ms of CPU, and
  the 44.1 kHz resample adds 0.08 ms (E62 against E60).
- **Unload is cheap** (E26: 1 ms).
- **Shutdown is fine** (E03: 117 ms p50).
- **Start is acceptable** at 290 ms p50. Its p95 of 1.25 s comes from 5 samples, so the tail is not
  characterised.

## Hand-offs to other plans

- **H-1 → plan 2026-12-10 throughput (ticket 0072).** Add engine CPU per image as a recorded observable
  next to throughput and p99 at each concurrency. The 1.8-2.2x per-image CPU inflation (W8) is invisible
  in a throughput ratio.
- **H-2 → plan 2026-12-10 model lifecycle and admission.** The default `inference_queue_wait_ms = 0` sheds
  at the 11th concurrent request (W9). The admission plan should state the production default with a
  reason.
- **H-3 → ticket 0061.** Attach the W10 RSS sequence as evidence for the allocator decision.

## Targets

These targets come from the plan, where each one is a falsifiable hypothesis. Baselines are re-measured on
a quiet host before any change, and thresholds are frozen once from that run.

| Weak point | Target |
|---|---|
| W1 | Bodies up to the configured limit are accepted on every route. A body over the limit gets a 413 with the JSON error envelope |
| W2 | A preflight from an allowed origin gets 204 with CORS headers and no handler runs. Everything else is unchanged |
| W3 | Hashing is at least 3x faster, with digests identical to `shasum -a 256`. E16 CPU drops by at least the measured hash share |
| W4 | `GET /models` CPU per request is at most 1.5x that of `GET /models/{id}`. No file read on the request path while nothing changed on disk |
| W5 | E54 decode and preprocess p50 is at most half the baseline, behind a default-off flag, with top-1 agreement within the frozen bound |
| W6 | E59 engine CPU per request is at most 0.8x the baseline. Q3 splits E58 and E59 into parse, forward, encode and hops, and each part the profile names is cut |
| W7 | E50 engine CPU per request is at most 0.8x the baseline |
| All | No Eval row regresses beyond its A/A noise band |
