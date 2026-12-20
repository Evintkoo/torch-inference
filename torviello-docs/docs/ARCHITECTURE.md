# Architecture

Copyright (c) 2026 Torviello.

Torviello Engine is a local-first inference service with a Rust core, a
TypeScript operator console, and a Python verification harness. The product
is split into independently releasable areas: `services`, `web`, `docs`,
`packaging`, and `media`.

## Scaffold status

The component and runtime views below are the **target architecture**. The
current Rust scaffold implements an HTTP shell with local HS256 authentication
and hosted OIDC asymmetric token validation,
configuration validation, RFC 9457 errors, health/readiness, metrics, and
version endpoints. It implements a validated model catalog, confined local
acquisition with digest verification, acquisition status and SSE progress, and
a model load lifecycle with single-flight initialization and reference-aware
unload. `POST /classify` executes a TorchScript image classifier on CPU when the
`torchscript` feature is enabled; the default profile keeps libtorch optional.
Hugging Face acquisition, `/detect`, `/stt`, `/tts`, `/infer`, the `torviello.v1`
WebSocket sessions, the optional SQLite store, and OTLP export are implemented.
It does not yet implement managed-asset deletion or the assistant proxy, and
the 34-path, 36-operation canonical contract has 30 implemented and 6 reserved
operations. The React console is a shell. Treat
unimplemented boxes as planned, not as conformance evidence.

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

The API layer owns transport concerns. The domain layer owns inference
policy and does not depend on API modules. Infrastructure adapters implement
ports declared by the domain. Shared contracts live under `contracts/` and
`schemas/` so handlers do not own interface types.

## Runtime boundaries

- Authentication is enabled by default. Local HS256 is restricted to loopback;
  non-loopback binds require OIDC.
- Request bodies, WebSocket frames, batches, decompression, and queues have
  explicit maximums and timeouts.
- Bulkheads, circuit breakers, and retries isolate model, storage, and
  upstream failures.
- Health exposes separate liveness and readiness signals.
- Model downloads require HTTPS and a SHA-256 checksum before activation.

## Quality attributes

TorchScript runs on CPU by default and uses Vulkan or Metal first when the
feature is compiled and the device is present. If the requested device is
unavailable, the adapter logs the fallback and the model slot, readiness body,
and inference envelope report the actual backend. API reference HTML and Scalar assets are embedded in the
binary. Hosted authentication is delegated to OIDC; the engine validates
asymmetric tokens as a resource server (ADR 0004).

Availability, latency, isolation, auditability, and recoverability are
evaluated against the thresholds in [SLO.md](SLO.md). Architecture decisions
are recorded under [adr/](adr/); module ownership is in
[OWNERSHIP.md](OWNERSHIP.md).
