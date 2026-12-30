# Capacity and Readiness

Copyright (c) 2026 Torviello.

## Baseline

| Resource | CPU profile | GPU profile (planned) |
|---|---|---|
| vCPU | 2 | 4 |
| memory | 4 GB | 16 GB |
| model cache | 10 GB | 50 GB |
| concurrent requests | 8 | 32 |

The engine has no CUDA or ROCm support yet, so the GPU column is a plan, not a
package you can run.

Queues are bounded by `max_queue_depth`. When a queue is full, the engine
rejects extra work with HTTP 429 and a Retry-After value, so memory does not
grow without limit. `inference_permits` (default: the logical core count)
bounds concurrent inference separately. Requests over that limit get a 429 and
are never queued. See [Configuration](CONFIGURATION.md#inference-concurrency).

## Readiness review

Before a release, the operator checks the model checksum, available disk,
accelerator fallback, migration status, and alert routing. Capacity is reviewed
against the SLOs every month. A sustained p95 above target triggers a resource
review.
