# CUDA GPU Path Implementation Plan

Part 1 is the plan; Part 2 is the test specification. This is plan 5 of 5 in the engine roadmap (CPU throughput, model lifecycle, tenancy, Kubernetes chart, then this one). Execution order is P1 -> P2 -> P3 -> P4 -> P5 (X1); this plan is written against the tree the four earlier plans leave.

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:subagent-driven-development` or `superpowers:executing-plans`. Steps use `- [ ]` checkboxes.

**Goal:** Serve models on NVIDIA GPUs through CUDA with proven correctness (GPU equals CPU within stated bounds) and a proven throughput gain over the engine's own CPU path and over the fastest GPU-capable rival, on one or several GPUs (aggregate throughput scales with the GPU count), without ever crashing on a missing device or a full device.

**Architecture:** A `cuda` accelerator is added next to `metal` and `vulkan` and goes through the same pure planner (`device::decide`) and the same fallback policy (`accelerator_fallback = cpu|fail`). The probe EXECUTES a real op on every visible device (ENG-RULE-005) and reports each device as a plain data record. Everything that has to be decided (placement, memory admission, device health, memory-sample parsing, error classification, the row ceiling) is a pure function over plain data in a new `runtime/gpu/` module, so it is covered on the CPU-only coverage runner. The only code that needs a GPU is the choice of `tch::Device::Cuda(i)` in code written once and generic over `tch::Device`, and the tests run that same code on `Device::Cpu` (the pattern `probe.rs` already uses for `sum_on_host`). P5 adds exactly one stage to plan 2's admission chain: **stage 7, one device permit pool per GPU**, implemented as ONE `DeviceGate` (`DevicePermits`) installed with `ModelAdmission::set_device_gate`, and one `ReadinessCheck` registered at `order::ACCELERATOR`. A device permit is held per FORWARD (one per batch in a lane that batches, one per unbatched request), taken by the model's lane just before the forward and released when the result leaves the device, so `gpu_permits_per_device` caps concurrent forwards on a device, not rows. There is NO per-GPU batcher and NO per-GPU queue: each model keeps the lane (pool, prepare slots, batcher) plan 2 creates for it, and that batcher runs on the model's GPU. GPU correctness runs on an isolated ephemeral GPU runner that is a REQUIRED check; everything else is proven on hosted CPU runners.

**Tech Stack:** tch 0.27.0, libtorch 2.15.0 (CUDA 13.2 wheel set), Rust 1.96.1 and 1.100.1 (verified 2026-12-10; full table below).

**Stack and versions table (verified 2026-12-10):**

| Component | Version | Evidence |
|---|---|---|
| tch / torch-sys | 0.27.0 (crates.io max stable) | `services/engine/Cargo.toml` `tch = { version = "0.27", optional = true }` (L29); `torch-sys-0.27.0/build.rs:13` pins `TORCH_VERSION = "2.15.0"` |
| libtorch / PyTorch | 2.15.0 | same; `version_check` accepts a `+cuXXX` suffix (`build.rs:161-171`) |
| CUDA toolkit used by the PyPI Linux x86_64 wheel | 13.2.2 (`cuda-toolkit[...]==13.2.2`) | PyPI `torch/2.15.0/json` `requires_dist` |
| cuDNN | 9.26.0.51 (`nvidia-cudnn-cu13`) | same |
| CUDA wheel for the provisioned build | `torch-2.15.0+cu132-cp311-cp311-manylinux_2_28_x86_64.whl` | `download.pytorch.org/whl/cu132/torch/` lists it; indexes cu126, cu128, cu129, cu130 stop at 2.11.0 to 2.14.1 |
| Official libtorch zip | **does not exist for 2.15.0 + CUDA**: `libtorch-shared-with-deps-2.15.0+cu126/cu128/cu129/cu130.zip` all return 404; the CPU zip returns 200 | HTTP HEAD 2026-12-10 |
| tch's own CUDA download table | cu118 to cu128 only (`build.rs:315-320`, `341-346`) | so `TORCH_CUDA_VERSION` cannot select a working CUDA libtorch for 2.15.0 |
| Container base | `nvidia/cuda:13.2.1-cudnn-runtime-ubuntu24.04` tag exists on Docker Hub | reference for the driver contract only; the image installs the provisioned wheel set (D3) |
| Rust | 1.96.1 (coverage gate) and 1.100.1 (clippy) | `ci.yml` coverage job comment |

Consequence: the CUDA build cannot use `tch/download-libtorch`. It points `LIBTORCH` at a provisioned directory, exactly as the macOS arm64 build already does (`provision_libtorch.py:1-12`, `ci.yml:66-88`). The driver floor for CUDA 13.x (NVIDIA lists R580 or newer) and the minimum GPU architecture for the cu132 wheel (Turing, sm_75, or newer) come from NVIDIA release notes that were NOT re-fetched in this session; the preflight prints the host driver and the first run records the measured floor (see "Could not verify").

**Citation form (X1).** Code citations name the symbol first; a line number is given as `(L<n>)` and always means "line n at commit f32e9cd8 lineage, re-locate by symbol", because plans 1 to 4 move lines. Task 0 re-locates every symbol this plan touches.

**Spec:** none; derived from this conversation (plan 5 of 5). Normative homes to extend: ENG-026 (PORT-01.03, `ENG-026.md:63-65`, claim CUDA only after a profile-specific smoke test on a representative target), RP-010 (PERF-02.03 backend matrix `RP-010.md:133-135`, PERF-04 "do not advertise CUDA on compilation alone" `:437`, MOD-05.06 explicit precision and fallback `:85-87`), `torviello-docs/docs/BACKEND_MATRIX.md`, `domain/business-rules.md` (ENG-RULE-005).

**Status:** 📋 PLANNED

## What the operator does

Target: under 15 minutes from a GPU host with a driver to a verified serving engine.

1. (1 min) On the GPU host run `nvidia-smi`; confirm the driver meets the floor printed by the release notes of this image (`BACKEND_MATRIX.md` row `cuda`).
2. (2 min) `docker run --gpus all -e NVIDIA_DRIVER_CAPABILITIES=compute,utility -p 8000:8000 torviello-engine:<version>-cuda13`. The image sets `TORCH_CONFIG=/opt/torviello/config/gpu.toml`; that default `gpu.toml` has `accelerators.cuda = true`, `accelerator_fallback = "fail"`, batching on with a valid `inference_prepare_slots`, and every `gpu_*` key written out. Kubernetes: the plan 4 values keys listed under "Composition rules" below; the chart may override the whole file with `engine.configFile` (mounted, `TORCH_CONFIG` pointing at it), which REPLACES the image's file, so the override repeats the keys it needs.
3. (1 min) `curl /health/ready`: `accelerator.selected` MUST be `cuda`, `accelerator.devices` lists one entry per GPU with `memory_total_mib`. If the host has no usable GPU and the policy is `fail` the container exits 2 with `accelerator_refused` and a `reason_code` (it never reaches ready and never silently serves CPU); under `cpu` it is ready and `/health/ready` reports the fallback.
4. (2 min) Load a model (`POST /models/{id}/load`); `GET /models` shows `device: cuda:<i>`, `precision`. A load that does not fit is refused with 409 `model.device_memory_exceeded`; nothing else is affected.
5. (1 min) Scrape `/metrics`: `gpu_memory_used_bytes{device}`, `gpu_in_flight{device}`, `gpu_utilization_ratio{device}`, `gpu_device_state{device,state}`.
6. FP16 is per model: set `precision = "fp16"` on the registry entry and reload. Everything else stays FP32.
7. Rollback (1 min, see Rollout): set `accelerators.cuda = false` and restart, or deploy the CPU image tag.

## Logging and debugging

Production runs at info; dev and staging at debug with literal step names (`step = "probe.cuda.device"`, `"gpu.place"`, `"gpu.admit"`, `"gpu.permit"`, `"gpu.sample"`, `"gpu.health"`). Every failure is diagnosable from info: each event carries a stable `reason_code`, never a raw driver or libtorch string.

| Event | Level | Emitter | Fields | Rate |
|---|---|---|---|---|
| `accelerator_probe` (existing, now one per executed device) | info | `runtime::plan::log_decision` (L25-47) | `backend=cuda`, `device_index`, `device_class` (e.g. `nvidia_sm89`), `driver_ver_class` (major only), `memory_total_mib` | once per device at start |
| `accelerator_selected` (existing) | info | same | `requested`, `selected`, `compiled`, `devices` (count) | once |
| `accelerator_fallback` (existing) | warn | same | `requested`, `selected`, `reason_code` in {`not_compiled`, `device_unavailable`, `device_exec_failed`}, `missing` (count of configured devices not usable) | once |
| `accelerator_refused` (existing; exit 2) | error | `plan::log_refusal` | `requested=cuda`, `reason_code` | once |
| `gpu_placement` | info | `gpu::placement` via `ModelManager::load` | `model_id`, `device_index`, `need_mib`, `free_mib` | per load |
| `gpu_load_refused` | warn | `gpu::admission` | `model_id`, `device_index` (or `none`), `reason_code` in {`insufficient_memory`, `memory_unknown`, `device_degraded`, `device_oom`, `batch_max_above_ceiling`}, `need_mib`, `free_mib` | per refusal, at most 1/s (same limiter as `batch_shed`, `batch.rs` L27) |
| `gpu_permit_shed` | warn | `gpu::permits` | `device_index`, `reason_code=device_permits_exhausted`, `permits`, `wait_ms` | at most 1/s |
| `gpu_device_degraded` | warn | `gpu::health` | `device_index`, `fault_class` in {`oom`, `device_error`}, `consecutive` | per transition |
| `gpu_device_recovered` | info | `gpu::health` | `device_index`, `down_ms` | per transition |
| `gpu_sampler_failed` | warn | `gpu::sampler` | `reason_code` in {`smi_missing`, `smi_failed`, `parse_failed`} | at most 1/min |
| `gpu_precision_refused` | warn | `runtime::loader` | `model_id`, `requested_precision`, `device`, `reason_code=precision_unsupported` | per refusal |

Metrics (Prometheus, `observability.rs`; the `device` label is the index, bounded to at most 16 devices by NFR-6): `gpu_memory_used_bytes{device}`, `gpu_memory_total_bytes{device}`, `gpu_utilization_ratio{device}` (the `nvidia-smi` `utilization.gpu` field, a proxy for the share of the last sample window in which a kernel was running, NOT SM occupancy), `gpu_in_flight{device}` (device permits held = forwards in flight on the device, not rows), `gpu_permits_total{device}` (set at start; gives the saturation alert a denominator), `gpu_permit_shed_total{device}`, `gpu_device_state{device,state}` (1 for the current state), `gpu_batch_rows{device}` (histogram, buckets 1,2,4,8,16,32,64,128,256, observed by each model's own batcher with the label of that model's device), `gpu_load_refused_total{reason}`. None exist, and none are registered, when the selected device is `cpu` (H12).

Redaction: no model contents, filenames, paths, raw libtorch or NVML messages, UUIDs, or serial numbers. `device_class` and `driver_ver_class` are buckets, as for Metal (`probe.rs` `ProbeInfo`). The `nvidia-smi` output is parsed and discarded; only numbers survive.

Alert rules (hand-off to the operator's monitoring, not in repo): `gpu_device_state{state="degraded"} == 1` for 1 minute; `rate(gpu_load_refused_total[5m]) > 0`; `gpu_memory_used_bytes / gpu_memory_total_bytes > 0.95` for 5 minutes; `gpu_in_flight / gpu_permits_total > 0.9` for 5 minutes (device saturated); `gpu_utilization_ratio < 0.05` while `rate(http_requests_total[1m]) > 0` (traffic not reaching the GPU, a sign of silent CPU serving or a stuck batcher).

Runbook (one paragraph in `torviello-docs/docs/BACKEND_MATRIX.md`, tested by the docs guard): `accelerator_refused reason_code=device_unavailable` means no driver or no visible device (check `nvidia-smi`, `NVIDIA_VISIBLE_DEVICES`, `CUDA_VISIBLE_DEVICES`, the device plugin); `device_exec_failed` means a device exists but could not run an op (memory exhausted by another process, arch not in the wheel, ECC fault); `insufficient_memory` means unload something or raise `gpu_memory_headroom_mib` consciously; `device_permits_exhausted` means the GPU is saturated: add a GPU or lower client concurrency. Overriding `gpu.toml` through the chart replaces it: repeat `accelerators.cuda`, `accelerator_fallback`, `inference_prepare_slots` and every `gpu_*` key you need.

Each event and each metric has a test (T-GPU-LOG-1..11, T-GPU-MET-1..10 in Part 2). Log schema: tracing JSON as today; the size cap is the existing 1/s and 1/min limiters above.

## Scope

In:
1. `cuda` accelerator: Cargo feature, config (`config/gpu.rs`, X2), probe that executes ops, planner, one readiness row (X6), OpenAPI and JSON schema enums.
2. Multi-GPU: device selection (`gpu_devices`), one device permit pool per GPU (stage 7, one `DeviceGate`, per forward), per-model placement, memory-aware load refusal, per-device health with isolation, a proven scaling gain.
3. GPU performance: each model's own batcher placed on its GPU with a per-device row ceiling (CPU 64, CUDA 256, set on the model's batcher at placement), pinned host memory and non-blocking transfer (enabled by default only if it earns it, H11), FP16 as an explicit per-model opt-in, strict-FP32 (TF32 off) so the parity bound is honest.
4. Build and distribution: provisioning of the cu132 libtorch, `cuda` profile in `packaging/packaging.toml`, GPU image with a default `gpu.toml`, CI (hosted compile and refusal proofs, isolated GPU runner for the rest).
5. Observability: the metrics and events above.
6. GPU benchmark lane in `accelerator-bench.yml` against the fastest GPU-capable rival.

Platform-agnostic rule: with the `cuda` feature off (default), no new code runs, no new metric exists, no subprocess is spawned and no new JSON field appears (H12). With the feature on but `accelerators.cuda = false`, behaviour equals the CPU build.

Out (by design, each with a reason and a ticket id listed in preflight P8, created BEFORE execution starts, recorded in the proof log; reports mark them BLOCKED):
- **L1 Replicating one model across GPUs** (`TICKET-P5-1`). One model lives on exactly one GPU, no replicas. Replication changes the `Slot` ownership model that plan 2 rewrites and needs per-replica batchers; building it here would be written twice. Multi-GPU scaling is across models and is proven (H17).
- **L2 Injecting true device loss (Xid, fell off the bus)** (`TICKET-P5-2`). A rented host cannot produce it on demand. The degraded path is driven by the real fault that Task 2 spike Q5 proves (or its pre-registered alternative), and the error classifier is table-tested from real captured messages; both feed one state machine.
- **L3 TF32 and BF16 modes** (`TICKET-P5-3`). Parity with the CPU is the contract; TF32 breaks the 1e-4 bound (R3). FP16 is the only reduced precision.
- **L4 ROCm, MIG partitions, NVLink or tensor parallelism, multi-node** (`TICKET-P5-4`). Not requested; MIG devices appear as ordinary devices if the operator exposes them, but nothing is claimed or tested.
- **L5 Windows CUDA** (`TICKET-P5-5`). `compiled` is true only on Linux (the wheel set and the runner are Linux); Windows reports `not_compiled`.
- CPU throughput work (plan 1), model lifecycle and per-model queues, per-model batchers and prepare slots (plan 2), Postgres and tenancy (plan 3), the chart (plan 4).

### Composition rules with plans 2 and 4

- **Plan 2 (per-model admission, X3).** The admission chain is plan 2's, outermost first: 1 global rate limit, 2 authentication, 3 tenant rate quota, 4 tenant concurrency permit, 5 priority-class shed, 6 per-model admission (one `Lane` per model: its decode slot, wait line and permit are one stage), **7 device permit (P5, CUDA only; absent on CPU)**, 8 the model's batcher, forward. Release is the reverse (forward ends, device hold drops, lane permit drops). P5 owns only stage 7, and stage 7 is one `DeviceGate` implementation, `DevicePermits`, holding one permit pool of size `gpu_permits_per_device` per GPU. **The settled rule (plan 2, "Batched path"): a device permit is held per FORWARD.** In a lane that batches, stages 6 and 7 are taken per batch before the rows are gathered; an unbatched request takes one pair per request. The permit is taken by the lane (`Lane::admit_forward`) just before the forward and released when the result leaves the device. So `gpu_permits_per_device` is the number of concurrent forwards on a device, summed over every model placed there; it does not count rows, and a batch of r rows holds ONE permit. Waiting for a permit is bounded by `gpu_permit_wait_ms`; on expiry `acquire` returns the 429 shed error (`gpu_permit_shed`). A stage-6 pool is never starved by another model's stage-6 permits: only the device cap couples models, and only on a shared GPU.
- **Hooks (X3, X4, X6): need -> plan 2 symbol -> provided as-is?** Spellings verified against plan 2 ("Admission order", "Readiness table", Task 5 Interfaces) and plan 1 (Task on `batch_max`). Task 0 re-locates each in the real tree; a symbol marked NO is added by P5 in Task 7 with the exact signature in the last column, never as an open "minimal call-site".

| Need | Plan 2 (or plan 1) symbol | As-is? | If NO, P5 adds (file, signature) |
|---|---|---|---|
| Stage 7 permit per forward, released when the result leaves the device | `trait DeviceGate { fn acquire<'a>(&'a self, model_id: &'a str) -> GateFuture<'a>; }` in `src/runtime/admission.rs`; the lane calls it in `Lane::admit_forward` (stage 6 permit, then stage 7); batched lanes call it per batch in `flush` | YES | none: `DevicePermits` implements `DeviceGate` in `gpu/permits.rs` |
| Install the gate once | `ModelAdmission::set_device_gate(&mut self, gate: Arc<dyn DeviceGate>) -> AppResult<()>` (refuses a second gate with `InvalidInput`) | YES | none: called once from `gpu::install::install` |
| Release by drop, reverse order | `Hold` (`Hold::new<T: Send + 'static>(guard: T)`, drop = release); `ForwardAdmission` drops the device hold first, then the lane permit | YES | none |
| Per-model unit (pool, prepare slots, batcher) | `ModelAdmission::lane(&self, model_id: &str) -> &Lane`; `Lane::admit_forward`, `Lane::prepare`, `Lane::batcher` | YES | none |
| Readiness row | `ReadinessTable::register(&mut self, order: u16, row: Arc<dyn ReadinessCheck>) -> AppResult<()>` in `src/runtime/readiness.rs`; `order::ACCELERATOR = 30`; `CheckOutcome { Ok, Pending(&'static str), Failed(&'static str) }`; `ReadinessCheck { fn id(&self) -> &'static str; fn check<'a>(&'a self, state: &'a AppState) -> CheckFuture<'a>; }` | YES | none: `AcceleratorRow` in `gpu/install.rs`, id `"accelerator"` |
| The stage-7 error reaches the rows of a batch | plan 2: "the first error stops the chain"; `flush` behaviour on a gate error is not stated | NO | `src/runtime/batch.rs` `flush`: on `Err(e)` from `Lane::admit_forward` the rows that attempt would have gathered are answered with `e` (the 429 shed or the 503 degraded error); pinned by T-GPU-PERM-2 |
| Placement callbacks on load and unload (`place`, `release`, `empty_cache`) | `ModelManager::load_for(&self, model_id, reason)` and the idle-eviction unload exist; no callback | NO | `src/runtime/manager.rs` (the file Task 0 extracts `ModelManager` into; `runtime.rs` if not extracted): `pub trait Placement: Send + Sync { fn place(&self, model_id: &str, size_bytes: u64, pin: Option<usize>) -> AppResult<PlacedOn>; fn release(&self, model_id: &str); }`, `pub struct PlacedOn { pub device: tch::Device, pub reservation_mib: u64 }`, `ModelManager::set_placement(&mut self, p: Arc<dyn Placement>) -> AppResult<()>` (refuses a second one). `load_for` calls `place` before `load_runtime` and `release` on failure; every unload path (API unload, idle eviction) calls `release`, which runs `transfer::empty_cache(device)` after the last reference drops |
| `ModelSlot.device` carrying `cuda:<i>` | none in plan 2 | NO | the slot summary struct that backs `/models` (located by symbol in Task 0): `pub device: String`, set from `PlacedOn.device` (`"cpu"` when no placement is installed, so CPU bytes do not change) |
| Per-device row ceiling on the model's batcher | plan 1: `pub fn device_row_ceiling(device: &Device) -> usize` (64 for CPU; "plan 5 adds CUDA 256"); plan 2 FR-17 validates the hint against it. The lane is built at start by `ModelAdmission::from_config`, before any device is known, so the batcher constructor cannot take a device | PARTLY | P5 adds the CUDA arm (256) to plan 1's `device_row_ceiling`, and in `src/runtime/batch.rs` `impl Batcher { pub fn set_row_ceiling(&self, rows: usize) }` (an atomic; effective rows per batch = `min(hint, ceiling)`); `Placement::place` calls `lane.batcher().map(\|b\| b.set_row_ceiling(device_row_ceiling(&device)))`, so the ceiling follows the placed device |
| Per-model prepare slots on GPU | plan 2 Task 5: `PrepareStage::for_lane`, `Lane::prepare` | YES | none (X5) |
| Forward-time device faults feed device health | none (not an admission concern) | NO | `runtime/torchscript.rs` `infer`: on `Err`, `gpu::fault::classify_device_error(&msg)` then `DeviceHealth::record`, through an `Arc<HealthSink>` handed to the runtime by the loader (`loader.rs`); a degraded device makes `DevicePermits::acquire` return 503 `model.backend_unavailable` at once |

  A load in progress holds a memory reservation (`reserved_mib`) from `Placement::place` until the load finishes or fails, so concurrent loads cannot both pass the same free memory.
