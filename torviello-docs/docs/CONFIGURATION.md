# Configuration

Copyright (c) 2026 Torviello.

Configuration uses TOML files in `config/`. Precedence is:

1. built-in defaults;
2. `config/default.toml`;
3. environment variables with the `TORCH_` or `INFERENCE_` prefix;
4. operator overrides at launch.

Example:

```text
TORCH_AUTH_ENABLED=true
TORCH_AUTH_JWT_SECRET=<injected-by-secret-manager>
TORCH_HOST=127.0.0.1
```

Secrets are never committed. Inject them from the environment or an approved
secret manager. Each unit owns its env example at the unit root — the engine's
is [`torviello-engine/.env.example`](../../torviello-engine/.env.example); the
repository root carries no env files. It documents optional local variables and
contains no real credentials. Configuration is validated against
[services/engine/api/contracts/schema.json](../../torviello-engine/services/engine/api/contracts/schema.json)
before activation. `model_registry` selects the model catalog file.

## Authentication

`auth_mode = "local"` (the default) verifies the loopback HS256 secret in
`TORCH_AUTH_JWT_SECRET`. The engine reads the secret once at startup, so
rotating it means restarting the engine; a secret shorter than 32 bytes, or
none, makes every local token fail with 401. Hosted deployments set `auth_mode = "oidc"` and must
configure the issuer, audience, and JWKS URL:

```toml
auth_mode = "oidc"
oidc_issuer = "https://issuer.example"
oidc_audience = "torviello-engine"
oidc_jwks_url = "https://issuer.example/.well-known/jwks.json"
oidc_clock_skew_seconds = 60
```

The engine accepts only ES256, RS256, and PS256 access tokens. It requires
`exp`, `nbf`, `iss`, `aud`, and `sub`, selects keys by `kid`, and rejects
`jku`, `x5u`, inline `jwk`, shared-secret algorithms, and non-signature keys.
JWKS responses are capped at 1 MiB, fetched with a five-second timeout and no
redirects, and cached for five minutes. Unknown `kid` values are re-fetched at
most once every ten seconds.

`oidc_*` values must be empty in local mode. Local HS256 is accepted only when
`host` is `127.0.0.1`, `::1`, or `localhost`; bind a non-loopback interface only
with OIDC. `oidc_issuer` and `oidc_jwks_url` must use HTTPS, except that plain
HTTP is accepted for exact loopback hosts during testing.

Tokens may carry `roles` and a space-delimited `scope`. Inference routes accept
role `inference` or scope `engine.inference`; lifecycle mutations require
`operator` or `engine.models.write`; `/system` requires `admin` or
`engine.admin`. `admin` and `engine.admin` pass every check.

## Local persistence

The `persistence` feature uses an embedded SQLite database; no database server
is required. `database_url` (or `TORCH_DATABASE_URL`) defaults to
`sqlite://data/engine.db`. The parent directory is created at startup, embedded
migrations run before the listener starts, and the process fails closed if the
database cannot be opened. Audit rows older than `retention_max_age_days` are
purged at startup and hourly thereafter.

Audit writes cover model `download`, `load`, `unload`, and `inference` actions.
The actor is the authenticated principal, or `local` when the matched route is
open. Each record carries its request ID, organization, token ID, action,
outcome, and error code. The intent row is written before the side effect, so a
database failure rejects the request instead of performing an unaudited action.
A failure to update the outcome after the side effect is logged and leaves the
durable intent row intact.

Model asset settings:

- `model_root` is the only directory the engine may read assets from or write
  them to. Names are joined as single validated segments; traversal, absolute
  paths, and symlink escapes are rejected.
- `max_model_bytes` bounds every acquisition and load.
- `max_loaded_models` is the capacity policy. A positive value rejects a load
  that would exceed it; `0` disables the limit explicitly.
- `download_concurrency` and `download_timeout_ms` bound acquisition work.
- `model_source_allowlist` restricts remote acquisition to those hosts. `local`
  sources are relative to `model_root`; `file://` URLs are rejected.

The scaffold loads configuration at startup. Live reload is supervisor-driven;
the SIGHUP hook is present but does not reload a running engine yet.

## Logging

The engine writes one JSON object per line to stdout and leaves collection to
the container runtime or systemd journal. `RUST_LOG` sets the filter and
defaults to `info`; use a crate or target filter such as
`torviello_engine=debug` for diagnosis. Records carry `timestamp`, `level`,
`target`, `fields`, and a `correlation_id` for the startup event. Do not place
tokens, passwords, or key material in log fields; secrets are injected through
the environment and are never written to the log stream.


