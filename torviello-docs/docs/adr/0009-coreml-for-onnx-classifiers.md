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
- The provider is not trusted on its own: three fixed pictures go through CoreML and the CPU. A score more than 0.1 apart,
  taken as a person gets it, keeps the model off CoreML. With three classes or more the outputs (the logs of probabilities),
  each answer less its own mean, must also stay within 0.08 of their spread over all three pictures: always for raw outputs,
  and for probability outputs when the CPU's top score is below 0.5 on all three pictures. (A healthy head with its logits
  scaled by 20, read as probabilities, has 0.108 there, so confident probability outputs are left to the scores.) Outputs
  that should decide and do not move at all cannot be judged (`check_failed`). Two-class heads are judged by scores alone.
- The verdict holds for the graphs that were compared, with the engine version, ONNX Runtime, macOS build and chip it was
  reached with. Anything else is compared again, in a folder of its own that takes the place of the old one only once it has
  been compared, so that nothing is listed there that was not.

Measured on one Apple M4, only on the catalog's two classifiers and on heads derived from them, with the three pictures
(score difference; output difference in brackets):

- fp16, healthy: at most 0.016 as published, 0.036 with outputs scaled up (0.0063 and less for the outputs). Cuts to 2, 3,
  10 and 100 classes: at most 0.017 (0.018). The many random cuts were taken from the full models' outputs; of each model
  one cut to 2, one to 3 and one to 10 classes were compiled as graphs of their own. A head with very large outputs can differ by more.
- Pooling one pixel: scores as published 0.75 and more. With scores flattened (outputs scaled by 0.01, or probabilities at
  temperature 20) the scores moved by 0.001 or less, and only the outputs show it (0.57 and more).
- Swapped colour channels: at least 0.42 in the scores as published; flat heads are caught by the outputs (0.19 and more).
- With raw outputs always compared, 30,000 random heads drawn from the two models' outputs (reviewer's run) gave no healthy
  one refused and no one-pixel graph accepted.
- Not caught: a head whose confident answer to the three pictures does not change can hide a fault. That is so for two
  classes, for probability outputs with any number of classes, and, rarely, for swapped channels with more classes.

Most gross faults are caught, small precision faults are not: a last layer rounded to 8 or 6 bits passes on both models, 5 bits
passes on MobileNetV4 and is refused on ResNet-50, 4 bits and fewer are refused. The comparison is of three made-up pictures:
it guards against a graph compiled wrongly and does not measure accuracy.
