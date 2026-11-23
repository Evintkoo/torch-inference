+++
id = "0003"
title = "Add accelerator build caches and GPU benchmark evidence"
status = "ready"
priority = "P1"
owner = "engineer"
created = "2026-10-23"
updated = "2026-11-24"
requirements = ["RP-010", "RP-020"]
controls = ["PERF-02", "PERF-04"]
depends_on = []
labels = ["performance", "gpu"]
+++
## Outcome

The Vulkan and Metal feature flags select a real device, report it, and fall
back only when configuration allows. Build caches keep accelerator builds
affordable, and dated benchmark runs cover the supported accelerator profiles.

## Acceptance

- [ ] Device selection is observable in capability output.
- [ ] An unavailable accelerator falls back explicitly, with a recorded reason.
- [ ] Accelerator builds reuse a cache in CI without hiding a clean-build failure.
- [ ] A dated evaluation report records latency, throughput, idle cost, and peak memory.
- [ ] No public performance claim is made outside the measured envelope.

## Log

- 2026-10-23 — created from the OD-002 remaining work note
- 2026-11-12 — audit (engine, no benchmarks run): `nice -n 10 cargo test --workspace --locked -j 2` = 148 passed / 0 failed. Gaps against this ticket: (G1) device selection is NOT observable in capability output - `GET /health/ready` and both OpenAPI Readiness schemas expose only `backend` (loaded model's device), no compiled/requested/selected set; (G2) the accelerator fallback reason exists only as a `tracing::warn` event in `src/runtime/torchscript.rs::select_device`, not in any response, and `select_device` mixes the decision with the tch probe so it cannot be unit-tested without a GPU; (G3) `.github/workflows/ci.yml` has no cargo/target cache for the accelerator (`torchscript`/`metal`/`vulkan`) builds and no metal/vulkan build job; (G4) engine README still says the scaffold lives in `services/engine` with `src/`/`tests/` "reserved" (layout drift). Planned order (spec/contract first, GOV-07/08): extract a pure `DeviceDecision {requested, selected, fallback_reason}` planner, add an `accelerator` object to Readiness in openapi.yaml and openapi.first-slice.yaml, tests first, then the CI cache.
- 2026-11-12 — BLOCKED (benchmarks): owner constraint 2026-11-12 - latency/throughput/cold-start/GPU benchmarks run only on an isolated host or CI runner, never on the shared dev machine, and no local numbers are evidence. The only designated runner is `performance-cpu` (ubuntu-latest, CPU) in ci.yml. No GPU/Metal/Vulkan runner is configured or reachable. Needed to unblock the dated accelerator report (latency, throughput, idle cost, peak memory): an isolated Apple-silicon (Metal) host and a Vulkan-capable Linux GPU host registered as dedicated self-hosted CI runners, with owner approval of the runner labels. No GPU numbers were produced or claimed.
- 2026-11-12 — engine code work paused: host load average rose to 22 (limit 20 = 2x10 cores) after the verification run; stopped per the load rule. G1-G4 remain open for the next run.
- 2026-11-13 — Follow-up via ticket 0056: G1/G2 closed (DeviceDecision planner, readiness accelerator in both OpenAPI files, tests); G4 closed (README layout); G3 closed as configuration (rust-cache, accelerator-metal and accelerator-vulkan compile jobs, weekly clean-build) pending a real CI run. Benchmarks and GPU evidence stay BLOCKED (isolated Metal and Vulkan runners).
- 2026-11-24 — Task 1 (spike: do MPS and Vulkan execute under tch 0.27?), no benchmarks run. Added `runtime::probe::probe_exec(Backend)`: a device counts as present only after a one-op tensor ran on it (ENG-RULE-005), and identity is reported as class buckets. Tests T-PRB-1/T-PRB-2 in `tests/unit/probe.rs`; red run = compile failure before the probe existed, green = `cargo test --locked -j 2 --features metal --test probe` 7 passed (T-PRB-1 executed a real 1-op tensor on this Apple-silicon MPS device) and `--features vulkan --test probe` 7 passed. Answers. Q1 (Vulkan under tch/libtorch 2.15.0): VERIFIED statically that the macOS arm64 wheel and the official Linux `libtorch-shared-with-deps-2.15.0+cpu.zip` that tch's `download-libtorch` fetches both contain the string "Vulkan backend was not linked to the build" and no Vulkan loader symbols, so `has_vulkan()` is false and the vulkan probe returns `device_unavailable` on every libtorch tch can download; Vulkan runs only on a libtorch built from source with USE_VULKAN=1. NOT VERIFIED by execution: no Vulkan host exists here and the Linux library was inspected, not run. The matrix therefore marks vulkan "compiled, unsupported at runtime with the official libtorch" and the CI compile job stays. Q2 (MPS memory query): tch 0.27 has no MPS memory API; `memory_total_mib` is the host unified-memory size (`sysctl hw.memsize`), reported as the addressable upper bound, absent for vulkan. Q3 (driver class): tch exposes no driver string; `driver_class` is the libtorch backend bucket (`libtorch_mps`, `libtorch_vulkan`, `none`), never a raw driver string.
- 2026-11-24 — Task 2 (fallback policy), no benchmarks run. `accelerator_fallback` accepts `cpu` (default, no behaviour change) and `fail` (schema enum plus `Config::validate`); `decide(accelerators, support, policy)` returns `Err(Refusal)` under `fail` when the first requested accelerator is not compiled or cannot execute. `Config::validate` no longer rejects uncompiled metal/vulkan (planner and config agree: `cpu` falls back with `not_compiled`/`device_unavailable`, `fail` refuses); cuda/rocm/coreml/directml are still always rejected. The `main` binary exits 2 on a rejected configuration or an accelerator refusal and logs `accelerator_refused` (error, `requested`, `reason_code`); `ModelManager::new` logs `accelerator_selected`, `accelerator_fallback` (`reason_code`) and `accelerator_probe` once. The old config test that required rejecting uncompiled metal was replaced by `metal_and_vulkan_requests_are_left_to_the_planner` because that rule is the defect this task resolves; `test_logging` now finds the startup record by event name instead of assuming line 1 (the accelerator decision is logged first). Tests: `tests/unit/device_policy.rs` T-POL-1..4 plus edge cases, `tests/integration/test_accelerator_startup.rs` (F1, F2, H2 on the real binary; H2 ran under `--features vulkan` where the downloaded libtorch cannot execute Vulkan), config schema F3. Mutation check: replacing the `fail` guard with `false` made T-POL-2, T-POL-4 and the later-choice test fail; restored from a scratchpad copy. `cargo test --workspace --locked -j 2` all pass; `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean.
