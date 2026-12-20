# Iteration 4 proof log (ticket 0080)

All times 2026-12-19 and 2026-12-20, host Apple M4 for the local steps, GitHub-hosted runners for the CI steps.

1. **Spike S1** (`spikes/S1-size.md`): the benchmarked 455 MB is the torchscript binary plus the 434 MB libtorch `lib/` directory
   (`benchlib/report.py::_artifact_mb`); the released 13.4 MB binary loads only the `reference` format (`runtime/loader.rs`).
2. **Link failure** (local, `cargo build --release --locked --no-default-features --features engine,onnx -j 2`): `Undefined symbols:
   ___isPlatformVersionAtLeast` from ort's CoreML objects. Cause: Rust links with `-nodefaultlibs`, so clang's runtime is not linked.
3. **Fix 1** (`build.rs`): probe `clang --print-resource-dir`, link `clang_rt.osx` for `onnx` on macOS. Result: links in 1m16s,
   32,286,288 bytes, `otool -L` shows no library outside `/usr/lib` and `/System`.
4. **Fault evidence, Windows** (release dry run **50593202843**, branch `iteration-4`): `build-windows-latest` failed with
   `LNK1120`, unresolved `__imp_isspace`, `__imp_strerror`, `__imp_remainderf`, `__imp__dupenv_s` from `libort_sys`. Cause:
   `.cargo/config.toml` forced `+crt-static` for `x86_64-pc-windows-msvc` while ONNX Runtime's prebuilt static library imports the dynamic C runtime.
5. **Fix 2**: dropped `+crt-static` for Windows, documented the Visual C++ Redistributable in `INSTALL.md`.
6. **Release dry run 2** (**50594360309**): test, audit, sbom, build and package-check on macOS, Linux and Windows, sign and
   `container-engine` all green; `release` skipped by design (no tag).
7. **Allocator A/B** (**50594114617**, `allocator-ab` on `main`, one ubuntu-latest runner, A B A B A B, 2,000 requests per run):
   see `allocator-ab/report.md` and the six result files.
8. **Landing claims** made true in PR #50 (merged): hero, install band, INSTALL.md table of what the download runs, the benchmark size label.
