# Throughput lane proof log

## Task 0: line counts (`wc -l`, files under `torviello-engine/services/engine/src/`)

| File | Before | After |
|---|---|---|
| `config.rs` | 493 | 457 |
| `runtime.rs` | 496 | 412 |
| `runtime/batch.rs` | 384 | 384 |
| `api/tensor/mod.rs` | 220 | 220 |
| `observability.rs` | 371 | 371 |
| `config/perf.rs` (new) | | 121 |
| `config/perf_tests.rs` (new) | | 46 |
| `runtime/types.rs` (new) | | 99 |
| `runtime/types_tests.rs` (new) | | 58 |

Characterization tests T-CFG-01 and T-RUNTIME-01 passed on the unchanged code and again after the move. Whole crate `cargo test -p torviello-engine --all-features`: 0 failed.

## Task 1: batch-forward spike (measured 2026-12-10, 16:55 to 17:50 WIB)

Engine release build of commit 9ce3e950 (`--no-default-features --features torchscript`), AC power, 1-minute load 4.1 to 6.2
during the runs (two foreign single-core training jobs were running throughout; the load gate of 5 was met at each start but
not always held). Figures are the engine's own `inference_timing.run_us` for batches of exactly size b, median of 40 after 10
warm-up, divided by b. Zero failed requests in every run.

Deviations from the plan text, with the reason:
- `TORCH_INFERENCE_PERMITS=1`, not 2: with one permit `batch_formed` and `inference_timing` alternate strictly, so each
  timing is paired with its own batch size. The engine has no per-batch forward metric.
- b + 1 clients, not b, and "batch mean within 0.1 of b" is replaced by "only batches of exactly size b are counted": the
  batcher never makes a lone request wait (`runtime/batch.rs`, `company`), so with b closed-loop clients one request always
  leaves alone and the mean cannot reach b (observed means 1.07, 1.89, 2.5 for b = 2, 4, 8).
- `run_us` covers the whole batch closure (forward plus ranking), so per-image time is slightly overstated at every b.
- At b = 1 the batcher is bypassed; size 1 holds by construction.

**Q1. ResNet-18 channels_last, ms per image (three sets; set 3 ran on the quietest host):**

| b | set 1 | set 2 | set 3 | median | gain t(1)/t(b) on medians | gain, set 3 |
|---|---|---|---|---|---|---|
| 1 | 20.54 | 14.21 | 14.61 | 14.61 | 1.00 | 1.00 |
| 2 | 25.84 | 20.47 | 17.19 | 20.47 | 0.71 | 0.85 |
| 4 | 16.40 | 21.56 | 14.94 | 16.40 | 0.89 | 0.98 |
| 8 | 27.83 | 20.19 | 15.62 | 20.19 | 0.72 | 0.94 |

**Q2. Demo classifier, ms per image (one set):** b=1 0.0165, b=2 0.0160, b=4 0.0094, b=8 0.0073.

**Q3. Gain t(1)/t(b):** ResNet-18 0.71, 0.89, 0.72 on medians (0.85, 0.98, 0.94 on the quietest set): no gain at any b,
which agrees with the ticket 0065 python-torch indication. Demo classifier 1.03, 1.76, 2.28 (a microsecond forward, one set).
Run-to-run spread on ResNet-18 is up to 30 percent, so these numbers settle the sign, not the size.

**Q4. Task 5 candidates:** ResNet-18: none; Task 5 runs only the confirmation arms b in {2, 4, 8} at 32 clients to
evidence "stays off". Demo classifier: b in {2, 4, 8} enter the sweep.

Not checked: the demo classifier was measured once; the plan's two-permit condition was not measured.