## Route access

`[access_control]` decides which matched route templates require a bearer
token. The default is deny: health, readiness, metrics, and the API reference
are public, and everything else is private.

```toml
[access_control]
default_public = false
public_routes = ["/health", "/health/live", "/health/ready", "/api/v1/health", "/metrics", "/docs", "/openapi.yaml", "/assets/scalar.js", "/ui", "/ui/app.js", "/ui/tasks.js", "/ui/app.css", "/ui/logo.svg"]
private_routes = []
```

`private_routes` wins over `public_routes`, which wins over `default_public`.
Use the exact Axum matched template (for example `/models/{modelId}`), not a
concrete URL. Setting `default_public = true` opens the local instance; keep it
false when the bind address is not loopback.

## Rate limiting

`rate_limit_per_minute` (`TORCH_RATE_LIMIT_PER_MINUTE`, default 120) sets two
separate budgets of that size for the whole process: one for requests with a
valid token and one for everything else, including missing and bad tokens and
public routes. Anonymous traffic therefore cannot lock out an authenticated
caller. The limit is not per caller or per address. Health and metrics routes
are never limited while they are public. After a failed JWKS fetch the engine
waits 10 seconds before asking the identity provider again.

## API reference

The engine serves an embedded Scalar reference at `/docs` and the OpenAPI
document at `/openapi.yaml`. Both are offline-capable; Scalar is bundled in the
binary and does not call a CDN.

## Accelerators

```toml
[accelerators]
vulkan = true
metal = true
```

`vulkan` and `metal` select the TorchScript device when the binary was built
with the matching feature and a one-op tensor executes on the device. Metal is
requested before Vulkan when both are enabled. What happens when the request
cannot be met is set by `accelerator_fallback`:

| Value | Behavior |
|---|---|
| `cpu` (default) | Run on the CPU. `GET /health/ready` reports `fallback_reason` (`not_compiled`, `device_unavailable`, or `device_exec_failed`) and the engine logs `accelerator_fallback` at warn level with a `reason_code`. |
| `fail` | Refuse to start: exit status 2 and an `accelerator_refused` log at error level with the `requested` backend and `reason_code`. Use it on hosts that must never run on the CPU by accident. |

Any other value is a configuration error (exit status 2); the environment
override is `TORCH_ACCELERATOR_FALLBACK`. Startup logs one `accelerator_selected`
event (and `accelerator_probe` for an executing device). The readiness body and
the model slot report the actual device; see the
[backend matrix](BACKEND_MATRIX.md) for the fields and reason codes. The other
accelerator keys (`cuda`, `rocm`, `coreml`, `directml`) are reserved: no Cargo
feature or provider exists, so enabling one fails startup with
`model.backend_unavailable` rather than claiming support.

## Telemetry export

Built with the `telemetry` feature, the engine exports request traces and
metrics over OTLP/HTTP (JSON) when `TORCH_OTLP_ENDPOINT` is set to a collector
base URL (`http://` or `https://`, no credentials or query; the engine appends
`/v1/traces` and `/v1/metrics`). It is off by default; a malformed endpoint
stops startup. A W3C `traceparent` request header makes the span a child of the
caller's trace; a malformed header is ignored. Each span carries the HTTP
method, the matched route template, the status code, and
`engine.correlation_id` (the `x-request-id` of the response). No URL query,
header, body, file name, or error text is exported. Export runs on background
threads with bounded queues, so an unreachable collector never fails or delays
a request. `OTEL_BSP_SCHEDULE_DELAY` and `OTEL_METRIC_EXPORT_INTERVAL`
(milliseconds) tune batching.

## Inference concurrency

Every inference route (`/classify`, `/detect`, `/stt`, `/infer`, `/tts`,
`/tts/stream`, their `/api/v1` aliases, and the WebSocket media messages) runs
its CPU-bound work on a blocking thread, never on a request-handling thread.
At most `inference_permits` inferences run at once (`TORCH_INFERENCE_PERMITS`,
default the logical core count, 1 to 1024). A request that finds every permit
busy is not queued: it is answered at once with HTTP 429 `rate_limited` and a
`Retry-After: 1` header (a WebSocket media message gets an `error` message with
the same code and the session stays open). The permit, and the model
reference, are held until the inference thread finishes, even when the client
has already disconnected, because a running inference cannot be interrupted.
Raise the permits only after a runner report
shows headroom; a sustained `inference_shed` log (warn, at most once a second,
fields `route`, `queue_depth`, `limit`) or growth of the
`inference_shed_total{route}` counter means the engine is saturated. The
startup `pool_config` record (info) states the values in force. A value of 0
permits is refused at startup with exit status 2.

