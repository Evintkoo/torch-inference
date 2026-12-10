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
