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

## Amendment, 2026-12-31: what CoreML compiles is checked

Version 1.3.0 answered wrongly here: with an input of open height and width, ONNX Runtime's CoreML provider pooled one pixel
where the graph asks for the mean. The benchmark model has fixed sizes, so the parity check could not see it.

- Every open axis of the input is pinned to the size for one image before compiling; a model with an axis that stays open does
  not use CoreML. Compiled models are kept per asset digest and input size, so that nothing 1.3.0 compiled is used again.
- The provider is not trusted on its own: fixed pictures go through CoreML and the CPU, and a score more than 0.1 apart keeps
  the model off CoreML. The scores are compared as a person gets them. The raw outputs' difference is logged and decides
  nothing: a head with two classes has too little spread to judge by.
- The verdict holds for the graphs that were compared, with the engine version, ONNX Runtime, macOS build and chip it was
  reached with. Anything else is compared again.

Measured on one Apple M4 with the catalog's classifiers: fp16 kept scores within 0.04, also for 1,000 random two-class and
100 random ten-class cuts of each, and with the outputs scaled, offset or turned into probabilities. Pooling one pixel moved a
score by at least 0.4, swapped channels by at least 0.4.

Only gross faults are caught. A last layer rounded to 5, 6 or 8 bits stays under the limit (4 bits do not). The comparison is
of three made-up pictures: it guards against a graph compiled wrongly and does not measure accuracy.
