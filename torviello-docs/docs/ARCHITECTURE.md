# Architecture

Copyright (c) 2026 Torviello.

Torviello Engine is a local-first inference service with a Rust core, a
TypeScript operator console, and a Python verification harness. The repository
is split into `torviello-*` units, among them `torviello-engine` (the service,
its contracts and packaging), `torviello-landing` (the web pages and console),
`torviello-docs`, `torviello-bench`, and `torviello-media`. Some units are only
a directory layout so far.

## Scaffold status

The component and runtime views below are the **target architecture**. The
current Rust scaffold has an HTTP shell with local HS256 authentication and
hosted OIDC asymmetric token validation. It also has configuration validation,
RFC 9457 errors, and health/readiness, metrics, and version endpoints. For
models, it has a validated catalog, confined local acquisition with digest
verification, acquisition status and SSE progress, and a load lifecycle with
single-flight initialization and reference-aware unload. `POST /classify`
executes a TorchScript image classifier on CPU when the `torchscript` feature
is enabled; the default profile keeps libtorch optional. Hugging Face
acquisition, `/detect`, `/stt`, `/tts`, `/infer`, the `torviello.v1` WebSocket
sessions, the optional SQLite store, and OTLP export are implemented.
ONNX models run when the `onnx`
feature is built, as it is in the release bundle. The engine also serves a
built-in web UI at `/ui`. Managed-asset deletion, the diagnostic log API, and
the assistant proxy are not implemented yet. The canonical contract has 39
paths and 41 operations: 36 are implemented and 5 are reserved. The React
console is a shell. Boxes that are not implemented are
plans, so don't treat them as evidence of conformance.

The maintained machine-readable blueprint is
[canvas/data.json](../../canvas/data.json). It records runtime services, module
boundaries, data stores, external dependencies, and delivery paths, and marks
planned nodes so they are not mistaken for implemented behavior.

## System context

```mermaid
flowchart LR
  Operator[Operator] --> Web[Web console]
  Client[API client] --> Engine[Rust engine]
  Web --> Engine
  Engine --> Registry[Model registry]
  Engine --> Storage[(SQLite metadata)]
  Engine --> Telemetry[OpenTelemetry collector]
  Engine --> Prometheus[Prometheus]
  classDef accent stroke-width:2px
  class Engine accent
```

## Component view

```mermaid
flowchart TB
  subgraph Engine
    API[HTTP and WebSocket boundary]
    Auth[Authentication and authorization]
    Domain[Inference domain]
    Models[Model registry and integrity]
    Store[Persistence and migrations]
    Obs[Logging, metrics, traces]
  end
  API --> Auth
  API --> Domain
  Domain --> Models
  Domain --> Store
  API --> Obs
  Models --> Obs
```

The API layer handles transport. The domain layer holds inference policy and
does not depend on API modules. Infrastructure adapters implement ports
declared by the domain. Shared contracts live under `torviello-engine/contracts/`
so handlers do not own interface types.

## Runtime boundaries

- Authentication is enabled by default. Local HS256 is restricted to loopback;
  non-loopback binds require OIDC.
- Request bodies, WebSocket frames, batches, decompression, and queues have
  explicit maximums and timeouts.
- Bulkheads, circuit breakers, and retries isolate model, storage, and
  upstream failures.
- Health has separate liveness and readiness signals.
- Model downloads require HTTPS and a SHA-256 checksum before activation.

## Quality attributes

TorchScript runs on CPU by default and uses Vulkan or Metal first when the
feature is compiled and the device is present. If the requested device is
unavailable, the adapter logs the fallback and the model slot, readiness body,
and inference envelope report the actual backend. API reference HTML and Scalar assets are embedded in the
binary. Hosted authentication is delegated to OIDC; the engine validates
asymmetric tokens as a resource server (ADR 0004).

We evaluate availability, latency, isolation, auditability, and recoverability
against the thresholds in [SLO.md](SLO.md). Architecture decisions are in
listed under Decisions, starting with [ADR 0001](adr/0001-local-first-rust-engine.md), and module ownership is in [OWNERSHIP.md](OWNERSHIP.md).
