# Spike S1: where the engine's bytes are

Date 2026-12-19, host Apple M4 (macOS 26.6.2), commit `origin/main` at `f4695a35`. Build: `cargo build --release --locked -j 2`
(`lto = true`, `codegen-units = 1`, `strip = true`), size by `stat -f%z`.

| Build (features) | Binary | Tarball | Needs besides the binary | What it can run |
|---|---|---|---|---|
| `engine` (what the release ships) | 13,387,712 B (13.4 MB) | 5.5 MB | nothing | only the `reference` test format; torchscript and onnx return `BackendUnavailable` (`runtime/loader.rs`) |
| `engine,onnx` | 32,286,336 B (32.3 MB) | 12.8 MB | no non-system library (`otool -L`) | reference and ONNX (ONNX adapter covers classification only today) |
| `torchscript` (what the benchmark measured) | about 21 MB | n/a | libtorch `lib/` 434 MB (`~/.cache/torviello/libtorch/torch/lib`) | TorchScript models; the benchmark's 455 MB = binary + that directory (`benchlib/report.py::_artifact_mb`) |

Findings:
1. The benchmarked "455 MB" and the released "5.5 MB" are different builds. The released one cannot run a real model.
2. ONNX Runtime linked statically adds 18.9 MB to the binary over the `engine` build and removes the 434 MB libtorch dependency: 32.3 MB against 455 MB, 14 times smaller, still one self-contained file.
3. The `onnx` build does not link on macOS as is: `___isPlatformVersionAtLeast` from ort's CoreML objects is undefined. Linking `libclang_rt.osx` fixes it (`-C link-arg=-L$(clang --print-resource-dir)/lib/darwin -C link-arg=-lclang_rt.osx`); the same step is needed in CI for the macOS release.
4. Only classification has an ONNX adapter; detection, speech-to-text and text-to-speech workloads have none, so an ONNX-only engine cannot yet run all six benchmark workloads.

## Result of Task 1 (the macOS link fix)

`build.rs` now probes `clang --print-resource-dir` and links `clang_rt.osx` when the `onnx` feature is built for macOS.
`cargo build --release --locked --no-default-features --features engine,onnx -j 2` on the M4 finished and linked in 1m16s
(incremental): binary 32,286,288 bytes, `otool -L` lists no library outside `/usr/lib` and `/System` (H1 on macOS, H2 on macOS).