`inference_intra_threads` (`TORCH_INTRA_THREADS`, default 0) sets libtorch's
intra-op thread count per inference when it is above 0; 0 keeps libtorch's own
default so outputs do not change. Raise or lower it only with a runner report:
the engine applies it once at startup for the whole process, `permits` times
intra-op threads above the core count oversubscribes the CPU, and a different
thread count can change the summation order inside libtorch, so outputs are
only promised bit-identical at 0. The value is bounded at 1024 and is stated in
the `pool_config` record.

## Classify micro-batching (opt-in)

Off by default (ticket 0065, lane B). `inference_batch_max` (`TORCH_BATCH_MAX`,
default 1, 1 to 64) lets concurrent `/classify` requests for the same model
share one forward pass of up to that many rows under one inference permit;
1 bypasses the batcher and the request path is the unbatched one. It needs the
prepare stage: with `inference_batch_max` above 1, `inference_prepare_slots`
(`TORCH_PREPARE_SLOTS`) must be above 0, otherwise startup is refused with exit
status 2. `inference_batch_wait_us` (`TORCH_BATCH_WAIT_US`, default 0, at most
50000) is the longest a request may wait for company; a request with no other
request queued or running never waits. `inference_batch_queue`
(`TORCH_BATCH_QUEUE`, default `inference_batch_max` times `inference_permits`,
1 to 4096) bounds the requests waiting for a batch; a full queue is answered at
once with HTTP 429 `rate_limited` and counted in `inference_shed_total`. Each
request is ranked with its own `top_k`, and batched scores agree with the
single-request scores within a relative 5e-5, not bit for bit. Batching helps
only where the CPU runs a batch faster per image than single images, so measure
before enabling it. Events: `stage_config` (info, once at startup),
`batch_formed` (debug: `size`, `wait_us`, `reason` full or timeout) and
`batch_shed` (warn, at most once a second, field `queue_len`); the
`batch_size` histogram counts rows per forward. A rising `batch_shed` means
raising `inference_batch_queue`.

## Asset variants and input layout (opt-in)

Both are off by default (ticket 0065, C1 and C6) and neither claims a speedup:
the paired spike found no variant 1.05x faster than the shipped channels-last
asset and the input layout saves under 1 percent of a ResNet-18 request, so
they exist to be measured, not because they are known to help.

`model_variant` (`TORCH_MODEL_VARIANT`, `plain`, `frozen`, `channels_last` or
`fused`, default `plain`) picks which sibling asset file of a model to run.
`plain` is `asset.bin` and is exactly today's behaviour, with no new log
record. Any other value reads the model's `manifest.json`, which may list
`"variants": {"frozen": {"file": "asset.frozen.bin", "digest": "sha256:...",
"size_bytes": N}}`; the file must sit next to `asset.bin`. A model that lists no
such variant serves `plain`, so one setting is safe for every model. Any other
value than the four names is refused at startup with exit status 2
(`config_rejected`). The digest of the file about to run is checked at load, as
for `asset.bin`: a mismatch is refused with `model.digest_mismatch`, logs
`asset_digest_mismatch` (warn: `model_id`, `variant`) and logs no selection. A
load that passes logs `asset_variant_selected` (info: `model_id`, `variant`
actually served, `requested`, `digest` the first 12 hex characters), so a wrong
or missing variant (`variant` `plain` while `requested` is something else) is
visible from that record alone. The bench tool writes the files and their
digests: `python -m benchlib.variants` (every variant must match the plain model
within a relative 5e-5 before its file is written), and every torch contender in
the competitive benchmark serves the same file through `BENCH_MODEL_VARIANT`.

`inference_input_layout` (`TORCH_INPUT_LAYOUT`, `nchw` or `channels_last`,
default `nchw`) sets the memory order `/classify` writes the normalized tensor
in. `channels_last` writes `[batch, height, width, channels]` and hands libtorch
a permuted view of logical shape `[batch, channels, height, width]`, so a model
with channels-last weights skips a transposing copy; no `unsafe` is needed. It
applies to `TorchScript` classifiers only. Scores agree with the default within
a relative 5e-5, and `nchw` is the original code path, bit for bit.

## Freeze at load (opt-in)

