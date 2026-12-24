# ADR 0009: CoreML runs ONNX classifiers on Apple silicon

## Status

Accepted. Date: 2026-12-24. Owner: runtime owner. Ticket 0087. Adds to ADR 0005, which put Vulkan and Metal first.

## Context

About 8 of the 9.2 ms of a ResNet-18 request are spent computing the model, and the engine already runs close to plain
PyTorch on the CPU. The ONNX Runtime library that macOS builds link already contains CoreML.

## Decision

- `accelerators.coreml` runs ONNX image classifiers through CoreML and asks for the Neural Engine. It is off by default
  and follows `accelerator_fallback` like Metal and Vulkan.
- CoreML must take the whole graph. ONNX Runtime may not move part of it to its own CPU path, so a slot that reports
  `coreml` ran there completely.
- The computation is fp16. The limit is 0.01 on log scores against the CPU, with the same top class.
- Compiled models are cached per asset digest, because ONNX Runtime does not notice when only the weights change.
- Numbers from the owner's Mac may be recorded when labelled LOCAL-ONLY, in their own rows. They never enter the CPU
  comparison and are not release evidence.

## Consequences

- No new dependency and no larger download.
- macOS does not say which chip CoreML used, so reports say "Neural Engine requested".
- A request with several images runs them one at a time.
- The benchmark model has random weights: parity shows numeric closeness, not accuracy on real photos.