- **Readiness (X6).** P5 adds exactly one row, `AcceleratorRow`, through `ReadinessTable::register(order::ACCELERATOR, ...)` from its own `gpu::install::install` (called from a `build_state` extension in `gpu/install.rs`; P5 does not edit `readiness.rs`). Meaning: requested accelerator unavailable. Under `accelerator_fallback = fail` the engine exits 2 before binding, so it never reaches ready (no `/health/ready` answers); the row returns `Failed("accelerator")` for a refused `DeviceDecision` (unreachable in the shipped binary because exit 2 comes first; T-GPU-RDY-1 evaluates it on a real refusal value). Under `cpu` it is `Ok` and `/health/ready` reports `accelerator.selected=cpu` with `fallback_reason`. A degraded GPU is NOT a readiness row: it is visible in `gpu_device_state` and as 503 on that device's models, so one failed GPU does not drain a replica that still serves its other GPUs.
- **Row ceilings (X4).** The per-model batch hint `batch_max` (plan 1's registry key) is validated against the ceiling of the model's device: CPU 64 (the existing `MAX_ROWS`, `batch.rs` L30), CUDA 256 (`device_row_ceiling`, CUDA arm added by P5 in `gpu::ceiling`). A hint above the ceiling is a registry error (exit 2) at startup and a 400 `InvalidInput` at `POST /models/{id}/load`. A CUDA model without a hint uses `gpu_batch_max` (default 64, 1 to 256). The hint is NOT compared with `gpu_permits_per_device`: permits count forwards, and a batch of any size is one forward.
- **Plan 4 (chart): values keys consumed, exactly** (names fixed by plan 4 FR-12 and table C5): `gpu.driverCapabilities` (renders `NVIDIA_DRIVER_CAPABILITIES`; the schema rejects a GPU limit without `utility`, which the `nvidia-smi` sampler needs), `engine.configFile` (mounted at `/etc/torviello/config.toml`, `TORCH_CONFIG` set only when non-empty; replaces the image's `gpu.toml`), `engine.acceleratorFallback` (`TORCH_ACCELERATOR_FALLBACK`, `config.rs` L293), `scheduling.nodeSelector`, `scheduling.tolerations`, `scheduling.affinity`, `scheduling.runtimeClassName`, `resources.extraLimits` (`{"nvidia.com/gpu": <n>}`), `image.repository` and `image.tag` (tag `<version>-cuda13`). The NVIDIA device plugin and driver are cluster prerequisites named in plan 4's `PREREQUISITES.yaml`, never installed by the chart. P5 adds a guard test that `gpu.toml`'s key set is a subset of the key set plan 4's `deploy/tests/fixtures/values-gpu.yaml` `engine.configFile` example may carry, and that every key a replaced file must repeat is documented (T-GPU-CFG-6).

### Stack and versions

| Component | Version | Why |
|---|---|---|
| tch | 0.27.0 | already the engine's binding (`services/engine/Cargo.toml`, `tch = { version = "0.27", ... }`, L29); safe API, `Device::Cuda(usize)`, `Cuda::is_available`, `f_pin_memory`, `f_to_device_` with `non_blocking` |
| libtorch | 2.15.0 `+cu132` wheel set | the only CUDA 2.15.0 build that exists (see the table above) |
| CUDA / cuDNN | 13.2.2 / 9.26.0.51 | pinned by the wheel's own dependencies |
| `nvidia-smi` | from the host driver, injected by the container toolkit (`utility` capability) | memory and utilisation sampler, independent of libtorch |
| Python reference | `torch==2.15.0+cu132`, `torchvision` of the matching release (BSD-3-Clause), `pynvml` (`nvidia-ml-py`, BSD-3-Clause) in a scratch venv | independent oracle and the source of the larger test models (ResNet-50, ResNet-152, ViT-B/16 exported to TorchScript) |

### Gaps this plan closes

1. `validate_accelerators` rejects `cuda` outright today (`config.rs` L420-431), and `tch_device` maps only Metal and Vulkan (`torchscript.rs` L79-87), so an NVIDIA host can only run CPU.
2. Nothing proves a GPU path: no device parity bound, no GPU benchmark, `BACKEND_MATRIX.md` has no executed row for any GPU (ticket 0003 is BLOCKED for lack of a runner).
3. Loads have no device-memory check (`max_loaded_models` counts slots, `runtime.rs` L376), so a full GPU would end in a libtorch exception at best.
4. Nothing bounds the concurrent forwards per GPU across models, nothing places models by memory, and the batch row ceiling is one constant for every device (`MAX_ROWS`); `/models` reports a constant precision (`runtime.rs` L179).
5. The CUDA libtorch for 2.15.0 cannot be obtained through tch's download, so a CUDA build is not reproducible today.

## Alternatives considered

| Decision | Option | Verdict |
|---|---|---|
| Libtorch source | tch `TORCH_CUDA_VERSION` download | Rejected: the zips for 2.15.0 are 404 and tch's table stops at cu128. |
| | Provision the `+cu132` wheel set (wheel plus its pinned `nvidia-*` dependency wheels, SHA-256 verified from the PyPI/pytorch index) | **Chosen:** same method as macOS (`provision_libtorch.py`), reproducible, headers included. |
| Memory reading | `nvml-wrapper` 0.13.0 crate | Rejected: its success path is unreachable on the CPU coverage runner and it adds a dependency; the sampler would be uncoverable. |
| | `nvidia-smi --query-gpu=...` run by a sampler, parser is pure | **Chosen:** every line executes on a CPU host (missing binary is the real fault), precedent `macos_memory_mib` shells out to `sysctl` (`probe.rs`). Cost: one short process per `gpu_sample_interval_ms` (default 1 s). The reading is checked against an independent NVML process (H15). |
| Freeing memory on unload | PyTorch caching allocator keeps freed blocks (tch 0.27 has no `empty_cache`, no stats; `torch-sys` exports only `atc_cuda_device_count`, `atc_cuda_is_available`, `atc_cudnn_is_available`, `atc_synchronize` and cudnn toggles) | Needed: extend the existing native shim (`crates/freeze-shim`, the only crate allowed `unsafe`, guarded by `tests/unsafe_guard.rs`) with `torviello_cuda_empty_cache` and `torviello_cuda_strict_fp32`. |
| | `PYTORCH_NO_CUDA_MEMORY_CACHING=1` | Rejected: a `cudaMalloc` per tensor serializes the GPU and would break H6. |
| GPU tests in CI | GitHub-hosted runner | Impossible: no GPU. |
| | Self-hosted permanent runner | Rejected: repeats the open BLOCKED state of ticket 0003 and exposes a standing host. |
| | **Ephemeral cloud GPU VM registered as a just-in-time runner, started per run, destroyed after** | **Chosen** (D1). |
| Required-ness of a check that cannot run on `pull_request` | Run on pull_request | Rejected: the owner rule (2026-11-12, `accelerator-bench.yml:3-6`) keeps self-hosted accelerator runners unreachable from PRs. |
| | `merge_group` plus `push: main` plus `workflow_dispatch`, required in the merge-queue ruleset, and a release gate | **Chosen** (D2). |
| Multi-GPU model placement | Replicas per model | Out (L1). |
| | Round-robin by load order | Rejected: blind to model size, so unequal models imbalance memory (H10 fails it by construction). |
| | One model, one GPU; least reserved-memory fraction, then least in-flight, then lowest index; optional registry pin `gpu_device` | **Chosen.** |
| Batching on GPU | One `Batcher` per GPU (batches would mix models) | Rejected by X4: batches and queues never cross models; plan 2 owns the per-model batcher. |
| | Each model's own batcher on that model's GPU, per-device row ceiling, plus a device permit pool (stage 7, one `DeviceGate`) bounding concurrent forwards on the GPU | **Chosen.** |
| Unit of a device permit | One permit per row, taken before the batcher | Rejected (settled with plan 2): a batch would need r permits before its rows exist, rows of a never-filled batch would hold permits, and plan 2 takes stages 6 and 7 per batch before the rows are gathered. |
| | One permit per forward (per batch, or per unbatched request), taken by the lane just before the forward | **Chosen.** |

## Risks

| Risk | Mitigation | Pinned by |
|---|---|---|
| R1 `Cuda::is_available()` is a claim, not proof (ENG-RULE-005) | The probe runs add and conv2d on every device and checks the exact result | T-GPU-PRB-1, F4 |
| R2 Memory is exhausted by another process between probe and load | Reservation plus fresh sample plus a second line: a real libtorch OOM maps to the same refusal | T-GPU-ADM-3, F9 |
| R3 TF32 convolutions (libtorch's default for cuDNN) break the 1e-4 bound | `torviello_cuda_strict_fp32` disables TF32 for cuDNN and cuBLAS at start; the parity harness fails when it is removed | H3, F14 |
| R4 The caching allocator hides unload (memory never returns) | `empty_cache` after drain; the oracle reads the driver in another process, not the allocator | H9 |
| R5 Preprocessing (JPEG decode) on the CPU caps GPU throughput | The decode+HTTP bound B is measured first and the floor derived from it (H6); throughput measured end to end through HTTP on a host with at least 8 vCPUs (preflight P1); `inference_prepare_slots` set in `gpu.toml` | H6, H7, T-GPU-SPK-1 |
| R6 The CUDA-linked binary fails to start on a host without a driver | Real test on a hosted runner with the cu132 libs and no GPU | H1, F3 |
| R7 `nvidia-smi` absent in the container | Fail closed: loads refused with `memory_unknown`; the chart sets `utility` (plan 4 F20) | F15 |
| R8 Compile-only success is mistaken for support | Claim lint extended to `cuda`; support matrix row says `executed on <GPU> on <date>` only after H-lane evidence | H14 |
| R9 GPU code lowers the 99% gate | Structure rule (below), per-file check, no exclusions | H13 |
| R10 CPU users regress | Golden-bytes test for CPU JSON, zero new threads or metrics, CPU benchmark inside the capped noise band | H12 |
| R11 The rival beat is an artifact of tuning | Same tuning method for every contender (existing rule, `tuning.py`), parity gate on the rival, burn-in, A/A gate, 7 paired runs | H7 |
| R12 The hog never produces a device-class fault on resident models (warm models already hold cached blocks) | Spike Q5 proves the fault first; the alternative real fault is pre-registered | Task 2, H18, F13 |
| R13 A second GPU adds no throughput because decode or HTTP, not the GPU, is the limit | The scaling test requires the 1-GPU arm to be GPU-bound (utilisation) before the ratio counts; otherwise BLOCKED | H17 |
| R14 Placement is correct only for equal models | Placement is tested with unequal models and unequal memory against an independent greedy oracle; a round-robin mutation must turn it red | H10, F20 |
| R15 The device cap is enforced per row or not at all, so a GPU is oversubscribed or batches starve | The cap is per forward and is judged from outside the engine (fixed-duration model, client-side timing); a mutation that skips the gate must turn it red | H19, F19, F23 |

### Risks pinned by tests

Each risk maps to at least one test that fails if the mitigation is removed (hypothesis and fault ids are in the acceptance section; test ids are in Part 2).

| Risk | Test that pins it |
|---|---|
| R1 | T-GPU-PRB-1, T-GPU-PRB-2, T-GPU-DEV-2 (F4) |
| R2 | T-GPU-ADM-3, T-GPU-ADM-4, T-GPU-MEM-1 (F8), T-GPU-MEM-2 (F9) |
| R3 | T-GPU-PAR-1 (F14 turns it red), T-GPU-XFR-4 |
| R4 | T-GPU-XFR-3, T-GPU-MEM-3 (H9) |
| R5 | T-GPU-SPK-1 (decode+HTTP bound and floor), T-GPU-CFG-5 (`inference_prepare_slots` valid) |
| R6 | T-GPU-START-2 (F3), T-GPU-START-1 |
| R7 | T-GPU-ADM-4, T-GPU-MET-10 (F15), T-GPU-SAM-1 |
| R8 | the claim lint in the docs guard (Task 9) and `test_cuda_is_in_the_compile_and_clean_build_matrices` |
| R9 | `test_no_coverage_exclusions`, the per-file coverage check (H13) |
| R10 | T-GPU-POL-4 (golden bytes), T-GPU-MET-1, T-GPU-INS-4 (no gate, no row, no placement on a CPU decision) |
| R11 | `test_frozen_budget_is_never_rewritten`, `test_noise_band_is_clamped_to_3_and_5_percent`, T-GPU-PIN-1 (A/A gate) |
| R12 | T-GPU-SPK-2, T-GPU-FLT-1, T-GPU-MULTI-2 |
| R13 | T-GPU-MULTI-3 (precondition checked first) |
| R14 | T-GPU-PLC-4 (round-robin negative control), T-GPU-MULTI-1 (F20) |
| R15 | T-GPU-PERM-1, T-GPU-PERM-3, T-GPU-PERM-4 (F19, F23), T-GPU-SPK-3 |

## Requirements

- **FR-1** With feature `cuda` and `accelerators.cuda = true`, the planner MUST consider CUDA before Metal and Vulkan, report `cuda` in `compiled` only on Linux builds with the feature, and select it only when at least one configured device executed the probe ops.
- **FR-2** The probe MUST execute, on each visible device, `ones(2)+ones(2)` summed to exactly 4.0 and a 1x1x4x4 by 1x1x3x3 `conv2d` equal to its host-computed value, in FP32, before the device is reported present. A device that fails is reported `device_exec_failed`, never present.
- **FR-3** Reason codes are the existing three (`not_compiled`, `device_unavailable`, `device_exec_failed`); no new startup reason code is added. With `accelerator_fallback = cpu` the engine MUST serve on CPU and record the code in `/health/ready` and `accelerator_fallback`; with `fail` it MUST log `accelerator_refused` and exit with the existing config exit code 2 (`entry.rs` L15) without binding the port.
- **FR-4** `gpu_devices` (default `[]` = every visible device) selects devices by index in the visible set. A listed device that is not usable counts as a miss under `fail`; under `cpu` the usable listed devices serve and `missing` is logged; if none is usable the engine serves on CPU.
- **FR-5** Each model MUST be placed on exactly one device by: healthy and admitted devices only; least `reserved_mib / total_mib`; then least `in_flight`; then lowest index; or the registry `gpu_device` pin (a pinned device that cannot admit refuses the load).
- **FR-6** A load MUST be refused with 409 `model.device_memory_exceeded` when `free_mib - reserved_mib - gpu_memory_headroom_mib < need_mib`, where `need_mib = ceil(size_bytes x gpu_load_factor_permille / 1000 / 2^20)` (for `precision = "fp16"` the size term uses 500 permille). A refusal MUST leave every loaded model serving and the process up. A libtorch out-of-memory during load or inference MUST map to the same error on load, to 503 `model.backend_unavailable` on inference, and MUST NOT abort the process. A load-time refusal never counts toward device health (only forward-time faults do, FR-12).
- **FR-7** When the sample is older than `3 x gpu_sample_interval_ms` or `nvidia-smi` cannot be read, loads onto that device MUST be refused with reason `memory_unknown` (fail closed).
- **FR-8** (stage 7, X3, settled with plan 2) One `DevicePermits` pool per GPU of size `gpu_permits_per_device` (default 8, 1 to 256), implemented as the single `DeviceGate` installed with `ModelAdmission::set_device_gate`; absent on CPU. A permit is held per FORWARD: one per batch in a lane that batches (taken before the rows are gathered), one per unbatched request; the lane takes it just before the forward and the `Hold` drops when the result leaves the device, before the lane permit (stage 6). `gpu_permits_per_device` therefore caps concurrent forwards on a device, not rows. Waiting is bounded by `gpu_permit_wait_ms` (default 2000); expiry sheds with the existing 429 path; a degraded device answers 503 at once. P5 creates no batcher and no queue: each model's batcher belongs to its plan 2 lane.
- **FR-9** (row ceiling, X4) `device_row_ceiling(device)` (plan 1's function; P5 adds the CUDA arm) returns 64 for CPU (the existing `MAX_ROWS`) and 256 for CUDA. A model's `batch_max` hint (plan 1) MUST be at most the ceiling of the model's device, else refusal as in the composition rules; the hint is not compared with the permit count. With no hint a CUDA model uses `gpu_batch_max`. On placement the model's batcher receives the ceiling of the placed device (`Batcher::set_row_ceiling`).
- **FR-10** Input transfer: with `gpu_pinned_transfer = true` the host tensor is pinned and copied with `non_blocking = true`; the first synchronizing read is the output copy. Results MUST be bit-identical to the blocking path. The default is `false` in code and ships `true` in `gpu.toml` only if H11 shows median pinned/pageable >= `T_PIN` (1.05); otherwise `gpu.toml` ships `false` and that is a valid end state (H11).
- **FR-11** `precision` is a registry field, `"fp32"` (default) or `"fp16"`. `fp16` is allowed only on a CUDA device; elsewhere the load is refused (503 `model.backend_unavailable`, event `gpu_precision_refused`); an unknown value is a registry error (exit 2). FP16 modules compute in half and outputs are converted to FP32 before softmax. `/models` MUST report the true precision (today it is the constant `"f32"`, `runtime.rs` L179).
- **FR-12** At start on CUDA the engine MUST disable TF32 for cuDNN and cuBLAS and set matmul precision to `highest` (shim). If the shim is not native the CUDA device MUST be reported `device_exec_failed` (fail closed), never served with TF32.
- **FR-13** Device health: `K = 3` consecutive device-class faults raised by FORWARDS on a device mark it `degraded`; its models answer 503 `model.backend_unavailable` immediately (no hang), other devices are unaffected; every `gpu_recovery_probe_s` (default 5) the probe ops are re-run and a pass returns it to `healthy`.
- **FR-14** Unload MUST release the model's reservation and call the allocator's `empty_cache` on its device after the last reference drops.
- **FR-15** Observability: the metrics and events above, present only when the selected device is `cuda`.
- **FR-16** Contract: `AcceleratorDecision` gains `cuda` in the `requested`, `selected`, `compiled` enums and an optional `devices` array (`index`, `device_name_class`, `memory_total_mib`, `state`); the field is omitted when empty so CPU bytes do not change. `ModelSlot.device` reports `cuda:<i>`.
- **FR-17** Config (X2): every P5 key lives in `config/gpu.rs` (struct `GpuConfig`, defaults, bounds, `validate`); `config.rs` gains one field and one call. The shipped `config/gpu.toml` MUST pass `Config::validate` (including `inference_batch_max > 1` implies `inference_prepare_slots > 0`, `config.rs` `validate` L378) and the engine MUST start with it (X5).
- **FR-18** Readiness (X6): exactly one row added through `ReadinessTable::register(order::ACCELERATOR, ...)`, see Composition rules; no other change to `/health/ready` semantics.
- **FR-19** (hooks) P5 installs exactly these into plan 2: one `DeviceGate` (`set_device_gate`), one `ReadinessCheck` (`register`), one `Placement` (`ModelManager::set_placement`, added by P5, see the table), and edits no admission or readiness code of plan 2 beyond the two NO rows of the hook table (`flush` error path, `Batcher::set_row_ceiling`). With the `cuda` feature off or the decision `cpu`, none of the three is installed (T-GPU-INS-4).
- **NFR-1** FP32 parity: GPU output MUST equal CPU output with max absolute difference at most `T_PARITY_FP32` on a fixed 1,000-input set per model; classifier top-1 identical on 100%.
- **NFR-2** FP16 parity: max absolute difference at most `T_PARITY_FP16`, top-1 agreement at least `T_TOP1_FP16`.
- **NFR-3** No-GPU honesty and no crash: H1, H8, H9 below hold with zero process exits other than the specified exit 2.
- **NFR-4** The CPU build and the CPU path are unchanged (H12).
- **NFR-5** Every source file at most 500 lines (CQ-02), and every file this plan grows is at most 460 lines before it grows (Task 0, X1). `runtime.rs` (496), `config.rs` (493) and `api/mod.rs` (497) are the known cases.
- **NFR-6** At most 16 devices are driven; more are ignored with a logged count, keeping metric cardinality bounded.
- **NFR-7** `unsafe` appears only in `crates/freeze-shim/src/lib.rs` with a `// SAFETY:` comment each (guard `tests/unsafe_guard.rs`); the engine crate keeps `unsafe_code = "forbid"` (workspace `Cargo.toml`, `[workspace.lints.rust]`, L12).
- **NFR-8** Line coverage at least 99% on Rust 1.96.1, measured on the CPU-only Linux runner with `--all-features`; no exclusions.

## Acceptance: hypotheses and proofs

Named thresholds. Frozen means measured once on the first accepted run and never edited; every frozen threshold also carries an absolute bound written now (X8), and the first run is judged against that bound.

| T | Value | Note |
|---|---|---|
| `T_PARITY_FP32` | 1e-4 | max absolute difference, raw outputs (logits for the tensor head), 1,000 inputs per model |
| `T_TOP1_FP32` | 1000 of 1000 | classifier argmax identical |
| `T_PARITY_FP16` | 1e-2 | on softmax probabilities vs CPU FP32 |
| `T_TOP1_FP16` | at least 999 of 1000 (99.9%) | |
| `B` | `r_light / R_cpu` | measured in Task 2 before any GPU throughput run: `r_light` = engine rps at 128 clients on the CPU build with the lightest bundled image-classify TorchScript demo model, the benchmark ResNet-18 JPEG fixture, same host, median of 3 (the decode+HTTP-limited ceiling, independent of any GPU); `R_cpu` = best tuned CPU engine rps for ResNet-18 at 32 clients, same host, same revision. Expectation from arithmetic: `B` is about `(d + f) / d` for decode `d` and CPU forward `f` per image; ticket 0065 gives `f` = 11.08 ms |
| `T_SPEEDUP_FLOOR` | `clamp(0.70 x B, 2.0, 5.0)`, written as a number into the proof log before the GPU run | absolute floor 2.0 and ceiling 5.0 are fixed now. If `0.70 x B < 2.0` the host cannot show a meaningful gain: H6 is BLOCKED and the plan is NOT done. GPU engine rps at 32 clients over `R_cpu`, every one of 5 runs |
| `T_GPU_AA` | [0.97, 1.03] | A/A gate (X9): the same arm against itself, at least 7 paired runs; outside the band the measurement is void and repeated, never waived |
| `T_GPU_SAMPLES` | 1,000 | samples behind every p99 (cells last `max(30 s, time for 10,000 requests)`); fewer means p95 and it is said so |
| `T_RIVAL_RATIO` | 1.20, every one of 7 paired runs (was every one of 3) | engine rps over the fastest parity-passing GPU rival; tighter than 1.25 so `T_GPU_AA` applies |
| `T_RIVAL_P99` | engine p99 at most rival p99, every one of 7 runs | |
| `T_PROBE_STARTS` | 20 of 20 per condition | |
| `T_CYCLES` | 200 load/unload cycles, 0 crashes | |
| `T_MEM_RETURN` | 1.02 x B0 and B0 at most `B_CEIL` = 1,536 MiB | B0 = engine-process device memory after cycle 0 (context and handles resident), read by NVML in a separate process, per device, every cycle. `B_CEIL` is written now so B0 cannot pass by construction |
| `T_METRIC_VS_NVML` | 2% | engine `gpu_memory_used_bytes` vs a `pynvml` reading taken in a separate process, 10 sampled points |
| `T_ALLOC_KNOWN` | 2% | a separate process allocates exactly 512, 2,048 and 8,192 MiB (then frees them); the engine metric's delta equals the known size within 2% |
| `T_SCALE` | median of 5 runs >= 1.80, every run >= 1.70 | aggregate rps on 2 GPUs over 1 GPU, same client count, same models; valid only if the 1-GPU arm shows `gpu_utilization_ratio >= 0.90` and engine CPU below 85% (else BLOCKED) |
| `T_IMBALANCE` | 10% | `abs(a-b)/max(a,b)` of requests served per GPU in the scaling run (4 equal models) |
| `T_DEGRADE` | 3 faults then 503 within 1 s | |
| `T_RECOVER_S` | 15 s after the fault is removed | |
| `T_FP16_MEM` | at most 0.60 x the FP32 device memory delta of the same model | |
| `T_BATCH_ROWS` | mean `gpu_batch_rows` at least 8 at 32 clients; rps at least 2.0 x the batching-off GPU rps | |
| `T_PIN` | median of 7 paired runs of pinned/pageable rps >= 1.05; every run >= 0.97; `T_GPU_AA` first | below 1.05 the shipped `gpu.toml` has `gpu_pinned_transfer = false` (was: median >= 1.00, enabled regardless) |
| `T_ROWS_CPU` / `T_ROWS_CUDA` | 64 / 256 | per-device row ceilings |
| `D_MIN` | measured once by the separate Python oracle (Task 2, Q8): the shortest wall time of ONE forward of the fixed-duration test model run alone on the device, median of 200, with the model calibrated to `D_MIN` between 20 and 50 ms | the lower bound every concurrent forward must also meet; the oracle, not the engine, measures it; `D_MIN(16)` is the same measurement for a 16-row forward |
| `T_CAP` | 1.05 | H19: engine completions per second never exceed `1.05 x K / D_MIN`, in every one of 5 runs, with K = `gpu_permits_per_device` (the 5% covers client-side timing) |
| `T_REACH` | 1.6 and 0.85 | H19: rps at K = 2 over rps at K = 1 is at least 1.6 in every one of 5 runs, and rps at K = 2 is at least `0.85 x 2 / D_MIN`; valid only if Q8 proved two concurrent forwards of the model overlap (else BLOCKED) |
| `T_NOISE` | `clamp(2 x (max-min)/median, 0.03, 0.05)` of 7 baseline CPU runs of the pre-change binary on the same host, measured first, frozen; a baseline whose own spread exceeds 5% voids the run (repeat, never waive) | the CPU no-regression band (was `2 x spread`, unbounded) |
| `T_GPU_COVERAGE` | 99% lines; every new file 100% of executable lines | |

| ID | Hypothesis | Experiment | Deciding observable | Falsified if |
|---|---|---|---|---|
| H1 | CUDA is reported unavailable honestly and the fallback policy is followed exactly | 20 starts for each of 4 conditions: (a) GPU host `CUDA_VISIBLE_DEVICES=""`, (b) CPU-only host with the cu132-linked binary, each under `cpu` and `fail` (80 starts), with the shipped `gpu.toml` | `cpu`: `/health/ready` `selected=cpu`, `fallback_reason=device_unavailable`, a classify request correct, `accelerator_fallback` event. `fail`: exit code 2, `accelerator_refused` with `requested=cuda`, port never bound | any single start deviates (T_PROBE_STARTS) |
| H2 | The probe proves execution, not presence | GPU host; then a second process allocates 100% of device memory and the engine starts | normal: `selected=cuda`, one `accelerator_probe` per visible device. Hog: PyTorch `torch.cuda.is_available()` is still True but the engine reports `device_exec_failed` | the engine selects cuda with the hog, or reports fewer/more devices than `nvidia-smi -L` |
| H3 | GPU FP32 equals CPU FP32 | for each of the 6 bundled TorchScript models in `torviello-engine/models/` and the benchmark ResNet-18 (registered also as a tensor-task asset to expose raw logits): 1,000 seeded inputs (digest-verified fixture); compare engine-GPU with (i) engine-CPU and (ii) an independent PyTorch 2.15 CPU reference run outside the engine | `max_abs_diff <= T_PARITY_FP32` for both comparisons; classifier argmax 1000/1000 | any model, any comparison, any input exceeds the bound |
| H4 | FP16 is opt-in and bounded | same set, registry `precision="fp16"` vs engine-CPU FP32 | `max_abs_diff(softmax) <= T_PARITY_FP16`, top-1 `>= T_TOP1_FP16`; `/models` says `fp16`; default entries say `fp32`; FP16 on CPU is refused (F10) | any bound exceeded, or any model is FP16 without the field |
| H5 | FP16 pays for itself in memory | load ResNet-18 FP32 then FP16 on an empty GPU; driver-reported delta read by NVML in a separate process | `delta_fp16 / delta_fp32 <= T_FP16_MEM` | ratio above 0.60 |
| H6 | GPU is much faster than the engine's own CPU path, by a floor derived from the decode+HTTP bound | Task 2 measures `B` and writes `T_SPEEDUP_FLOOR`; then `compete.py` cell ResNet-18, 32 clients, batching on, 5 runs, GPU engine vs best tuned CPU engine config on the same host | every run's ratio `>= T_SPEEDUP_FLOOR`; the floor itself lies in [2.0, 5.0] and equals `clamp(0.70 x B, 2.0, 5.0)` as written before the run (a test recomputes it from the recorded `r_light` and `R_cpu`) | any run below the floor, a floor edited after the run, or `0.70 x B < 2.0` (BLOCKED, NOT done) |
| H7 | The engine beats the fastest GPU rival | contenders (`bentoml_app`, `fastapi_app`, `litserve_app`, `torchserve_app`) on the same GPU, same tuning method and rounds, same fixture; fastest parity-passing rival chosen by a selection round; then A/A gate (engine vs engine, `T_GPU_AA`, 7 pairs); then 7 paired timed runs with burn-in 1, at least `T_GPU_SAMPLES` per p99 | every run: `engine_rps / rival_rps >= T_RIVAL_RATIO` and `engine_p99 <= rival_p99` | the A/A gate is outside `T_GPU_AA` (void, repeat), or any run misses either bound |
| H8 | A full or short GPU refuses loads without crashing | a hog leaves `headroom - 1` MiB free, then 1,000 load attempts of ResNet-18 while a previously loaded model is served by 8 clients; then `gpu_load_factor_permille=0` so libtorch itself runs out | every refusal is 409 `model.device_memory_exceeded`; the served model has 0 errors; process uptime unbroken; real-OOM load gives the same 409; the device never turns `degraded` from these refusals (FR-6) | any 5xx, any exit, any served-model error, any degraded transition |
| H9 | 200 load/unload cycles are leak-free | ResNet-18 loaded and unloaded 200 times alternating devices, 8 clients on a second resident model | 0 crashes; after each unload engine-process memory read by `pynvml` in a separate process `<= T_MEM_RETURN` (and B0 at most `B_CEIL`); `torch.cuda.mem_get_info` from a second independent Python watcher agrees with `pynvml` within 2% | any crash, any cycle above 1.02 x B0, B0 above `B_CEIL` |
| H10 | Placement is memory-aware and can fail | 2 GPUs of equal total memory, load in this order the UNEQUAL set ResNet-152, ViT-B/16, ResNet-50, ResNet-18 (sizes about 230, 340, 100, 45 MB; need = 2x size at factor 2000, so unequal reserved memory); then 4 loads again after unload in the reverse order | the engine's `gpu_placement` events equal the placement computed by an independent Python greedy oracle in `gpu_oracle.py` that restates FR-5 without engine code (expected `{ResNet-152, ResNet-50, ResNet-18}` on GPU 0 and `{ViT-B/16}` on GPU 1, recomputed from the real file sizes); the reserved-fraction gap `|f0 - f1|` is at most the largest single `need / total`; load-order round-robin would place ResNet-50 on GPU 0 and ResNet-18 on GPU 1, so a round-robin mutation (F20) disagrees | any placement differs from the oracle, the gap bound is exceeded, or F20 stays green |
| H11 | GPU batching and pinned transfer earn their place | ResNet-18, 32 clients on one GPU: batching off vs on (each model's own batcher, hint `gpu_batch_max`); pageable vs pinned with `T_GPU_AA` gate and 7 paired runs | `gpu_batch_rows` mean `>= 8` and rps ratio `>= 2.0` (T_BATCH_ROWS); pinned: median ratio `>= T_PIN` and every run `>= 0.97`, else `gpu_pinned_transfer=false` is what `gpu.toml` ships (a guard test reads the frozen decision); pinned results bit-equal to pageable | any bound missed, any differing bit, or `gpu.toml` disagrees with the measured decision |
| H12 | CPU users see no change | (a) full existing suites with and without `--features cuda` on a CPU host; (b) golden bytes of `/health/ready`, `/system`, `/models` for the default config equal the pre-change files; (c) `/metrics` has no `gpu_*` series and no `nvidia-smi` child process exists; (d) CPU benchmark cells vs the 7 pre-change baseline runs (`T_GPU_AA` gate first, at least `T_GPU_SAMPLES` per p99) | all suites pass; byte equal; none; `abs(median delta)/median <= T_NOISE` for rps, p50, p99 in every cell | any test fails, any byte differs, any series or child process, any cell outside the band, a baseline spread above 5% not repeated |
| H13 | The coverage gate stays honest | `cargo llvm-cov --workspace --all-features --fail-under-lines 99 --show-missing-lines` on 1.96.1 | gate green; no line of a new file is listed as missed; guard test finds no `coverage(off)`, no `--ignore-filename-regex`, no `cfg(not(coverage))` | any listed line in a new file, any exclusion |
| H14 | CI proves what it can, and the GPU lane is required | guard `tests/test_ci_accelerators.py` (extended) and a dry run | `cuda` in `accelerator-build`, `clean-build`; job `cuda-linked-nogpu` exists; `gpu-verify.yml` has no `pull_request` trigger, has `merge_group`, `push: main`, `workflow_dispatch`; jobs `gpu-verify` and `gpu-verify-multi` named in the release gate; a missing GPU makes the job FAIL, never skip | removing any of these does not turn the guard red |
| H15 | The memory metric matches the hardware, measured independently | on GPU: (a) 10 sampled points under load, (b) three known-size allocations by a separate Python process (512, 2,048, 8,192 MiB, each allocated then freed, process context already created so only the allocation moves memory) | (a) `gpu_memory_used_bytes` within `T_METRIC_VS_NVML` of a `pynvml` reading taken in a separate process at the same instant (not `nvidia-smi`, which is the engine's own source); (b) the metric's delta equals the known size within `T_ALLOC_KNOWN` and returns to baseline within the same band; `gpu_in_flight` (forwards, secondary to H19's external count) never exceeds `gpu_permits_per_device`; `gpu_utilization_ratio >= 0.5` on the loaded GPU and `<= 0.05` idle; mutation F18 (unit factor 1024 -> 1000 in the parser) turns (b) red | any point outside, any delta outside, F18 leaves H15 green |
| H16 | The instruments can fail | the fault-injection matrix below; mutations F14, F18, F20, F23 | each F row yields exactly its stated result; F14 turns H3 red, F18 turns H15 red, F20 turns H10 red, F23 turns H19 red | a row yields a different result, or a mutation leaves its hypothesis green |
| H17 | Two GPUs scale | 4 equal ResNet-152 ids (heavy enough that the GPU, not decode, limits), 64 clients spread evenly; arm A `gpu_devices=[0]`, arm B `gpu_devices=[0,1]`, same client count, 5 paired runs; control arm A vs A (`T_GPU_AA`) | `rps_B / rps_A` median `>= 1.80`, every run `>= 1.70`; precondition: arm A `gpu_utilization_ratio >= 0.90` (NVML, separate process) and engine CPU below 85%; requests served per GPU in arm B within `T_IMBALANCE`; the A/A control ratio lies in `T_GPU_AA` | median below 1.80, any run below 1.70, the A/A control outside `T_GPU_AA` (void, repeat), the precondition unmet (BLOCKED, NOT done: the host needs more vCPUs, preflight P1) |
| H18 | A faulted GPU is isolated and recovers, driven by a real fault | Task 2 spike Q5 first proves the fault. Fault A (pre-registered primary): a hog takes all but 64 MiB of GPU 1, then clients send tensor-route requests of 256 rows to a resident ResNet-152 whose 256-row activations exceed its cached blocks, for 60 s, while 8 clients serve GPU 0 models | GPU 1 models answer 503 within `T_DEGRADE`; GPU 0 models 0 errors for the whole 60 s; `gpu_device_state{device="1",state="degraded"}=1`; after the hog exits the device is `healthy` within `T_RECOVER_S`; Q5 recorded >= 3 consecutive device-class faults in 10 s from resident models (else Fault B below) | any bound missed, any GPU 0 error, Q5 unrecorded |
| H19 | Stage 7 caps concurrent FORWARDS on a device (per forward, not per row) and the row ceilings hold | (a) a fixed-duration test model built and calibrated by `gpu_oracle.py` (one forward takes at least `D_MIN`; Q8 proved that two concurrent forwards overlap), registered under 4 ids on ONE GPU, each id with its own stage-6 permits at least 4 and batching off, 64 closed-loop clients spread evenly; arms `gpu_permits_per_device` = 1, 2 and 4, 5 runs each; the measurement is the clients' own completion count over a window of at least 30 s (client-side timing, no engine metric); (b) the same with batching on (`gpu_batch_max` 16, hint 16 per id), K = 2: a batch of 16 rows is one forward, so rps in rows per second is at most `1.05 x 2 x 16 / D_MIN(16)` where `D_MIN(16)` is the oracle's own 16-row measurement; (c) per-model batchers: every response carries its own model's output signature across 4 resident models of distinct signature (no row ran in another model's batch); (d) separate starts: hint 256 on a CUDA model accepted, 257 refused, hint 65 on a CPU decision refused (exit 2 at start, 400 at load) | (a) forwards per second (completions per second) `<= T_CAP x K / D_MIN` in every run for K = 1, 2, 4 (so concurrent forwards never exceeded K, since each takes at least `D_MIN`); `rps(K=2) / rps(K=1) >= T_REACH` and `rps(K=2) >= 0.85 x 2 / D_MIN` (the cap is reached, so it is not trivially met); excess requests wait or are shed (`gpu_permit_shed_total` or a measured wait), 0 non-429 errors; (b) rows per second within the same bound, `gpu_batch_rows` mean `>= 8` (batches are real); (c) signatures match; (d) as stated | any run above `T_CAP x K / D_MIN`, the K = 2 over K = 1 ratio below `T_REACH`, a non-429 error, a ceiling not enforced, a response carrying another model's signature, or F23 leaving this hypothesis green |
| H20 | The readiness row is one row and behaves | polling `/health/ready` every 50 ms from process start for 20 starts per policy (F1, F2); the readiness table in the docs and in code | `fail`: the process exits 2, no 200 or 503 body is ever served, the port is never bound; `cpu`: first 200 carries `accelerator.selected=cpu` and `fallback_reason`; P5 contributes exactly one row; a degraded device never flips readiness | a 200 under `fail`, a missing fallback field, two rows, readiness flipped by a degraded device |

Independent oracles (these share no code with the engine): the PyTorch 2.15 CPU reference outputs (H3, H4); `pynvml` readings and `torch.cuda.mem_get_info` from separate Python processes, and a known-size allocation made by a separate process (H5, H9, H15, H17); the independent greedy placement oracle (H10); the competitor processes themselves (H7); the hand-checked arithmetic of the probe ops (H2); the oracle-measured `D_MIN` and the clients' own completion counts (H19). The engine's own `/metrics` is only ever compared against them, never used as the oracle, and `nvidia-smi` (the engine sampler's own source) is never the oracle for the sampler.

Fault B (pre-registered, used only if Q5 shows Fault A yields fewer than 3 consecutive device-class faults): restart the worker with GPU 1 removed from `CUDA_VISIBLE_DEVICES` while the registry still pins models to it. The expected result is `gpu_device_state{device="1"}` absent/degraded, pinned models 503 at once, GPU 0 models 0 errors, and recovery means the device restored and the process restarted, ready within plan 2's `T_COLD` of start. Under Fault B the runtime degraded -> healthy transition is proven only by the state-machine tests fed with the real error strings captured in Q5; that is recorded in the proof log and `BACKEND_MATRIX.md` as "degrade path exercised by absent device only" and is covered by by-design limit L2 (`TICKET-P5-2`).

Fault-injection matrix (edit exactly one input; expect a named phase, status, exit code):

| F | Edit | Expected |
|---|---|---|
| F1 | GPU host, `CUDA_VISIBLE_DEVICES=""`, policy `fail` | phase start, exit 2, `accelerator_refused reason_code=device_unavailable`, no listener, no ready ever (H20) |
| F2 | same, policy `cpu` | start ok, `selected=cpu`, `fallback_reason=device_unavailable`, classify 200, ready reports the fallback |
| F3 | CPU-only host, cu132-linked binary, policy `fail` | exit 2, `device_unavailable` (binary starts without a driver) |
| F4 | second process holds 100% of device memory, policy `fail` | exit 2, `device_exec_failed` while `torch.cuda.is_available()` is True |
| F5 | `CUDA_VISIBLE_DEVICES=99`, policy `fail` | exit 2, `device_unavailable` |
| F6 | binary built without `cuda`, `accelerators.cuda=true`, `fail` then `cpu` | exit 2 `not_compiled`; then serves CPU with `not_compiled` |
| F7 | `gpu_memory_headroom_mib` larger than the device total | load 409 `model.device_memory_exceeded`, reason `insufficient_memory` |
| F8 | hog leaves less free than `need_mib` | load 409 same code; resident model keeps serving |
| F9 | `gpu_load_factor_permille=0` and a hog | libtorch OOM inside load: 409 same code, process up, `gpu_load_refused reason_code=device_oom`, device stays healthy |
| F10 | registry `precision="fp16"` on a CPU decision | load 503 `model.backend_unavailable`, event `gpu_precision_refused` |
| F11 | registry `precision="fp8"` | registry rejected, exit 2 |
| F12 | `gpu_devices=[5]` on a 2-GPU host, `fail` then `cpu` | exit 2 `device_unavailable`; then CPU with `missing=1` |
| F13 | Fault A (or Fault B if Q5 says so) during traffic | GPU 1 models 503 after 3 faults, GPU 0 unaffected, recovers within 15 s of release |
| F14 | mutation: remove the strict-FP32 call (commit first, copy to scratchpad, never checkout after) | H3 red on ResNet-18 (TF32 convolutions); proves the 1e-4 check can fail |
| F15 | `nvidia-smi` removed from `PATH` on a GPU host | `gpu_sampler_failed smi_missing`; loads 409 reason `memory_unknown`; serving unaffected |
| F16 | registry `batch_max=257` on a model placed on cuda, then `batch_max=65` on a CPU decision | registry rejected, exit 2, both; `POST load` with the same hints: 400 |
| F17 | corrupt one byte of a bundled model fixture digest | parity harness refuses to run (the inputs, not the engine, are checked first) |
| F18 | mutation: the `nvidia-smi` parser multiplies MiB by 1000 instead of 1024 in `gpu_memory_used_bytes` (same copy-to-scratchpad discipline) | H15(b) red (error about 4.9% > 2%); proves the metric check can fail |
| F19 | `gpu_permits_per_device=2`, 64 clients, fixed-duration model, batching off | completions per second `<= T_CAP x 2 / D_MIN`, shed or wait observed, 0 non-429 errors; with `gpu_permits_per_device=1` the bound is `T_CAP x 1 / D_MIN` (H19) |
| F20 | mutation: placement replaced by load-order round-robin (same discipline) | H10 red on the unequal set |
| F21 | scaling run with `gpu_devices=[0]` in BOTH arms | ratio inside `T_GPU_AA` (about 1.0), so a non-scaling system is visible: H17 judged on this pair would be falsified |
| F22 | `gpu.toml` with `gpu_batch_max=64` and `inference_prepare_slots=0` | `Config::validate` rejects, exit 2 (X5 guard; the shipped file does not have this shape) |
| F23 | mutation: `DevicePermits::acquire` returns `Hold::none()` immediately (the gate is skipped; commit first, copy to scratchpad, never checkout after) | H19(a) red: with `gpu_permits_per_device=1` the completions per second exceed `T_CAP x 1 / D_MIN` (Q8 proved forwards overlap, so more than one runs at once); proves the cap check can fail |

Given/When/Then (traced):

| Given | When | Then | Req | Test |
|---|---|---|---|---|
| a host without a driver and policy `cpu` | the engine starts | serves on CPU, `fallback_reason=device_unavailable`, ready reports it | FR-3, FR-18 | T-GPU-START-1, T-GPU-RDY-1 |
| the same and policy `fail` | the engine starts | exit 2, `accelerator_refused`, never ready | FR-3, FR-18 | T-GPU-START-2, T-GPU-RDY-1 |
| two healthy GPUs and four equal models | the models load | two on each, `gpu_placement` x4 | FR-5 | T-GPU-PLC-1 |
| two GPUs and four models of different size | the models load | placement equals the independent greedy oracle | FR-5 | T-GPU-PLC-4, T-GPU-MULTI-1 |
| 1 GPU then 2 GPUs, same clients | a GPU-bound load runs | aggregate rps ratio at least 1.8 | H17 | T-GPU-MULTI-3 |
| a GPU with less free memory than a model needs | the model loads | 409 `model.device_memory_exceeded`, others unaffected | FR-6 | T-GPU-ADM-1 |
| a model with `precision="fp16"` on CUDA | a classify request runs | probabilities within 1e-2 of CPU FP32 | FR-11, NFR-2 | T-GPU-PAR-2 |
| a GPU that faults 3 times | requests arrive | 503 for its models only | FR-13 | T-GPU-HLT-1 |
| the same model on CPU and GPU | 1,000 inputs run | max abs diff at most 1e-4 | NFR-1 | T-GPU-PAR-1 |
| 2 device permits, a fixed-duration model and 64 clients | requests arrive | concurrent forwards at most 2 (completions per second at most `1.05 x 2 / D_MIN`), excess waits or sheds; a 16-row batch holds one permit | FR-8, H19 | T-GPU-PERM-1, T-GPU-PERM-3, T-GPU-PERM-4 |
| `batch_max` 257 on a cuda model, 65 on a CPU decision | the registry loads | both rejected | FR-9 | T-GPU-CEIL-1, T-GPU-CEIL-2 |
| a model placed on a CUDA device | placement finishes | its batcher's row ceiling is 256, the slot reports `cuda:<i>`, `empty_cache` runs on unload | FR-9, FR-14, FR-16 | T-GPU-INS-2, T-GPU-INS-3 |
| the P5 hooks and a CPU decision | the engine builds its state | no gate, no row, no placement installed | FR-19, NFR-4 | T-GPU-INS-4 |
| the shipped `gpu.toml` | the engine starts on a CPU host with fallback `cpu` | validates and serves | FR-17 | T-GPU-CFG-5 |

## Execution contract: one shot, nothing left open

- **Preflight gate.** `torviello-bench/benchmarks/benchlib/gpu_preflight.py` (Python, no shell scripts) prints every missing item and exits 1; nothing is built on a guess. Needed from Evint:
  - **P1 GPU host or cloud budget and GPU model.** Proposal: one NVIDIA L4 (24 GiB, sm_89) host with at least 8 vCPUs for the single-GPU lane, one host with 2 identical GPUs and at least 16 vCPUs for the multi-GPU lane (H17 needs the GPU, not decode, to be the limit), and a per-run cap of 2 GPU-hours (job timeout 90 minutes) plus a monthly cap.
  - **P2 CUDA version.** Confirm CUDA 13.2 (wheel `+cu132`) and that the host driver meets its floor (the script prints `nvidia-smi` driver and `compute_cap` and refuses below the minimum recorded in `BACKEND_MATRIX.md`).
  - **P3 Runner approval.** Ephemeral JIT self-hosted runners, labels `gpu-isolated`, `cuda`, a runner group restricted to `gpu-verify.yml` and `accelerator-bench.yml` on `refs/heads/main` and merge-queue refs, no other workload on the host (the 2026-11-12 isolation rule), cloud credentials held by the owner outside the repo.
  - **P4 Required checks.** Approval to enable the merge queue on `main` and require `gpu-verify`, `gpu-verify-multi`, `cuda-linked-nogpu`. If the owner declines the queue, the fallback is a release-only gate (D2), recorded as a weaker guarantee.
  - **P5 Rival.** Default: all four contenders, fastest chosen by measurement. The owner may name one instead; every contender needs a GPU variant of its tuning (BentoML and LitServe device flags, TorchServe `number_of_gpu`, FastAPI `.to("cuda")`).
  - **P6 Container host.** Docker plus the NVIDIA container toolkit on the GPU host, and approval to redistribute the CUDA runtime libraries inside the image.
  - **P7 Reference environment and test models.** Python 3.11 with the same `torch==2.15.0+cu132`, the matching `torchvision` and `pynvml` on the host for the independent oracle and for exporting ResNet-50, ResNet-152 and ViT-B/16 to TorchScript (the preflight installs them into a scratch venv; weights are the torchvision defaults, BSD-3-Clause code, ImageNet-trained weights used for benchmarking only).
  - **P8 Ticket ids** `TICKET-P5-1` to `TICKET-P5-5` for the by-design limits L1 to L5, created before execution starts (this run does not create tickets); the preflight refuses to start if a limit has no id.
  - **P9 Clean host.** No other process using the GPUs (the preflight lists `nvidia-smi --query-compute-apps`).
  If no GPU host is available the run stops here and the report says BLOCKED with the missing item and the plan is NOT done. GPU tests are never skipped, never marked xfail; without a runner the required job fails and the report names the ticket.
- No stub, TODO, skip, xfail, placeholder, or "decide later". Spikes end in written answers Q1 to Q8 (Tasks 1 and 2); if any answer is "no" the run stops and the plan is NOT done, with the one exception that is pre-registered: Q5 "no" selects Fault B (above) instead of stopping. Nothing else has an alternative pre-built.
- Thresholds that need a measurement (`B`, `T_SPEEDUP_FLOOR`, `T_NOISE`, `B0`, rival identity, the pinned default) are frozen ONCE from the first real run and never edited afterwards; each has its absolute bound written in the table above and the first run is judged against that bound; the budget file `budgets/classify-cuda.json` follows the existing `frozen: false` then bootstrap rule (`classify-vulkan.json`, `benchlib/budget.py` `freeze`).
- Done means proven: every hypothesis H1 to H20 holds on evidence (run ids and artifact paths in a proof log `evaluations/reports/2026-12-10-cuda-gpu/proof-log.md`), clippy `-D warnings` clean on 1.96.1 and 1.100.1, fmt clean, all test binaries pass with `--all-features` on the CPU runner, the GPU job green on the isolated runner, coverage at least 99%, CI green on `manual-review` (`gh pr checks`, fix and re-check until green). A FAILED hypothesis is reported failed with its log; it never becomes a pass, and a BLOCKED GPU test means NOT done.
- If it fails partway: stop at the failing task, leave the tree clean and the GPU host free of processes and VMs, report the failing proof with its log; the plan is NOT done.
- Out of scope for the run: merge to main, release, production use, later recurring runs. Never push without the owner's go-ahead.

## Global Constraints

Local machine is macOS arm64 with no NVIDIA GPU: local work proves pure logic and the `--features cuda` compile on CPU libtorch only; every CUDA-linked and GPU proof runs in CI or on the GPU runner. `cargo ... -j 2`, `nice -n 10`, never overlap Cargo, check load first, 10-minute incremental and 20-minute clean-build limits, stop on timeout. No mocks, no fakes, no in-memory stand-ins, no fake devices: real processes, real faults (a hog process, a missing binary, a dead device list). Files at most 500 lines; one test file per source file. Production logs at info only, redacted. New behaviour behind feature `cuda` and config defaulting to today's behaviour.

## Review Focus

1. Whether any code path reaches CUDA without the probe having executed on that device (FR-2, FR-12).
2. The memory arithmetic and races: reservation, stale samples, the second-line OOM mapping (FR-6, FR-7), and whether the memory metric is judged by something that is not `nvidia-smi` (H15).
3. Whether the 1e-4 parity is measured against something independent and could fail (H3, F14).
4. That the CPU build is bit-for-bit unchanged (H12) and that no coverage exclusion crept in (H13).
5. That the GPU CI job is truly required and unreachable from `pull_request` (H14).
6. Whether stage 7 is the only thing P5 adds to admission, is held per forward and not per row, and that no batcher or queue is per GPU (H19, F23), and whether the scaling and placement checks can fail (H10, H17, F20, F21).
7. Whether the degrade fault really faults resident models (Q5, H18).

## Decisions (all settled)

- **D1 GPU CI runs on ephemeral cloud GPU VMs registered as just-in-time self-hosted runners** (labels `gpu-isolated`, `cuda`; 1-GPU and 2-GPU hosts), created per run, destroyed after, capped by P1. Reason: hosted runners have no GPU, a standing host repeats ticket 0003's blocked state, and ephemerality limits exposure.
- **D2 Required-ness.** `gpu-verify.yml` is its own workflow (not in `ci.yml`), triggers `merge_group`, `push: [main]`, `workflow_dispatch`, never `pull_request`; jobs `gpu-verify` and `gpu-verify-multi` are required by the merge-queue ruleset and by `release.yml` (`needs` check on the same SHA). Reason: honours the isolation rule while keeping the check mandatory before anything reaches main or a release.
- **D3 Provision, do not download.** `provision_libtorch.py --variant cu132` installs the `+cu132` wheel and its pinned `nvidia-*` dependency wheels (SHA-256 checked) into one directory; `LIBTORCH` and `LD_LIBRARY_PATH` point at it; the image copies that directory. Reason: the official zip does not exist for 2.15.0.
- **D4 Memory via `nvidia-smi` sampler**; allocator control via the shim. Reason: coverable, no new crate, no `unsafe` in the engine crate. The sampler is validated against an independent NVML process (H15).
- **D5 Coverage structure rule.** (i) Decisions are pure functions over plain data in `runtime/gpu/*.rs`. (ii) Device operations are written once, generic over `tch::Device`, and unit tests run them on `Device::Cpu`. (iii) The only `cfg` is the existing `Backend::compiled` const; no `#[cfg(feature = "cuda")]` region hides lines (all-features builds measure them). (iv) The shim's Rust wrappers execute on a CPU libtorch (they return `Ok(false)` when the CUDA allocator is absent). (v) `nvidia-smi` missing is the covered fault path; the parser is table-tested with captured real output. (vi) No file is excluded.
- **D6 Error mapping.** New `AppError::DeviceMemoryExceeded`: 409, code `model.device_memory_exceeded`, problem type `https://torviello.local/problems/device-memory-exceeded` (same family as `CapacityExceeded`, `error.rs` L104-139). Precision refusal reuses `BackendUnavailable`; a hint above the row ceiling reuses `InvalidInput`.
- **D7 Config keys** (file keys in `config/gpu.rs`; env override only where noted): `accelerators.cuda` (existing), `gpu_devices` (list, default `[]`, env `TORCH_GPU_DEVICES` comma list), `gpu_permits_per_device` (8: concurrent forwards per device, 1 to 256; the earlier 512 counted rows, which the settled per-forward rule removes), `gpu_permit_wait_ms` (2000), `gpu_batch_max` (64, 1 to 256), `gpu_memory_headroom_mib` (512), `gpu_load_factor_permille` (2000), `gpu_sample_interval_ms` (1000, minimum 250), `gpu_recovery_probe_s` (5), `gpu_pinned_transfer` (false in code); registry fields `precision` and `gpu_device`. `validate_accelerators` (L420-431) stops rejecting `cuda`; rocm, coreml and directml stay rejected.
- **D8 Probe aggregate.** `DeviceSupport` stays `Copy`: it gains `cuda: BackendSupport` (present when at least one configured device executed). The per-device facts travel in a separate `GpuFleet` value from `probe_cuda()`. Reason: keeps `decide` pure and its tests unchanged.
- **D9 Image and config file.** `containers/Dockerfile.cuda` (debian bookworm runtime stage as today, plus the provisioned libs, `NVIDIA_DRIVER_CAPABILITIES=compute,utility`, `TORCH_CONFIG=/opt/torviello/config/gpu.toml`), tag `<version>-cuda13`, separate from the CPU image. The image ships a default `config/gpu.toml`; the chart may override it with a mounted file through `engine.configFile` and `TORCH_CONFIG` (plan 4 table C5-5), which replaces the file, so the override repeats its keys. The earlier wording that the image both ships and mounts the file is settled this way: one default inside the image, one optional full replacement.
- **D10 Replaced numbers, each with its reason.**
  - `T_SPEEDUP_FLOOR` was `max(5.0, 0.85 x median of the first 3-run campaign)` (circular: the floor came from the run it judges). Now `clamp(0.70 x B, 2.0, 5.0)` with `B` measured from the decode+HTTP-limited no-op-forward ceiling before any GPU run. Evidence that 5.0 is not free: ticket 0065 per-image CPU forward 11.08 ms, so `B` is about `1 + 11.08 / d` and 5.0 needs `d` at most about 2.8 ms.
  - `T_NOISE` was unbounded `2 x spread` of 5 runs; now clamped to [3%, 5%] over 7 runs, noisier baselines void the run (finding 34).
  - `T_PIN` was median >= 1.00 and default on; now median >= 1.05 or off by default (finding 37).
  - H7 was 3 runs; now 7 paired runs with `T_GPU_AA` and 1,000 samples per p99 (X9, ratio 1.20 is below 1.25).
  - H9 / H15 oracle was `nvidia-smi` vs `nvidia-smi`; now `pynvml` and a known-size allocation in separate processes (finding 33).
  - H10 (equal models, round-robin) could not fail; replaced by H10 (unequal), H17 (scaling), H18 (fault) (findings 35, 36).
  - `T_MEM_RETURN` gains `B_CEIL` 1,536 MiB so B0 cannot be inflated (X8).
- **Cross-plan decisions (X1..X10)**, as they bind this plan:
  - **X1** Order P1 -> P2 -> P3 -> P4 -> P5. Task 0 re-measures with `wc -l` every file this plan grows (`runtime.rs` 496, `config.rs` 493, `api/mod.rs` 497, `observability.rs` 371, `error.rs` 362, `torchscript.rs` 301, `batch.rs`, `model.rs`) and extracts until each is at most 460 lines before any code is added. Citations are by symbol with `(L<n>)` = line at f32e9cd8 lineage.
  - **X2** `config.rs` keeps the struct and `validate`; P5's keys live in `config/gpu.rs`; P5 edits no other plan's config file (`config/perf.rs`, `lifecycle.rs`, `fleet.rs`, `net.rs` are not touched).
  - **X3** Admission has one owner (plan 2) and one order: 1 global limit, 2 auth, 3 tenant rate quota, 4 tenant concurrency permit, 5 class shed, 6 per-model admission (queue and permits one stage), 7 device permit (P5, CUDA only; one `DeviceGate`, held per forward), 8 the model's batcher, forward; release reversed. P5 owns only stage 7.
  - **X4** P5 places each model's own batcher on that model's GPU behind stage 7 (a permit per forward, not per row) and creates no batcher or queue per GPU. Row ceilings: CPU 64 (existing `MAX_ROWS`), CUDA 256 (per-device constant); the per-model hint is validated against the ceiling of the model's device only (never against the permit count).
  - **X5** `Config::validate` rejects `inference_batch_max > 1` with `inference_prepare_slots == 0` (`validate`, L378). The shipped `gpu.toml` therefore sets a valid `inference_prepare_slots` and a test proves it validates and the engine starts (T-GPU-CFG-5, F22); prepare slots are per model (plan 2).
  - **X6** One readiness table owned by plan 2; P5 adds exactly one row (requested accelerator unavailable: `fail` never reaches ready, `cpu` is ready and reports the fallback), nothing else.
  - **X7** Threshold names are unique: P5 uses `T_SPEEDUP_FLOOR`, `T_SCALE`, `T_PIN`, `T_NOISE`, `T_GPU_AA` (so plan 2's `T_AA` stays unique), `T_GPU_SAMPLES` (so plan 1's `T_SAMPLES` stays unique; same 1,000 value) and `T_GPU_COVERAGE` (so plan 3's `T_COVERAGE` stays unique; 99% lines as there, plus 100% for new files), and defines neither plan 2's `T_COLD` nor plan 4's `T_COLD_K8S` (it only cites plan 2's `T_COLD` in Fault B).
  - **X8** Every frozen threshold carries an absolute bound written now: `T_SPEEDUP_FLOOR` in [2.0, 5.0], `T_NOISE` in [3%, 5%], B0 at most 1,536 MiB, `T_PIN` 1.05; none is of the form `k x worst observed`.
  - **X9** Every latency or throughput ratio below 1.25 (`T_RIVAL_RATIO`, `T_PIN`, H12(d)) has an A/A gate first (`T_GPU_AA`), at least 7 paired runs and at least 1,000 samples behind every p99.
  - **X10** Nothing is left for the owner to open: limits L1 to L5 are by-design with a reason and `TICKET-P5-1` to `TICKET-P5-5`, listed in preflight P8.

## File Structure

New code lives in `torviello-engine/services/engine/src/runtime/gpu/` and `config/gpu.rs`. Tests follow the house convention (`x.rs` with `#[path = "x_tests.rs"] mod tests;`, as `torchscript.rs` L299-301; or a `tests/unit/` binary registered in `Cargo.toml`). One source file maps to one test file; the existing guard that checks the 1:1 mapping is extended to `runtime/gpu/` and `config/gpu.rs`.

| Source | Test |
|---|---|
| `src/runtime/gpu/mod.rs` (exports only) | covered through the files below |
| `src/config/gpu.rs` (`GpuConfig`, defaults, bounds, `validate`) | `src/config/gpu_tests.rs` (T-GPU-CFG-1..6) |
| `src/runtime/gpu/smi.rs` (parse `nvidia-smi` CSV into `GpuSnapshot`) | `src/runtime/gpu/smi_tests.rs` (T-GPU-SMI-1..3) |
| `src/runtime/gpu/sampler.rs` (periodic sample, staleness, event limiter) | `sampler_tests.rs` (T-GPU-SAM-1..3) |
| `src/runtime/gpu/admission.rs` (`admit_load`, `need_mib`, reservations) | `admission_tests.rs` (T-GPU-ADM-1..4) |
| `src/runtime/gpu/placement.rs` (`place`) | `placement_tests.rs` (T-GPU-PLC-1..4) |
| `src/runtime/gpu/fault.rs` (`classify_device_error`) | `fault_tests.rs` (T-GPU-FLT-1..2) |
| `src/runtime/gpu/health.rs` (state machine, `K=3`, recovery) | `health_tests.rs` (T-GPU-HLT-1..3) |
| `src/runtime/gpu/permits.rs` (`DevicePermits`: one permit pool per device, the `DeviceGate` implementation, stage 7, per forward) | `permits_tests.rs` (T-GPU-PERM-1..3) |
| `src/runtime/gpu/install.rs` (`install`: `set_device_gate`, `register(order::ACCELERATOR, ..)`, `set_placement`; `AcceleratorRow`; `GpuPlacement` implementing `Placement`) | `install_tests.rs` (T-GPU-INS-1..4) |
| `src/runtime/gpu/ceiling.rs` (CUDA arm of `device_row_ceiling`, hint validation) | `ceiling_tests.rs` (T-GPU-CEIL-1..3) |
| `src/runtime/gpu/transfer.rs` (pinned, non-blocking, precision cast, `empty_cache`, strict FP32 call) | `transfer_tests.rs` (T-GPU-XFR-1..4, on `Device::Cpu`) |
| `src/runtime/probe_cuda.rs` (`probe_cuda`, `exec_ops(device)`) | `probe_cuda_tests.rs` (T-GPU-PRB-1..3) |
| `src/runtime/device.rs`, `plan.rs`, `probe.rs` (edits) | `tests/unit/device_policy.rs`, `tests/unit/probe.rs` (extended) |
| `src/runtime/torchscript.rs`, `loader.rs` (fault sink), `batch.rs` (`Batcher::set_row_ceiling`, `flush` error path), `manager.rs` (`Placement`, `set_placement`, `PlacedOn`) (edits) | `torchscript_tests.rs`, `batch_tests.rs`, `manager_tests.rs` |
| `src/config.rs`, `src/config/access.rs` (one field, one call, cuda no longer rejected) | `src/config/tests.rs`, `tests/contract/test_config_schema.rs` |
| `src/error.rs`, `src/observability.rs` (edits; gauges in `observability/gpu.rs`) | `error.rs` tests, `tests/contract/test_metrics.rs`, `observability/gpu_tests.rs` |
| the extraction files named in Task 0 | the tests that already cover the moved code |
| `crates/freeze-shim/shim.cpp`, `build.rs`, `src/lib.rs` (edits) | `crates/freeze-shim/tests/cuda_alloc.rs`, `tests/unsafe_guard.rs` |
| `tests/gpu/*.rs` (GPU integration, `required-features = ["cuda"]`, see Part 2) | run only by `gpu-verify.yml` |
| `engine-py/torviello_engine/provision_libtorch.py` (edit) | `engine-py/tests/test_provision_libtorch.py` |
| `packaging/packaging.toml` (profile `cuda`) | `packaging/tests` and `torviello_package.py validate` |
| `containers/Dockerfile.cuda`, `config/gpu.toml` | `tests/contract/test_build_profile.rs` (extended), `src/config/gpu_tests.rs` |
| `torviello-bench/benchmarks/benchlib/device.py` (add `cuda`), `gpu_preflight.py`, `gpu_oracle.py`, `budgets/classify-cuda.json` | `tests/test_device.py`, `tests/test_gpu_preflight.py`, `tests/test_gpu_oracle.py`, `tests/test_budget_accel.py` |
| `.github/workflows/gpu-verify.yml`, `ci.yml` (jobs), `accelerator-bench.yml` (matrix) | `tests/test_ci_accelerators.py` (extended) |

## Tasks

Every task is test-first: add tests, run, expect FAIL, implement, run, expect PASS, commit with the exact message. Cargo commands use `nice -n 10 cargo ... -j 2`, one at a time. Locally only CPU-libtorch builds run; Linux CUDA steps run in CI or on the GPU runner.

### Task 0: Make room (X1)
- **Tests:** the existing suites of the extracted code stay green; `tests/unit/test_file_size.rs` (or the repo's existing 500-line guard) is extended to assert every file listed below is at most 460 lines.
- **Modifies:** run `wc -l` on `runtime.rs`, `config.rs`, `api/mod.rs`, `observability.rs`, `error.rs`, `runtime/torchscript.rs`, `runtime/batch.rs`, `model.rs`; for each above 460 lines, extract a cohesive group into a sibling file (suggested: `runtime.rs` -> `runtime/manager.rs`, `config.rs` -> `config/validate.rs`, `api/mod.rs` -> `api/routes.rs`), moving tests with the code. Re-locate by symbol every symbol this plan names (`validate_accelerators`, `tch_device`, `ModelManager::load_for`, `ModelAdmission::lane`, `ModelAdmission::set_device_gate`, `DeviceGate::acquire`, `Lane::admit_forward`, `Lane::batcher`, `ReadinessTable::register`, `order::ACCELERATOR`, `device_row_ceiling`, the slot summary struct behind `/models`) and record the current lines in the proof log. Record, for every row of the hook table in "Composition rules", whether the plan 2 symbol exists with exactly the spelling shown; a row marked YES that is absent or spelled differently stops the run (the plan is NOT done) because plan 2 is a preflight dependency, while the NO rows are added by Task 7.
- **Interfaces:** none new; behaviour unchanged.
- [ ] Measure, write the extraction guard test -> FAIL for files above 460 -> extract -> PASS; `cargo test -j 2` unchanged.
- Commit `refactor(engine): make room for the cuda path`.
- **Acceptance:** prerequisite of every later task; NFR-5.

### Task 1: Spike on provisioning and linkage (Q1 to Q3)
- **Tests:** `engine-py/tests/test_provision_libtorch.py` (variant selection, digest check, path-escape refusal stay green).
- **Modifies:** `provision_libtorch.py` (`--variant cpu|cu132`, resolves the `+cu132` wheel and each pinned dependency wheel from `requires_dist`, verifies SHA-256, extracts into one tree, prints `LIBTORCH` and `LD_LIBRARY_PATH`). **Creates:** a temporary hosted-runner workflow run (the `cuda-linked-nogpu` job, kept).
- **Interfaces:** `def select_wheels(index: dict, variant: str) -> list[tuple[str, str]]`; `def provision(dest: Path, variant: str) -> dict[str, str]`.
- [ ] Tests for `select_wheels("cu132")` (names, digests) -> FAIL -> implement -> PASS.
- [ ] On an ubuntu hosted runner (no GPU): provision cu132; **Q1** does `cargo build --features torchscript` link against it with `LIBTORCH` set and `tch/download-libtorch` still on (the macOS precedent says yes); **Q2** does `shim.cpp` compile with `c10/cuda/CUDACachingAllocator.h` given the extracted CUDA include directory; **Q3** does the binary start, and does `tch::Cuda::is_available()` return false with no driver installed; written answers in the proof log.
- Any "no" stops the run and the plan is NOT done; no alternative is pre-built.
- Commit `build(engine): provision the cu132 libtorch wheel set for CUDA builds`.
- **Acceptance:** Q1 to Q3 recorded; prerequisite of H1, H2, F3.

### Task 2: GPU spike (Q4 to Q8), runs on the GPU host after preflight
- **Tests:** `torviello-bench/benchmarks/tests/test_gpu_oracle.py` (the oracle helpers: greedy placement restating FR-5, floor clamp, hog process launcher, known-size allocator, fixed-duration model builder and `D_MIN` calibrator); each spike question has a recorded-answer schema checked by the test.
- **Creates:** `gpu_oracle.py` (helpers above), `evaluations/reports/2026-12-10-cuda-gpu/spike.json`.
- [ ] **Q4** with all device memory held by another process, does `Tensor::f_ones([2], (Kind::Float, Device::Cuda(0)))` return `Err(TchError)` rather than aborting the process.
- [ ] **Q5** (finding 36: is the hog a real fault for RESIDENT models?). Load a warmed ResNet-152 on GPU 1; a second process takes all but 64 MiB; send 10 tensor-route requests of 256 rows; record how many return a libtorch device-class error (the real message strings are saved as data for `T-GPU-FLT-1`). Answer "yes" iff at least 3 consecutive requests fail with a device-class fault within 10 s. If "no", Fault B is the H18 fault (pre-registered above); nothing is improvised.
- [ ] **Q6** (finding 38) measure `r_light` (CPU build, lightest bundled image-classify demo model, ResNet-18 JPEG fixture, 128 clients, median of 3) and `R_cpu` (best tuned CPU config for ResNet-18, 32 clients), compute `B = r_light / R_cpu` and `T_SPEEDUP_FLOOR = clamp(0.70 x B, 2.0, 5.0)`; write both into `spike.json` BEFORE any GPU throughput run. If `0.70 x B < 2.0` the run stops: H6 BLOCKED, plan NOT done.
- [ ] **Q7** does the engine's tensor route accept a 256-row first dimension for ResNet-152 (needed by Fault A and H18)? "no" stops the run.
- [ ] **Q8** (the per-forward cap needs an oracle that can fail) build with `gpu_oracle.py` a TorchScript model whose forward takes a fixed time on the device (calibrated to between 20 and 50 ms, for 1 row and for a 16-row input) and run it from a SEPARATE PyTorch process, alone and from 2 threads at once. Record `D_MIN` and `D_MIN(16)` (median of 200 alone) and whether two concurrent forwards complete in under `1.3 x D_MIN`. Answer "yes" iff they do (the forwards overlap, so a gate that is skipped is visible). "no" means H19 cannot be judged: the run stops, BLOCKED, plan NOT done.
- Commit `test(bench): record the gpu spike answers and derive the speedup floor`.
- **Acceptance:** Q4 to Q8 recorded; H6 (floor written before any GPU run); prerequisite of H2, H18, H19, F4, F13, F19, F23.

### Task 3: Planner, config (`config/gpu.rs`), errors, contract enums
- **Tests:** extend `tests/unit/device_policy.rs` and `src/runtime/device.rs` tests: cuda first among wanted; `compiled` lists `cuda`; reason codes for cuda; `fail` refuses with `requested="cuda"`; `gpu_devices` partial availability (F12); CPU decision serializes byte-identically (no `devices` key). `src/config/gpu_tests.rs`: every `gpu_*` default, bound and env (T-GPU-CFG-1..4); the shipped `config/gpu.toml` parses, validates, and F22's shape is rejected (T-GPU-CFG-5); the file-key set and the repeat-list documented for replacement (T-GPU-CFG-6); `accelerators.cuda=true` valid, `rocm` still rejected in `src/config/tests.rs`. `error.rs`: `DeviceMemoryExceeded` status 409, code, problem type. `test_config_schema.rs`: new keys in `schema.json`.
- **Creates:** `config/gpu.rs`, `config/gpu.toml`. **Modifies:** `device.rs` (`DeviceSupport.cuda`, `decide` order and partial-device rule), `config.rs` (one `gpu: GpuConfig` field, one `gpu.validate()` call, `validate_accelerators` no longer lists cuda) and `access.rs`, `error.rs`, `services/engine/api/contracts/schema.json`, `contracts/openapi.yaml` and `AcceleratorDecision.schema.json` (enums plus optional `devices`), `Cargo.toml` (`cuda = ["torchscript", "freeze-shim"]`).
- **Interfaces:** `pub struct GpuDeviceInfo { pub index: usize, pub device_name_class: &'static str, pub memory_total_mib: u64 }`; `DeviceDecision.devices: Vec<GpuDeviceInfo>` with `skip_serializing_if = "Vec::is_empty"`; `pub struct GpuConfig { pub devices: Vec<usize>, pub permits_per_device: usize, pub permit_wait_ms: u64, pub batch_max: usize, pub memory_headroom_mib: u64, pub load_factor_permille: u64, pub sample_interval_ms: u64, pub recovery_probe_s: u64, pub pinned_transfer: bool }` with `impl GpuConfig { pub(super) fn assemble(file: FileGpu) -> AppResult<Self>; pub fn validate(&self) -> AppResult<()> }`.
- [ ] Add tests -> FAIL -> implement -> PASS (`cargo test -j 2 --test device_policy --test config_schema`, then the crate's unit tests).
- Commit `feat(engine): plan the cuda accelerator and its configuration`.
- **Acceptance:** H1 (planner half), H12 (golden bytes), F5, F6, F12, F22.

### Task 4: Memory sampling, admission, placement, fault classification, health (pure)
- **Tests:** the `*_tests.rs` files of `gpu/` (names in Part 2), built from captured real `nvidia-smi` output stored as test data (captured on the GPU host in Task 12 and committed in this task as the table of rows; until then the table is written from the documented CSV format and re-checked against the real capture in Task 12, and the task is not closed before that check). `placement_tests.rs` includes the unequal set of H10 with sizes in bytes and an expected placement computed by hand (T-GPU-PLC-4), and the error strings from Q5 in `fault_tests.rs`.
- **Creates:** `smi.rs`, `sampler.rs`, `admission.rs`, `placement.rs`, `fault.rs`, `health.rs`, `gpu/mod.rs`.
- **Interfaces:**
  - `pub struct GpuSnapshot { pub index: usize, pub total_mib: u64, pub used_mib: u64, pub util_percent: u8, pub taken_at: Instant }`
  - `pub fn parse_smi(csv: &str, now: Instant) -> Result<Vec<GpuSnapshot>, SmiError>`
  - `pub fn need_mib(size_bytes: u64, factor_permille: u64, fp16: bool) -> u64`
  - `pub fn admit_load(s: &GpuSnapshot, reserved_mib: u64, headroom_mib: u64, need_mib: u64, now: Instant, max_age: Duration) -> Result<(), LoadRefusal>`
  - `pub fn place(devices: &[DeviceLoad], need_mib: u64, pin: Option<usize>) -> Result<usize, LoadRefusal>`
  - `pub fn classify_device_error(message: &str) -> Option<DeviceFault>`
  - `pub struct DeviceHealth { .. }` with `fn record(&mut self, fault: Option<DeviceFault>, now: Instant) -> Transition`, `fn due_for_probe(&self, now: Instant) -> bool`.
- [ ] Add tests -> FAIL -> implement -> PASS.
- Commit `feat(engine): add pure gpu admission, placement and health logic`.
- **Acceptance:** H8 (arithmetic), H10 (pure half), H15 (parser half), H18 (state machine), F7, F8, F15, F18 (parser mutation target), F20 (placement mutation target).

### Task 5: Probe that executes, plus the fleet
- **Tests:** `probe_cuda_tests.rs`, `tests/unit/probe.rs` extended: `exec_ops(Device::Cpu)` returns the exact sum and conv value (the same function the CUDA path calls); a wrong sum, an error, and an absent device each map to the right `ProbeError`; `Backend::Cuda.compiled()` is false off Linux; `support_from` unchanged for existing backends.
- **Creates:** `probe_cuda.rs`. **Modifies:** `probe.rs` (`Backend::Cuda` arm, `probe()` adds `cuda`).
- **Interfaces:** `pub fn exec_ops(device: tch::Device) -> Result<(), tch::TchError>`; `pub fn probe_cuda(wanted: &[usize]) -> GpuFleet`; `pub struct GpuFleet { pub devices: Vec<Result<ProbeInfo, ProbeError>> }`.
- [ ] Add tests -> FAIL -> implement -> PASS. Mirror the `probe.rs` rule: `Cuda::is_available()` only gates, the ops prove (ENG-RULE-005).
- Commit `feat(engine): probe cuda devices by executing real ops`.
- **Acceptance:** H1, H2, F1, F2, F3, F4, F5.

### Task 6: Device-correct loading, FP16, pinned transfer, strict FP32, unload
- **Tests:** `transfer_tests.rs` (precision cast to half and back is within the bound on CPU kind `Half`; pinned and blocking results bit-equal on `Device::Cpu` where `pin_memory` is a no-op path of the same function), `torchscript_tests.rs` (device index in `Runtime::device()` as `cuda:<i>`; `precision()` reported truthfully), `loader` refusal tests (F10, F11), shim test `cuda_alloc.rs` (`empty_cache` returns `Ok(false)` on a CPU libtorch, `strict_fp32` likewise), `unsafe_guard.rs` still green.
- **Creates:** `gpu/transfer.rs`. **Modifies:** `torchscript.rs` (`tch_device` takes the placed index, `load_module` casts with the model's `Kind`, `infer` uses `transfer::to_device_input`), `loader.rs`, `runtime/manager.rs` or `runtime.rs` (module hooks only), `model.rs` (registry `precision`, `gpu_device`), shim `shim.cpp`, `build.rs` (link `c10_cuda` only when the lib exists; add the CUDA include dir from `CUDA_INCLUDE`), `src/lib.rs` (`cuda_empty_cache`, `cuda_strict_fp32`, each with a `// SAFETY:` comment).
- **Interfaces:** `pub fn to_device_input(t: tch::Tensor, device: tch::Device, pinned: bool) -> Result<tch::Tensor, tch::TchError>`; `pub fn empty_cache(device: tch::Device) -> bool`; `pub fn strict_fp32() -> Result<bool, ShimError>`; `Runtime::precision(&self) -> &'static str`.
- [ ] Add tests -> FAIL -> implement -> PASS (local, CPU libtorch).
- Commit `feat(engine): run models on cuda in fp32 or opt-in fp16 with pinned transfer`.
- **Acceptance:** H3, H4, H5, H9 (code half: `empty_cache` on unload), H11 (code half), F10, F11, F14.

### Task 7: Stage-7 device gate (per forward), row ceilings, placement, health wiring, the readiness row
- **Tests:** `permits_tests.rs` (one pool per device; the cap holds for concurrent `acquire` calls; a permit is one forward: a 16-row batch takes one; a wait beyond `gpu_permit_wait_ms` sheds with the existing 429 body; the `Hold` drop frees the permit and the lane's permit is released after it; a degraded device answers 503 at once; no pool exists on a CPU decision), `ceiling_tests.rs` (`device_row_ceiling` is 64 for CPU and 256 for CUDA; hint 257 on CUDA and hint 65 on CPU refused; a hint above the permit count is ACCEPTED; a CUDA model without hint gets `gpu_batch_max`), `install_tests.rs` (T-GPU-INS-1 `install` calls `set_device_gate` once and a second `install` is refused with `InvalidInput`; T-GPU-INS-2 `Placement::place` records the device, sets the batcher's row ceiling to 256 and the slot's `device` to `cuda:<i>`; T-GPU-INS-3 every unload path calls `release`, which calls `empty_cache` after the last reference drops and frees the reservation; T-GPU-INS-4 with a `cpu` decision no gate, no row and no placement is installed), `manager_tests.rs` (a load that does not fit is refused, residents untouched; reservation released on refusal and on unload; concurrent loads cannot both pass the same free memory; a refusal never moves device health; a batcher is created and dropped per model, never per device: the test counts batchers against loaded models), `batch_tests.rs` (`set_row_ceiling` bounds the next batch by `min(hint, ceiling)`; a gate error in `flush` answers the rows of that attempt with the same error), `tests/unit/readiness.rs` (the combined table has exactly one P5 row at `order::ACCELERATOR`; `fail` never reaches ready; `cpu` is ready with the fallback; a degraded device does not flip readiness), `pool_tests.rs` unchanged cases stay green.
- **Creates:** `gpu/permits.rs`, `gpu/ceiling.rs`, `gpu/install.rs`. **Modifies:** `runtime/manager.rs` (`Placement`, `PlacedOn`, `set_placement`; `load_for` and every unload path call `place` and `release`), `runtime/batch.rs` (`Batcher::set_row_ceiling`; `flush` gate-error path), the slot summary struct behind `/models` (`device: String`), `loader.rs` and `torchscript.rs` (the fault sink). It does NOT edit `admission.rs` or `readiness.rs`.
- **Interfaces:**
  - `pub struct DevicePermits { .. }` with `pub fn from_config(config: &GpuConfig, fleet: &GpuFleet, placements: Arc<Placements>) -> Self`, `pub fn in_flight(&self, device: usize) -> usize`; `impl DeviceGate for DevicePermits { fn acquire<'a>(&'a self, model_id: &'a str) -> GateFuture<'a> }` (resolves the model's device through `Placements`, waits at most `gpu_permit_wait_ms`, returns `Hold::new(permit)`).
  - `pub struct Placements { .. }` with `pub fn set(&self, model_id: &str, device: usize)`, `pub fn get(&self, model_id: &str) -> Option<usize>`, `pub fn clear(&self, model_id: &str)`.
  - `pub trait Placement: Send + Sync { fn place(&self, model_id: &str, size_bytes: u64, pin: Option<usize>) -> AppResult<PlacedOn>; fn release(&self, model_id: &str); }`, `pub struct PlacedOn { pub device: tch::Device, pub reservation_mib: u64 }`, `impl ModelManager { pub fn set_placement(&mut self, p: Arc<dyn Placement>) -> AppResult<()> }` (in `runtime/manager.rs`).
  - `impl Batcher { pub fn set_row_ceiling(&self, rows: usize) }` (in `runtime/batch.rs`); `pub fn device_row_ceiling(device: &tch::Device) -> usize` (plan 1's function, CUDA arm added); `pub fn validate_batch_hint(hint: Option<usize>, device: &tch::Device, default: usize) -> AppResult<usize>`.
  - `pub struct AcceleratorRow { .. }` with `impl ReadinessCheck for AcceleratorRow { fn id(&self) -> &'static str { "accelerator" } fn check<'a>(&'a self, state: &'a AppState) -> CheckFuture<'a> }`; `pub fn install(admission: &mut ModelAdmission, readiness: &mut ReadinessTable, models: &mut ModelManager, config: &GpuConfig, fleet: &GpuFleet) -> AppResult<()>` (no-op `Ok(())` for a `cpu` decision).
- [ ] Add tests -> FAIL -> implement -> PASS.
- Commit `feat(engine): install the per-forward device gate, placement and accelerator row on plan 2's hooks`.
- **Acceptance:** H8, H10, H11, H18, H19, H20, F9, F13, F16, F19, F23.

### Task 8: Observability and event tests
- **Tests:** `tests/contract/test_metrics.rs` (series exist only for a `cuda` decision, are bounded to 16 devices, histogram buckets, `gpu_permits_total` and `gpu_permit_shed_total`), the log-event tests T-GPU-LOG-1..11 (each event is emitted once with exactly its fields, no raw strings, limiter honoured), `tests/integration/test_logging.rs` redaction case.
- **Modifies:** `observability.rs` (gauges in `observability/gpu.rs`), `plan.rs` (per-device `accelerator_probe`), `contracts/events/catalog.yaml` (`engine.gpu_degraded`, `engine.gpu_recovered`, `engine.gpu_permit_shed`, mirroring `engine.degraded`), regenerate with `contracts.py generate`.
- [ ] Add tests -> FAIL -> implement -> PASS; `contracts.py check` green.
- Commit `feat(engine): per-gpu metrics and accelerator events`.
- **Acceptance:** H15 (code half), H12(c), H19 (the `gpu_in_flight` and `gpu_permit_shed_total` series half).

### Task 9: Contracts, specs, docs
- **Modifies:** `openapi.yaml` and `AcceleratorDecision.schema.json` (done in Task 3, verified here), ENG-026 PORT-01.03 support-matrix row, `BACKEND_MATRIX.md` (cuda row stays `compile-only` until the evidence lands, then states the GPU model, driver, wheel and date; the readiness row; the replacement rule for `gpu.toml`; the limits L1 to L5 with their ticket ids), `backend-selection.feature` and `system-introspection.feature` scenarios, `AC-ENG-*.md` check text, the claim lint, runbook paragraph.
- **Tests:** `contracts.py check`, `status_tester.py`, enforcer pytest, docs guard.
- [ ] Update, run the gates.
- Commit `docs(engine): specify the cuda accelerator, its matrix row and runbook`.
- **Acceptance:** H14 (claims), H20 (docs table), F6.

### Task 10: Build, image, packaging, hosted CI
- **Tests:** extend `tests/test_ci_accelerators.py` (cuda in `accelerator-build` and `clean-build`; job `cuda-linked-nogpu`; `gpu-verify.yml` triggers and job names; release gate), `test_build_profile.rs` (profile `cuda` features, image args, `TORCH_CONFIG` path inside the image), `torviello_package.py validate`, `T-GPU-CFG-5` (shipped `gpu.toml` starts the engine on the hosted CPU runner with `TORCH_ACCELERATOR_FALLBACK=cpu`).
- **Creates:** `containers/Dockerfile.cuda`, `.github/workflows/gpu-verify.yml`. **Modifies:** `packaging.toml` (`[profiles.cuda]`, `features = ["cuda"]`, cache notes for the provisioned libs), `ci.yml` (matrix entry `cuda` on ubuntu with the CPU libtorch; job `cuda-linked-nogpu` using the cu132 set and `actions/cache` keyed on the script hash; runs the refusal tests H1(b)), `release.yml` (gate), `accelerator-bench.yml` (profile `cuda`, `runs-on: [self-hosted, accel-isolated, cuda]`).
- [ ] Add guard tests -> FAIL -> implement -> PASS; push only with owner approval, then `gh pr checks` until green.
- Commit `ci(engine): build the cuda profile, prove refusals without a gpu, add the gpu lane`.
- **Acceptance:** H1(b), H12(a), H13, H14, F3, F6.

### Task 11: GPU test harness and oracles
- **Creates:** `tests/gpu/` Rust integration tests (Part 2), `torviello-bench/benchmarks/benchlib/gpu_preflight.py`, the rest of `gpu_oracle.py` (PyTorch CPU reference outputs, `pynvml` watcher process, known-size allocator process, hog process, greedy placement oracle, TorchScript exports of ResNet-50, ResNet-152, ViT-B/16), `budgets/classify-cuda.json` (`frozen: false`, null thresholds, `parity_max_abs_diff_max: 1e-4`, `quality_accuracy_min: 1.0`, `pinned_default: null`), the GPU variants of the four contenders' launch settings, `device.py` axis `cuda` (VRAM via `nvidia-smi`), `[[test]]` entries in `Cargo.toml`.
- **Tests:** `test_gpu_preflight.py` (each missing item produces its line and exit 1, including a limit without a ticket id), `test_device.py` (cuda refuses without `ACCEL_ISOLATED=1`), `test_gpu_oracle.py`, `test_budget_accel.py`.
- [ ] Add Python tests -> FAIL -> implement -> PASS (laptop). Write the GPU tests so they compile (`cargo check --features cuda --tests`, CPU libtorch) but run only on the runner.
- Commit `test(engine): add the gpu parity, memory, scaling and multi-gpu harness`.
- **Acceptance:** prerequisite of H2, H3, H4, H5, H6, H7, H8, H9, H10, H11, H15, H16, H17, H18, H19, F17, F21; H7 (GPU launch settings of the four contenders), H16 (mutation harness for F14, F18, F20, F23), H17 (scaling harness with F21).

### Task 12: First GPU run, freeze, prove
- [ ] Preflight passes (else BLOCKED, stop, NOT done). Provision the host. Capture real `nvidia-smi` CSV and check the parser fixtures from Task 4 against it (fix the fixtures, never the bound).
- [ ] Measure `T_NOISE` (7 CPU baseline runs of the pre-change binary, `T_GPU_AA` gate) before any other measurement; freeze inside [3%, 5%]; a baseline noisier than 5% voids and repeats.
- [ ] Run `gpu-verify` (H1, H2, H3, H4, H5, H8, H9, H10, H11, H15, H18, H19, H20, F1 to F13, F15 to F17, F19, F22); run F14, F18, F20, F23 as mutations (commit first, copy to the scratchpad, never checkout after a mutation); then the accelerator bench: selection round for the fastest rival, A/A gate, 7 timed paired runs with `--bootstrap` once to freeze `classify-cuda.json`; judge H6 against the floor written in Task 2.
- [ ] Run the multi-GPU job (H10 placement, H17 scaling with F21, H18). Record run ids, `pynvml` captures and the PyTorch oracle outputs in the proof log. Update the `BACKEND_MATRIX.md` cuda row to `executed on <GPU> / <driver> / <date>`; if Fault B was used, the row says so.
- [ ] Final gates: clippy on 1.96.1 and 1.100.1, fmt, all tests with `--all-features`, coverage, `contracts.py check`, enforcer suite, `gh pr checks` green.
- Commit `docs(bench): record the first cuda gpu campaign and freeze its thresholds`.
- **Acceptance:** H1, H2, H3, H4, H5, H6, H7, H8, H9, H10, H11, H12, H13, H14, H15, H16, H17, H18, H19, H20; F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23.

## Rollout and rollback

Feature `cuda` is off by default (not in `default`, not in `full`); `accelerators.cuda` defaults to false; the CPU image and `engine`/`full` profiles are untouched. Rollout: ship the `cuda` profile and the `-cuda13` image tag only; operators opt in with the image's default `config/gpu.toml` or a full replacement file. Observable rollback triggers: `/health/ready` `selected != cuda` on a GPU image; `gpu_device_state{state="degraded"}` for 1 minute; `rate(gpu_load_refused_total) > 0` after a deploy; `gpu_in_flight / gpu_permits_total > 0.9`; error ratio above the CPU baseline. Rollback: set `accelerators.cuda=false` and restart (the engine then behaves as the CPU build, proven by H12), or deploy the CPU image tag; both are one command. Hand-offs outside the repo, with owner and exact content: (1) owner or platform: the ephemeral runner image (driver, Docker, NVIDIA toolkit, runner agent) and the cloud account (P1, P3); (2) owner: ruleset requiring `gpu-verify`, `gpu-verify-multi`, `cuda-linked-nogpu` (P4); (3) plan 4: the values keys `gpu.driverCapabilities`, `engine.configFile`, `engine.acceleratorFallback`, `scheduling.*`, `resources.extraLimits`, `image.repository`, `image.tag` (already contracted in its table C5, rendering tests T-K8S-09, T-K8S-65); (4) plan 2: the hook symbols in the "Hooks" table of the composition rules (`DeviceGate`, `set_device_gate`, `Hold`, `Lane::{admit_forward, prepare, batcher}`, `ReadinessTable::register`, `order::ACCELERATOR`, `CheckOutcome`) must keep their spelling; (5) monitoring owner: the five alert rules.

## Could not verify (stated, not hidden)

- The CUDA 13 minimum driver (R580 or newer) and the minimum GPU architecture of the cu132 wheel were not re-read from NVIDIA or PyTorch release notes in this session; the preflight prints them and Task 12 records the measured floor.
- Whether `cargo build` links tch 0.27 cleanly against the provisioned wheel set (Q1), whether the shim compiles with CUDA headers (Q2) and whether the CUDA-linked binary starts without a driver (Q3) are spike questions, not facts.
- Plan 2 and plan 4 are written, not yet built: the hook symbols of the "Hooks" table and plan 4's value names are read from their plan documents, and Task 0 re-locates them in the real tree.
- GPU throughput numbers (the floor in [2.0, 5.0], 1.20x, 1.8x scaling) are hypotheses; nothing GPU was run for this plan. The relation `B` about `(d + f) / d` is arithmetic, not a measurement.

# Part 2: test specification

Inline tests are `src/runtime/gpu/<name>_tests.rs` and `src/config/gpu_tests.rs`; integration tests are registered in `Cargo.toml` as `[[test]]` with the paths shown.

## `src/config/gpu_tests.rs`
- `T-GPU-CFG-1 defaults_are_the_documented_values`: every `gpu_*` default of D7, `gpu_pinned_transfer` false.
- `T-GPU-CFG-2 bounds_are_enforced`: `gpu_sample_interval_ms` 249 rejected, `gpu_batch_max` 0 and 257 rejected, `gpu_permits_per_device` 0 means default 8 and 257 is rejected, `gpu_permit_wait_ms` 0 rejected.
- `T-GPU-CFG-3 gpu_devices_env_parses_a_comma_list`.
- `T-GPU-CFG-4 gpu_keys_are_file_keys_except_gpu_devices`: no other `TORCH_GPU_*` env name exists.
- `T-GPU-CFG-5 shipped_gpu_toml_validates_and_the_engine_starts` (X5): load `config/gpu.toml`, `Config::validate` passes; with `TORCH_CONFIG` pointing at it and `TORCH_ACCELERATOR_FALLBACK=cpu` the real binary starts on a CPU host and `/health/ready` is 200; the same file with `inference_prepare_slots=0` (F22) fails validation, exit 2; a guard reads `budgets/classify-cuda.json` `pinned_default` and asserts it equals the file's `gpu_pinned_transfer` once set.
- `T-GPU-CFG-6 replacement_rule_is_documented_and_chart_compatible`: every key of `gpu.toml` appears in the `BACKEND_MATRIX.md` repeat-list and is a file key plan 4's `engine.configFile` may carry.

## `src/runtime/gpu/smi_tests.rs`
- `T-GPU-SMI-1 parses_one_row_per_gpu`: a 2-GPU CSV (`index,memory.total,memory.used,utilization.gpu`, `--format=csv,noheader,nounits`) gives 2 snapshots with exact MiB values.
- `T-GPU-SMI-2 rejects_malformed_rows`: a missing column, a non-number, and an empty body give `SmiError::Parse`; none panics.
- `T-GPU-SMI-3 ignores_devices_beyond_sixteen`: 18 rows give 16 snapshots (NFR-6).

## `sampler_tests.rs`
- `T-GPU-SAM-1 a_missing_binary_is_the_fault_path`: pointing the command at a name that does not exist returns `SamplerError::SmiMissing` and emits `gpu_sampler_failed` once.
- `T-GPU-SAM-2 a_snapshot_older_than_three_intervals_is_stale`: `fresh(snapshot, now)` false at `3 x interval + 1 ms`, true at `3 x interval`.
- `T-GPU-SAM-3 the_failure_event_is_limited_to_one_per_minute`.

## `admission_tests.rs`
- `T-GPU-ADM-1 refuses_when_free_minus_reserved_minus_headroom_is_below_need`: table with boundary rows (`need` exactly fits -> Ok; one MiB less -> `InsufficientMemory`).
- `T-GPU-ADM-2 need_mib_rounds_up_and_halves_the_weights_share_for_fp16`: sizes 1 byte, 2^20, 2^20+1; factor 2000 and 0; fp16 true/false.
- `T-GPU-ADM-3 a_reservation_blocks_a_concurrent_load_and_is_released_on_refusal_and_unload`: two threads, one wins.
- `T-GPU-ADM-4 a_stale_or_missing_snapshot_is_memory_unknown`.

## `placement_tests.rs`
- `T-GPU-PLC-1 four_equal_models_on_two_devices_land_two_and_two`.
- `T-GPU-PLC-2 ties_break_by_in_flight_then_index`; a degraded device is never chosen.
- `T-GPU-PLC-3 a_pin_that_cannot_admit_refuses_instead_of_moving`.
- `T-GPU-PLC-4 unequal_models_place_by_reserved_fraction_not_by_count`: sizes 230, 340, 100, 45 MB in the H10 load order on two equal devices give `{230, 100, 45}` on device 0 and `{340}` on device 1 (hand-computed in the test), and the same table under a round-robin implementation (kept in the test as the negative control) gives a different answer, so the test can fail.

## `fault_tests.rs`, `health_tests.rs`
- `T-GPU-FLT-1 classifies_oom_and_device_errors_from_real_libtorch_messages` (strings captured by spike Q5 and from F9, committed as data); `T-GPU-FLT-2 unknown_messages_are_not_device_faults` (an invalid-input error never degrades a device).
- `T-GPU-HLT-1 three_consecutive_faults_degrade_one_success_resets`; `T-GPU-HLT-2 recovery_requires_a_passing_probe_after_the_interval`; `T-GPU-HLT-3 transitions_emit_degraded_and_recovered_events_with_down_ms`.

## `permits_tests.rs`, `ceiling_tests.rs`, `transfer_tests.rs`, `probe_cuda_tests.rs`
- `T-GPU-PERM-1 each_device_has_its_own_permits_and_the_cap_holds_per_forward`: K tasks hold permits, the K+1th waits; a 16-row batch takes exactly one permit; the pool of device 1 is unaffected by device 0 being full. `-2 a_wait_beyond_gpu_permit_wait_ms_sheds_with_the_existing_429`: a batched lane through the real `flush` answers the rows of the failed attempt with that 429 (pins the `flush` gate-error path); a degraded device answers 503 at once. `-3 hold_drop_releases_before_the_lane_permit_and_no_pool_on_a_cpu_decision` (also: the number of batchers equals the number of loaded models, never the number of devices; a skipped gate is not possible to construct without `Hold::none()`).
- `T-GPU-CEIL-1 cpu_ceiling_is_64_and_cuda_is_256`, `-2 a_hint_above_the_ceiling_is_refused_a_hint_above_the_permits_is_accepted_and_a_missing_hint_uses_gpu_batch_max`, `-3 batcher_rows_never_mix_models_or_devices`.
- `install_tests.rs`: `T-GPU-INS-1 install_sets_the_gate_once_and_registers_one_row_at_order_30`, `-2 place_records_the_device_sets_the_batcher_ceiling_and_the_slot_device`, `-3 every_unload_path_releases_and_empties_the_cache`, `-4 a_cpu_decision_installs_nothing`.
- `T-GPU-XFR-1 pinned_and_blocking_inputs_are_bit_equal` (run on `Device::Cpu`), `-2 half_round_trip_is_within_1e-2`, `-3 empty_cache_is_false_without_a_cuda_allocator`, `-4 strict_fp32_is_idempotent`.
- `T-GPU-PRB-1 exec_ops_proves_sum_and_conv_values` (on `Device::Cpu`), `-2 a_wrong_value_is_execution_failed_not_present`, `-3 cuda_is_not_compiled_off_linux`.

## `tests/unit/device_policy.rs` (extended), `tests/unit/readiness.rs`
- `T-GPU-POL-1 cuda_is_preferred_over_metal_and_vulkan`; `-2 fail_refuses_with_requested_cuda_and_each_reason`; `-3 partial_device_list_follows_policy` (F12); `-4 cpu_decision_json_has_no_devices_key`.
- `T-GPU-RDY-1 p5_adds_exactly_one_readiness_row`: fail never reaches ready (exit 2, no listener), cpu is ready with `fallback_reason`, a degraded device does not change readiness; the row list of the combined table equals plan 2's rows, plan 3's row and one P5 row.

## `observability/gpu_tests.rs`, event tests
- `T-GPU-LOG-1..11`: one test per event row of the table (each exactly its fields, redaction, limiter); `T-GPU-MET-1..5` in `tests/contract/test_metrics.rs`: series absent on CPU (1), bounded to 16 devices (2), histogram buckets (3), `gpu_permits_total` equals the configured size (4), `gpu_permit_shed_total` increments on a shed (5).

## `tests/integration/test_gpu_startup.rs` (`[[test]] name = "gpu_startup"`, runs on hosted CPU runners with the cuda feature, no `required-features` beyond `cuda`)
- `T-GPU-START-1 cpu_policy_without_a_device_serves_on_cpu` (F2 and F3 on CPU hosts, 20 starts, asserts selected, reason, classify result).
- `T-GPU-START-2 fail_policy_without_a_device_exits_2_with_accelerator_refused` (F1, F3, F5, 20 starts, asserts exit code, event, no listener, and that `/health/ready` is never answered while the process lives).
- `T-GPU-START-3 an_unlisted_feature_build_reports_not_compiled` (F6).

## `tests/gpu/` (all `#![cfg(feature = "cuda")]`, `required-features = ["cuda"]`, executed only by `gpu-verify.yml`; a missing GPU makes `gpu_preflight.py` fail the job before any test, never a skip)
- `tests/gpu/spike.rs` (`gpu_spike`): `T-GPU-SPK-3 fixed_duration_model_overlaps_and_d_min_is_recorded` (Q8: reads `spike.json`, requires `D_MIN` in [20, 50] ms and two concurrent forwards under `1.3 x D_MIN`, else H19 is BLOCKED); `T-GPU-SPK-1 decode_http_bound_and_floor_are_recorded_before_the_gpu_run` (reads `spike.json`, recomputes `clamp(0.70 x r_light / R_cpu, 2.0, 5.0)` and fails if the stored floor differs or the file is newer than any H6 result); `T-GPU-SPK-2 hog_faults_resident_models_or_fault_b_is_selected` (Q5 answer is consistent with the fault the H18 test uses).
- `tests/gpu/parity.rs` (`[[test]] name = "gpu_parity"`): `T-GPU-PAR-1 fp32_matches_cpu_and_pytorch_within_1e_4` (7 models, 1,000 inputs; reads reference outputs produced by `gpu_oracle.py`, digest-checked before use, F17); `T-GPU-PAR-2 fp16_is_within_1e_2_and_top1_999`; `T-GPU-PAR-3 fp16_uses_at_most_sixty_percent_of_fp32_memory` (memory read by a separate NVML process).
- `tests/gpu/probe.rs` (`gpu_probe`): `T-GPU-DEV-1 every_visible_device_runs_the_probe_ops` (count equals `nvidia-smi -L`); `T-GPU-DEV-2 a_memory_hog_makes_the_probe_fail_while_is_available_is_true` (F4).
- `tests/gpu/memory.rs` (`gpu_memory`): `T-GPU-MEM-1 refusals_are_409_and_residents_keep_serving` (F7, F8, 1,000 attempts, no degraded transition); `T-GPU-MEM-2 real_oom_maps_to_the_same_refusal` (F9); `T-GPU-MEM-3 two_hundred_load_unload_cycles_return_memory` (H9, oracle is a separate `pynvml` process, B0 at most 1,536 MiB).
- `tests/gpu/multi.rs` (`gpu_multi`, 2-GPU job only): `T-GPU-MULTI-1 unequal_models_place_as_the_independent_oracle_says` (H10, F20 negative control run by the harness); `T-GPU-MULTI-2 a_faulted_device_takes_only_its_models_out_and_recovers` (H18, F13, Fault A or B as Q5 decided); `T-GPU-MULTI-3 two_gpus_scale_at_least_1_8x_with_an_aa_control` (H17: A/A control in [0.97, 1.03], GPU-bound precondition checked first, F21 pair, 5 runs, median >= 1.80 and every run >= 1.70, served per GPU within 10%).
- `tests/gpu/transfer.rs` (`gpu_transfer`): `T-GPU-PIN-1 pinned_results_are_bit_equal_and_earn_1_05_or_stay_off` (A/A gate, 7 paired runs, writes `pinned_default` to the budget file); `T-GPU-BATCH-1 batching_reaches_eight_rows_and_doubles_throughput`.
- `tests/gpu/permits.rs` (`gpu_permits`): `T-GPU-PERM-4 permits_cap_concurrent_forwards_as_seen_from_outside` (H19, F19, F23 negative control run by the harness): fixed-duration model under 4 ids on one GPU, 64 clients, K = 1, 2, 4, 5 runs each; asserts completions per second `<= T_CAP x K / D_MIN`, `rps(K=2)/rps(K=1) >= T_REACH`, 0 non-429 errors; then batching on with a 16-row hint: rows per second within `T_CAP x 2 x 16 / D_MIN(16)`; every response carries its own model's signature; hints 256 accepted, 257 refused (CUDA), 65 refused (CPU decision). The engine's `gpu_in_flight` is read only as a secondary check.
- `tests/gpu/metrics.rs` (`gpu_metrics`): `T-GPU-MET-6 memory_gauge_matches_an_independent_nvml_process_within_two_percent` (H15a); `T-GPU-MET-7 known_size_allocations_by_another_process_move_the_gauge_by_that_size` (H15b, 512, 2,048 and 8,192 MiB, F18 negative control); `T-GPU-MET-8 in_flight_counts_forwards_and_never_exceeds_the_permits`; `T-GPU-MET-9 utilization_proxy_tracks_load`; `T-GPU-MET-10 no_smi_fails_closed` (F15).

## Python (laptop and CI)
- `test_gpu_preflight.py`: `test_each_missing_item_prints_its_line_and_exits_1` (P1 to P9, including `TICKET-P5-1` to `TICKET-P5-5`), `test_no_gpu_host_is_blocked_not_skipped`.
- `test_gpu_oracle.py`: `test_greedy_placement_restates_fr5_and_differs_from_round_robin`, `test_floor_clamp_is_bounded_2_to_5`, `test_known_size_allocator_reports_its_size`, `test_fixed_duration_model_d_min_is_calibrated_and_overlap_is_checked`.
- `test_ci_accelerators.py`: `test_gpu_workflow_has_no_pull_request_trigger`, `test_cuda_is_in_the_compile_and_clean_build_matrices`, `test_release_requires_the_gpu_jobs`, `test_no_coverage_exclusions`.
- `test_provision_libtorch.py`: `test_cu132_selects_wheel_and_pinned_dependencies`, `test_digest_mismatch_is_refused`, `test_path_escape_is_refused`.
- `test_budget_accel.py`: `test_classify_cuda_budget_is_unfrozen_until_bootstrap`, `test_frozen_budget_is_never_rewritten`, `test_noise_band_is_clamped_to_3_and_5_percent`.
