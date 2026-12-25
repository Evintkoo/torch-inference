# Summary

[Introduction](README.md)

# Architecture

- [Architecture](ARCHITECTURE.md)
- [Ownership](OWNERSHIP.md)
- [Supported platforms](SUPPORTED_PLATFORMS.md)
- [Accelerator backend matrix](BACKEND_MATRIX.md)
- [Capacity](CAPACITY.md)

# Operations

- [Installation](INSTALL.md)
- [Configuration](CONFIGURATION.md)
- [Deployment and rollback](DEPLOYMENT.md)
- [Service levels](SLO.md)
- [Incident response](INCIDENT_RESPONSE.md)
- [Threat model](THREAT_MODEL.md)
- [Privacy](PRIVACY.md)
- [Benchmarks](BENCHMARKS.md)
- [Technical debt](TECHNICAL_DEBT.md)
- [License policy](LICENSE_POLICY.md)
- [Model licenses](model-licenses.md)

# Runbooks

- [Bug triage](operations/bug-triage.md)
- [Bug report standard](operations/bug-report-standard.md)

# Decisions

- [0001 Local-first Rust engine](adr/0001-local-first-rust-engine.md)
- [0002 TorchScript CPU-first runtime](adr/0002-torchscript-cpu-first-runtime.md)
- [0003 Packaging automation](adr/0003-packaging-automation.md)
- [0004 Hosted authentication boundary](adr/0004-hosted-authentication-boundary.md)
- [0005 Vulkan-first accelerator](adr/0005-vulkan-first-accelerator.md)
- [0006 Licensing and offline entitlement](adr/0006-licensing-and-offline-entitlement.md)
- [0007 Local SQLite audit store](adr/0007-local-sqlite-audit-store.md)
- [0008 Freeze shim crate and its unsafe exception](adr/0008-freeze-shim-unsafe-exception.md)
- [0009 CoreML for ONNX classifiers](adr/0009-coreml-for-onnx-classifiers.md)
- [0010 libjpeg-turbo for large photos](adr/0010-libjpeg-turbo-for-large-photos.md)

# Model cards

- [Engine demo classifier](model-cards/engine-demo-classifier.md)
- [Engine demo TorchScript](model-cards/engine-demo-torchscript.md)

# Evaluations

- [Engine evaluation](evaluations/engine-eval.md)
