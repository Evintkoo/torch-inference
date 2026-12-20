+++
id = "0080"
title = "Shrink the shipped engine binary and artifact and cut the per-request overhead, after a spike measures where the bytes and the microseconds go"
status = "in_progress"
priority = "P1"
owner = "engineer"
created = "2026-12-19"
updated = "2026-12-20"
requirements = []
controls = []
depends_on = []
labels = []
+++
## Outcome

Not recorded yet.

## Acceptance

- [ ] Not recorded yet.

## Log

- 2026-12-19 — created
- 2026-12-19 — started
- 2026-12-19 — 2026-12-19 owner direction: start iteration 4 and redo size optimization; in parallel improve the landing page. Scope: (1) binary and artifact size of the shipped engine; (2) per-request overhead (about 90 us on demo workloads: engine about 96 us vs about 4-7 us in-process). Finding before any fix: the benchmark engine artifact_mb (455 MB) is target/release/torviello-engine plus the whole libtorch lib dir (benchlib/report.py _artifact_mb), i.e. the torchscript build, while the released engine-profile download is 5.5 MB; they are different builds. A spike must measure each share before a fix is chosen.
- 2026-12-19 — 2026-12-19 spike S1: released engine-profile binary is 12.8 MB (5.5 MB tarball), built with features=engine only. runtime/loader.rs loads only the reference format (a linear test classifier); torchscript and onnx return BackendUnavailable unless their feature is compiled in. So the 5.5 MB download cannot run real classify/detect/stt/tts models; the benchmarked engine (455 MB = binary + 434 MB libtorch lib dir) is the torchscript build. Candidate for real inference at small size: the onnx feature (ort). To measure: release build with features engine,onnx.
- 2026-12-19 — 2026-12-19 owner direction: ensure all is in ONE Torviello engine; benchmarking continues on that same engine with different configurations enabled (backend, login on, and so on), not separate products. Consequence for the plan: one shipped artifact whose configuration selects the backend; the benchmark and the landing page must say which configuration each row measured and its real size. Facts from the spike so far: release engine profile = 12.8 MB binary that loads only the reference test format; torchscript build needs 434 MB libtorch; onnx build fails to link on macOS (ort static CoreML objects need clang_rt ___isPlatformVersionAtLeast); the onnx adapter covers classification only (runtime/onnx.rs), detect, stt and tts have no onnx adapter yet.
- 2026-12-19 — 2026-12-19 spike S1 done: engine,onnx release binary is 32.3 MB (12.8 MB tarball), self-contained, vs 455 MB benchmarked (binary + 434 MB libtorch) vs 13.4 MB shipped (cannot run real models). onnx link on macOS needs libclang_rt.osx. onnx adapter covers classification only. Evidence: torviello-bench/evaluations/reports/2026-12-19-engine-iteration-4-proofs/spikes/S1-size.md. Next: spike S2 (per-request overhead), then the plan for owner approval.
- 2026-12-20 — 2026-12-20 Task 1 to 4 done: link fix (macOS), Windows dynamic CRT, release dry run 50594360309 green on all three platforms, allocator A/B 50594114617: mimalloc no gain on p50/p99/throughput (overlap), +19.4% memory. Decision: keep the system allocator. Evidence in 2026-12-19-engine-iteration-4-proofs/. Open: ONNX adapters for detect/stt/tts (iteration 5), binary budget for engine,onnx.