Off by default (ticket 0065, C5) and no speedup is claimed: the paired spike
found freeze and `optimize_for_inference` add nothing over the shipped
channels-last asset. `freeze_at_load` (`TORCH_FREEZE_AT_LOAD`, default `false`)
makes the loader freeze each plain `TorchScript` asset once through libtorch
(`torch::jit::freeze_module` then `optimize_for_inference`) and serve the
result. The frozen copy is written beside the asset as
`<model_id>.asset.freeze-<digest12>.pt`, named after the verified source digest
so a changed asset is never served from a stale freeze, with a
`<name>.sha256` sidecar holding the digest of the frozen file. It is written
through an exclusive-create partial file with a random name, and a symlink or a
file owned by another user at the cache path is refused. The next load reuses
the copy only when its digest equals the sidecar; a mismatch or a missing
sidecar refreezes. There is no fallback directory: when the model directory
is not writable and no valid cache is there, the load is refused. The
load logs `asset_variant_selected` (info: `variant` `freeze_at_load`); a freeze
that fails logs `freeze_failed` (warn: `model_id` only) and refuses the load.
The call needs the separate `torviello-freeze-shim` crate, built with
`--features freeze-shim` against the libtorch in `LIBTORCH`; asking for the
flag in a build without the feature is refused at startup with exit status 2
(`config_rejected`). Flag off is today's behaviour. The only `unsafe` code in
the workspace is in that crate (ADR 0008).

## Asset digests and catalog freshness

A load hashes the model file and checks the digest against the manifest.
`digest_cache` (`TORCH_DIGEST_CACHE`, default `true`) reuses a digest the
engine computed earlier while the file's length, mtime, inode and ctime are
unchanged and the file is older than two seconds (owner decision, ticket 0078).
Any write to the file moves its ctime, which a process without root cannot set
back, so a changed file is always hashed again. Corruption that never touches
the file's metadata (bit rot) is caught only with the flag off, which hashes
every load. A reused digest logs `asset_digest_reused` at debug.

`GET /models` and every ready check serve a checked catalog entry for up to
250 ms without touching the disk; after that the entry's file stamp is checked
again. A change made outside the engine (a file edited, truncated or removed)
is therefore seen at most 250 ms late. A model the engine itself commits is
seen at once.

## ONNX Runtime backend (opt-in)

Off by default (ticket 0065, L2). Build with `--features onnx` and register a
classification model with `format = "onnx"`; the asset digest is verified at
load exactly as for `torchscript` and a mismatch is refused with
`model.digest_mismatch`. Input is f32 NCHW, output is the same logits tensor
softmaxed in the shared output path, and scores agree with `torchscript`
within a relative 5e-5 (parity test `T-ONNX-1`). `inference_intra_threads`
(`TORCH_INTRA_THREADS`) sets the ONNX Runtime intra-op threads; 0 keeps its
default. One loaded ONNX model runs one forward at a time. Each successful
load logs `backend_selected` (info: `model_id`, `backend` `torchscript` or
`onnx`). A binary built without the feature answers an `onnx` load with
`model.backend_unavailable`. The dependency is `ort` 2.0.0-rc.15 (no stable 2.x
exists), licence MIT OR Apache-2.0, with ONNX Runtime itself MIT. Its
`download-binaries` feature fetches the prebuilt ONNX Runtime from the
network at build time, so only `--features onnx` builds (including
`--all-features`) need network access; default builds never compile `ort`.
Measured on this CPU, ONNX Runtime was slower than the shipped `TorchScript`
ResNet-18 asset (ticket 0065, Task 0), so nothing here claims a speedup.

## WebSocket sessions

`/ws/audio`, `/ws/classify`, and `/ws/detect` speak the versioned
`torviello.v1` JSON-text protocol defined in the engine OpenAPI contract
(`WsClientMessage`, `WsServerMessage`). Frames are capped by
`max_frame_bytes` (`TORCH_MAX_FRAME_BYTES`), the number of open sessions by
`max_queue_depth` (`INFERENCE_MAX_QUEUE_DEPTH`), and the ping interval is 20
seconds unless `TORCH_WS_PING_INTERVAL_MS` (100 to 300000) is set; a client
that misses two pongs is closed with 1001. Authenticate with the bearer header
on the upgrade request; tokens are never accepted in the URL.

## Optional allocator feature

The engine has an optional cargo feature `mimalloc` that replaces the system
allocator in the `torviello-engine` binary. It is off by default and is a local
experiment (ticket 0065); the allocator decision stays with ticket 0061 and
needs `performance-cpu` runner evidence, never local timings.
