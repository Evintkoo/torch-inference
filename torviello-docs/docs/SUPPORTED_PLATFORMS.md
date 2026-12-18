# Supported Platforms and End of Life

Copyright (c) 2026 Torviello.

| Platform | Architecture | Support | End of life |
|---|---|---|---|
| Linux | x86_64 | current and previous minor | 18 months after minor |
| Linux | aarch64 | current and previous minor | 18 months after minor |
| macOS | aarch64 | current and previous minor | 18 months after minor |

Accelerator support is capability-based and recorded per backend in the
[accelerator backend matrix](BACKEND_MATRIX.md). CPU is the release baseline.
Metal executes on Apple silicon (tested on an Apple M4) and Vulkan compiles but
cannot execute with the official libtorch; neither has performance evidence yet.
CUDA, ROCm, CoreML, and DirectML are unsupported: enabling one fails startup
with `model.backend_unavailable`. Metal and Vulkan are selected only when the
binary was built with the matching feature and a one-op probe runs on the
device. Otherwise `accelerator_fallback` decides: `cpu` (default) falls back
with a recorded reason, `fail` refuses to start. Compiling is not support, and
a missing provider never silently claims accelerator support.

End-of-life notice is published at least 90 days before removal. Security
fixes continue for supported versions under [SECURITY.md](../../SECURITY.md).
