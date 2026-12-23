# Supported Platforms and End of Life

Copyright (c) 2026 Torviello.

| Platform | Architecture | Support | End of life |
|---|---|---|---|
| Linux | x86_64 | current and previous minor | 18 months after minor |
| Linux | aarch64 | current and previous minor | 18 months after minor |
| macOS | aarch64 | current and previous minor | 18 months after minor |

Releases also ship a Windows x86_64 MSI and zip. The release workflow builds
them and verifies the manifest, but no start check on a clean Windows host is
recorded yet, so Windows is not in the table above. The workflow builds no Linux
aarch64 bundle.

Accelerator support depends on what the host can do. The [accelerator backend
matrix](BACKEND_MATRIX.md) records it per backend. CPU is the release baseline.
Metal executes on Apple silicon (tested on an Apple M4) and Vulkan compiles but
cannot execute with the official libtorch; neither has performance evidence
yet. CoreML runs ONNX image classifiers on Apple silicon (tested on
the same Mac) and is off by default. CUDA, ROCm, and DirectML are unsupported: enabling one fails
startup with `model.backend_unavailable`. Metal and Vulkan are selected only
when the binary was built with the matching feature and a one-op probe runs on
the device. Otherwise `accelerator_fallback` decides: `cpu` (default) falls
back with a recorded reason, `fail` refuses to start. Compiling a backend does
not make it supported, and a missing provider never silently claims accelerator
support.

We publish an end-of-life notice at least 90 days before removal. Security
fixes continue for supported versions under [SECURITY.md](../../SECURITY.md).
