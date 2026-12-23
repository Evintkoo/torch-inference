# S2: other compute paths for the same ResNet-18 weights (ticket 0087)

Status: **output agreement measured; throughput and parallelism not measured** (`s2_compute.py bench` never ran).

Weights are seeded random (no pretrained checkpoint on disk), so top-1 agreement is a weak proxy: the FP32 median
top-1 margin is 0.118 logit. Images: the parity collector's 5 colours and the parity gate's 64 corpus images.
Reference: FP32 TorchScript. "log-score diff" is the `parity.py` metric (`T_PARITY = 1e-2`).
All rows ran on battery (numerical comparison, `s2-accuracy.jsonl`).

| path | top-1 (5 / 64) | max logit diff | max log-score diff | within T_PARITY |
|---|---|---|---|---|
| FP32 ONNX Runtime CPU | 5 / 64 | 3.1e-6 | 3.1e-6 | yes |
| INT8 ONNX Runtime (static QDQ, per channel) | 4 / 62 | 0.299 | 0.288 | **no** |
| INT8 torch FX (qnnpack) | 4 / 62 | 0.337 | 0.311 | **no** |
| CoreML MLProgram, CPU+ANE | 5 / 64 | 2.6e-6 | 2.6e-6 | yes |
| CoreML MLProgram, ALL | 5 / 64 | 2.9e-6 | 2.8e-6 | yes |
| CoreML NeuralNetwork, CPU+ANE | 5 / 64 | 4.5e-3 | 4.2e-3 | yes |
| torch MPS | 5 / 64 | 1.8e-6 | 1.8e-6 | yes |

## Did CoreML really run, or fall back to the CPU provider?

**It ran on the CoreML provider.** ONNX Runtime profiles (unique nodes by provider):

| arm | CoreML EP | CPU EP |
|---|---|---|
| MLProgram CPU+ANE | 2 partitions | 1 (`Flatten`) |
| MLProgram ALL | 2 partitions | 1 (`Flatten`) |
| NeuralNetwork CPU+ANE | 1 partition | 0 |

**Which hardware CoreML used is not visible.** The ~1e-6 match means the MLProgram arms computed in FP32. The Neural
Engine computes in FP16, so MLProgram CPU+ANE most likely ran on the CPU inside CoreML (inferred). The 4e-3 of the
NeuralNetwork arm is FP16-like, so it most likely used the ANE (inferred). Do not label the first two "ANE".

## Timing in hand

**Diagnostic only, not evidence**: on battery before the owner's approval, profiling on, 1 client, one session each,
69 calls, ran one after another (not interleaved). Gate passed at the start (load1 <= 20, busy <= 60 %); the exact
load was not recorded. No CPU baseline was timed the same way.

| arm | main partition median ms | second partition ms | `Flatten` ms |
|---|---|---|---|
| MLProgram CPU+ANE | 6.63 | 0.14 | 0.007 |
| MLProgram ALL | 4.51 | 0.08 | 0.005 |
| NeuralNetwork CPU+ANE | 0.86 | - | - |

The 0.86 ms is the lead worth measuring properly.

## Why MPS failed first

`Input type (MPSFloatType) and weight type (torch.FloatTensor) should be the same`. The `resnet18.pt` asset has
0 parameters and an empty state dict: its weights are graph constants, so `module.to("mps")` moves nothing.
`torch.jit.load(..., map_location="mps")` works (table row above). The first failure is the `"failed": 1` row.

**Inferred, not run in Rust:** the engine loads on CPU and then calls `module.to(device)`
(`torviello-engine/services/engine/src/runtime/torchscript.rs:93-97`), so its `metal` build would likely load this
asset and fail at the first forward.

## Could the Rust engine use it?

| path | how | new dependency | caveat |
|---|---|---|---|
| FP32 TorchScript | today | none | - |
| ORT FP32 / INT8 | existing `onnx` feature | none | `Mutex<Session>` (`runtime/onnx.rs:24`): one forward at a time per model; INT8 file not tried in Rust |
| CoreML | `ort`'s `coreml` cargo feature + register the provider | no new crate; a different prebuilt ORT library, already in `~/Library/Caches/ort.pyke.io` | config rejects `accelerators.coreml` today (`config.rs:392-401`) |
| INT8 TorchScript | `torchscript` feature | none | unverified that the engine's libtorch selects qnnpack; `torch.ao.quantization` is deprecated |
| MPS | existing `metal` feature | none | the asset problem above |

Owner rule (`benchmarks/README.md`, "Accelerator profiles"): dev machines never produce accelerator evidence, and
ANE/GPU is not a "CPU" comparison. CoreML/MPS numbers from this Mac are exploration only.

## Fix options, ranked

1. CoreML NeuralNetwork (ANE): passes parity; potential unmeasured; needs owner decisions on the two points above.
2. INT8: fails `T_PARITY` on these weights, so it cannot replace FP32 under the current gate.
3. MPS: needs the asset or loader fix first; speed unmeasured.

## Not measured

img/s and ms per image for every arm; parallelism at 1 and 2; FP32 baseline timing; CPU time per image. The
`run`/`bench` code of `s2_compute.py` **has never executed**. No `coremltools` or `torchao` in the environment.

## Rerun

```sh
S=<worktree>/torviello-bench/evaluations/reports/2026-12-23-resnet18-proofs/spikes
P=<repo>/torviello-bench/benchmarks/contenders/_shared/.venv/bin/python
export PYTHONDONTWRITEBYTECODE=1 SPIKE_WORK=$HOME/.cache/torviello/s2work   # INT8 models, CoreML cache
nice -n 10 $P $S/s2_compute.py prepare     # builds the INT8 models
nice -n 10 $P $S/s2_compute.py accuracy    # appends to s2-accuracy.jsonl
nice -n 10 $P $S/s2_compute.py bench 3     # writes s2-bench.jsonl
```
