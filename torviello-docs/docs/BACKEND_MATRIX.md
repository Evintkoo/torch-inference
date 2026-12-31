# Accelerator backend matrix

Copyright (c) 2026 Torviello.

Status as of 2026-12-30 (ticket 0003). One row per backend, one column per
element of the compatibility tuple required by PERF-04.01. We advertise a
backend only as far as the evidence column allows. Compiling is not support
(PERF-04 prohibited conditions).

| Backend | Build feature | Hardware generation | OS | Driver / runtime provider | Toolchain | Model format | Precision | Evidence |
|---|---|---|---|---|---|---|---|---|
| CPU, ONNX Runtime | `onnx` (in the downloads) | any | Linux x86_64, macOS aarch64, Windows x86_64 | ONNX Runtime through `ort` 2.0.0-rc.15, linked in | rustc stable | ONNX, every task | fp32 | Unit tests on every task, and the release workflow builds and verifies each package. No speed evidence. |
| CPU, libtorch | `torchscript` (source build) | any | Linux x86_64 and aarch64, macOS aarch64 | libtorch 2.15.0 via tch 0.27 | rustc stable | TorchScript, reference linear | fp32 | CI `performance-cpu` report, [2026-10-22](../../torviello-bench/evaluations/reports/2026-10-22-classify-cpu/summary.md) |
| Metal | `metal` | Apple M4 (tested); other Apple silicon unverified | macOS 26.6 (tested) | libtorch 2.15.0 MPS backend, class `libtorch_mps` | rustc 1.96.1 | TorchScript, loaded on the CPU then cast to fp32 on the device | fp32 | Executes: one-op probe, model load, and CPU parity within `T_PARITY` pass in unit and integration tests on a dev host. No performance evidence: BLOCKED, no isolated runner (ticket 0003). |
| Vulkan | `vulkan` | none tested | Linux (compile job on ubuntu-latest) | The official libtorch has no Vulkan backend, so the probe reports `device_unavailable`; a libtorch built from source with `USE_VULKAN=1` is required | rustc stable | TorchScript prepared for the Vulkan backend ([ADR 0005](adr/0005-vulkan-first-accelerator.md)) | fp32 | Compiles in CI only. Unsupported at runtime with the official libtorch (verified by inspecting libtorch 2.15.0 for macOS arm64 and Linux CPU). Not executed anywhere: no Vulkan host. |
| CUDA | none | none | none | none | none | none | none | unsupported: no provider |
| ROCm | none | none | none | none | none | none | none | unsupported: no provider |
| CoreML | `onnx` on macOS | Apple M4 (tested); other Apple silicon unverified | macOS 26.6 (tested) | CoreML provider of ONNX Runtime, class `onnxruntime_coreml` | rustc stable | ONNX image classifiers whose whole graph CoreML accepts | fp16 | Executes: one-op probe, model load, and ResNet-18 score parity within 0.01 of the CPU ([ADR 0009](adr/0009-coreml-for-onnx-classifiers.md)). No release evidence: measured on one development Mac only. |
| DirectML | none | none | none | none | none | none | none | unsupported: no provider |

Enabling an unsupported key in `[accelerators]` fails startup with
`model.backend_unavailable`.

## Selection and fallback

Selection is deterministic (PERF-04.03): the first enabled key in the order
`metal`, `vulkan`, `coreml` is requested; the engine selects it only if it is
compiled in and a one-op tensor runs on the device. `accelerator_fallback`
decides what happens otherwise:

- `cpu` (default): run on the CPU and report `fallback_reason` in
  `GET /health/ready` and the `accelerator_fallback` log.
- `fail`: refuse to start. Exit status 2 and an `accelerator_refused` log with
  the same reason code.

| `reason_code` | Meaning | Fix |
|---|---|---|
| `not_compiled` | The binary was built without the matching Cargo feature, or Metal or CoreML on a non-macOS target | Build with `--features metal`, `--features vulkan` or, for CoreML, `--features onnx` on a supported OS |
| `device_unavailable` | The feature is compiled but no device (or no backend in libtorch) exists | Check the host; for Vulkan use a libtorch built with `USE_VULKAN=1` |
| `device_exec_failed` | The device was reported present but a one-op tensor did not execute on it | Check the driver and libtorch install; the model is not touched |

## What readiness reports

`GET /health/ready` `accelerator` carries `requested`, `selected`, `compiled`,
`fallback_policy`, `device_name_class`, `driver_class`, `precision`, and
`memory_total_mib` when the host can state it. Values are class buckets
(`apple_silicon`, `libtorch_mps`, ...), never raw driver or device strings, and
they come from a one-op execution probe, not from a model run (PERF-04.02).
tch 0.27 has no MPS memory query: on Metal `memory_total_mib` is the host's
unified memory, the upper bound the device can address. Vulkan reports no
memory figure.

## Evidence rules

Accelerator numbers come only from the `accelerator-bench` workflow on isolated
self-hosted runners labelled `accel-isolated` and the profile (`metal` or
`vulkan`). Dev machines and hosted runners never produce them. One
exception ([ADR 0009](adr/0009-coreml-for-onnx-classifiers.md)): CoreML reports from the
owner's Mac may be recorded when they are labelled LOCAL-ONLY; they are not release evidence. Public text
states an accelerator number only with a link to a dated report. Without one,
the claim lint (`torviello-enforcer/tools/claims_lint.py`) fails.
