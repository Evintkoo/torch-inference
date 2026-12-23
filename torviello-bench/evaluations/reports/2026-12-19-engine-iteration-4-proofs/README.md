# Iteration 4: one engine file, real inference in the download, allocator decided

Plan: `torviello-bench/evaluations/plans/2026-12-19-engine-iteration-4.md`. Ticket 0080 (and 0061).

## Verdicts

| ID | Verdict | Deciding evidence |
|---|---|---|
| H1 `engine` profile at most 36,000,000 B on macOS arm64 | **holds** (macOS only) | 32,286,288 B, local build, proof-log step 3. Linux and Windows binary sizes were not measured (the run's artifacts are bundles of several files) |
| H2 no non-system dynamic dependency | **holds on macOS; not settled on Linux and Windows** | `otool -L` empty on macOS. Linux `ldd` and Windows `dumpbin` were not run |
| H3 links and packages on all three platforms | **holds** | release dry run 50594360309: all three builds, package-checks, sign and container green; the first run 50593202843 found and fixed the Windows CRT mismatch |
| H4 mimalloc improves p99 and throughput | **falsified** | run 50594114617: p99 +2.5% (overlap), throughput +0.1% (overlap), p50 +0.0% (overlap); no separated gain |
| H5 mimalloc costs at most +25% memory and +1 MiB binary | **holds, and moot** | memory +19.4% (separated, worse), binary +198,416 B; it stays within the limits but H4 failed, so FR3 forbids the swap |
| H6 the page states only what the download does | **holds** | PR #50 merged; hero, install band, INSTALL.md, size label rewritten against the profile's features |

## Decisions

- Allocator: **keep the system allocator** (FR3). Recorded on ticket 0061. mimalloc stays a feature, off by default.
- The `engine` profile now ships ONNX Runtime; TorchScript remains a configuration that needs libtorch.

## Not done, and why

- ONNX adapters for detection, speech to text and speech synthesis: iteration 5 (needs an export check of the three demo models). The
  shipped engine therefore runs image classification only; the page says so.
- The per-request overhead (about 90 us on the demo rows) is not reduced by the allocator. The iteration 3 profile (malloc 33%, clones,
  wake-ups, clocks) is the starting point for iteration 5; a candidate that does not touch the allocator is needed.
- No competitive benchmark was rerun: no engine behavior changed, so the landing's benchmark pages are unchanged.
- The `performance-cpu` budget `binary_bytes_max` (16 MiB) describes the torchscript profile; a budget for the 32 MB `engine,onnx` profile needs its own entry (adding one does not weaken the existing one) and is open for iteration 5.

## Decisions needed from the owner

1. Approve merging this branch: it changes the shipped profile (a new release would carry ONNX Runtime, 32 MB).
2. Iteration 5 scope: the three ONNX adapters, or the request-overhead work first.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
