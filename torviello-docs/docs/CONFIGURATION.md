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

Never commit secrets. Inject them from the environment or an approved secret
manager. Each unit keeps its own env example at the unit root, and the
repository root has no env files. The engine's example is
[`torviello-engine/.env.example`](../../torviello-engine/.env.example). It
documents optional local variables and contains no real credentials.
Configuration is validated against
[services/engine/api/contracts/schema.json](../../torviello-engine/services/engine/api/contracts/schema.json)
before activation. `model_registry` selects the model catalog file.

## Authentication

`auth_mode = "local"` (the default) verifies the loopback HS256 secret in
`TORCH_AUTH_JWT_SECRET`. The engine reads the secret once at startup, so you
have to restart it to rotate the secret. If the secret is missing or shorter
than 32 bytes, every local token fails with 401. Hosted deployments set
`auth_mode = "oidc"` and must configure the issuer, audience, and JWKS URL:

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
`host` is `127.0.0.1`, `::1`, or `localhost`. Bind a non-loopback interface
only with OIDC. `oidc_issuer` and `oidc_jwks_url` must use HTTPS, except that
plain HTTP is accepted for exact loopback hosts during testing.

Tokens may carry `roles` and a space-delimited `scope`. Inference routes accept
role `inference` or scope `engine.inference`; lifecycle mutations require
`operator` or `engine.models.write`; `/system`, `POST /api/v1/models` and
`DELETE /api/v1/models/{modelId}` require `admin` or `engine.admin`. `admin`
and `engine.admin` pass every check.

## Local persistence

The `persistence` feature uses an embedded SQLite database, so you don't need a
database server. `database_url` (or `TORCH_DATABASE_URL`) defaults to
`sqlite://data/engine.db`. At startup the engine creates the parent directory
and runs the embedded migrations before the listener starts. If the database
cannot be opened, the process fails closed. Audit rows older than
`retention_max_age_days` are purged at startup and hourly thereafter.

The audit log covers model `download`, `load`, `unload`, and `inference`
actions. The actor is the authenticated principal, or `local` when the matched
route is open. Each record carries its request ID, organization, token ID,
action, outcome, and error code. The engine writes an intent row before the
side effect, so if the database fails, the request is rejected and no unaudited
action happens. If updating the outcome fails after the side effect, the engine
logs the failure and the durable intent row stays.

Model asset settings:

- `model_root` is the only directory the engine may read assets from or write
  them to. Names are joined as single validated segments; traversal, absolute
  paths, and symlink escapes are rejected.
- `max_model_bytes` bounds every acquisition and load.
- `max_loaded_models` is the capacity policy. A positive value rejects a load
  that would exceed it; `0` disables the limit explicitly.
- `download_concurrency` and `download_timeout_ms` bound acquisition work.
  `download_timeout_ms` covers a whole download. `download_idle_timeout_ms` ends
  one whose source sends nothing for that long, with `model.source_timeout`; `0`,
  the default, sets no such limit.
- `model_source_allowlist` restricts remote acquisition to those hosts. `local`
  sources are relative to `model_root`; `file://` URLs are rejected.

The scaffold loads configuration at startup. A supervisor drives live reload.
The SIGHUP hook exists, but it does not reload a running engine yet.

## Logging

The engine writes one JSON object per line to stdout and leaves collection to
the container runtime or systemd journal. `RUST_LOG` sets the filter and
defaults to `info`; use a crate or target filter such as
`torviello_engine=debug` for diagnosis. Records carry `timestamp`, `level`,
`target`, `fields`, and a `correlation_id` for the startup event. Do not put
tokens, passwords, or key material in log fields. Secrets come in through the
environment and are never written to the log stream.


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
concrete URL. Setting `default_public = true` makes every unlisted route public,
except the changes that need the admin role (below); keep it false when the bind
address is not loopback.

The lists name paths, not methods. A change that needs the admin role (`POST` and
`DELETE` on the model registry, `DELETE /system/logs`) still needs an
administrator's token when its path is public.

Cancelling a download (`DELETE /models/{modelId}/download`) needs a token too,
with the operator role that starting one needs.

## Rate limiting

`rate_limit_per_minute` (`TORCH_RATE_LIMIT_PER_MINUTE`, default 120) sets two
separate budgets of that size for the whole process: one for requests with a
valid token and one for everything else, including missing and bad tokens and
public routes. Anonymous traffic therefore cannot lock out an authenticated
caller. The limit is not per caller or per address. Health and metrics routes
are never limited while they are public. After a failed JWKS fetch, the engine
waits 10 seconds before it asks the identity provider again.

## API reference

The engine serves an embedded Scalar reference at `/docs` and the OpenAPI
document at `/openapi.yaml`. Both work offline: Scalar is bundled in the binary
and does not call a CDN.

## Accelerators

```toml
[accelerators]
vulkan = true
metal = true
```

`vulkan` and `metal` select the TorchScript device when the binary was built
with the matching feature and a one-op tensor executes on the device. Metal is
requested before Vulkan when both are enabled. `accelerator_fallback` sets what
happens when that request cannot be met:

| Value | Behavior |
|---|---|
| `cpu` (default) | Run on the CPU. `GET /health/ready` reports `fallback_reason` (`not_compiled`, `device_unavailable`, or `device_exec_failed`) and the engine logs `accelerator_fallback` at warn level with a `reason_code`. |
| `fail` | Refuse to start: exit status 2 and an `accelerator_refused` log at error level with the `requested` backend and `reason_code`. Use it on hosts that must never run on the CPU by accident. |

Any other value is a configuration error (exit status 2); the environment
override is `TORCH_ACCELERATOR_FALLBACK`. Startup logs one `accelerator_selected`
event (and `accelerator_probe` for an executing device). The readiness body and
the model slot report the actual device; see the
[backend matrix](BACKEND_MATRIX.md) for the fields and reason codes. The other
accelerator keys (`cuda`, `rocm`, `directml`) are reserved: no Cargo
feature or provider exists, so enabling one fails startup with
`model.backend_unavailable` rather than claiming support.

### CoreML on Apple silicon

Set `coreml = true` under `[accelerators]` to run ONNX image classifiers on the
Neural Engine. It needs a macOS build with the `onnx` feature, which the
downloadable engine has. It is off by default because it computes in fp16:
on the classifiers of our catalog, scores differ from the CPU by a few hundredths
at most (a head with very large outputs can differ more), and two classes that the
CPU scores almost alike can change places. Check your own model before you rely on it.

**Version 1.3.0 gave wrong answers here.** With `coreml = true` on macOS, an
ONNX classifier whose input has an open height and width (as both models of the
catalog do) could answer from one pixel of its last layer instead of all of
them: wrong classes, with no error and no log line. It did so for models that end
in a global average pool, as most image classifiers do. The ResNet-18 of our
benchmarks, whose sizes are fixed, was measured and answered correctly; no other
model with fixed sizes was measured. With `coreml` off every model was answered
correctly. Until you have updated, leave `accelerators.coreml` off.

- The image sizes are fixed from the registry entry before CoreML compiles the
  model. An input axis that stays open (no name, or one name for two sizes)
  keeps the model off CoreML (`input_shape_open`).
- What CoreML compiled is compared with the CPU before it is first used: a few
  fixed pictures go through both, and the scores are compared as you get them
  (after softmax; a model that answers in probabilities, by those). A score more
  than 0.1 apart keeps the model off CoreML (`answers_differ`). With three
  classes or more the outputs behind the scores are compared too: always for a
  model that gives raw outputs, and for one that answers in probabilities when
  its scores hardly move (the CPU's top score is below 0.5 on every picture).
  This finds most gross faults, such as a graph that pools one pixel or swaps
  colour channels. What stays hidden: a head whose confident answer to the three
  pictures does not change can hide a fault. That is so for a head of two
  classes, for one that answers in probabilities, with any number of classes,
  and, rarely, for swapped colour channels with more classes. It does not find
  small losses of precision, and does not show that the two agree on your
  pictures.
- A comparison that cannot be made (the CPU gives a value that is not a number,
  or either side cannot run the pictures) is `check_failed`: the model does not
  use CoreML this time, nothing is kept, and the next load tries again. When the
  disk takes no more, the reason is `disk_full`.
- The result is kept beside the compiled model with what it was reached with: the
  engine version, ONNX Runtime, the macOS build, the chip and the names of the
  compiled graphs. Later loads do not repeat the comparison unless one of these
  changes or another graph appears (a model folder that moved gets one). Without
  a verdict that holds, the model is compiled in a new folder beside the old one,
  compared, and only then put in its place, so a verdict never covers a graph
  that was not compared. The event is
  `coreml_answers_checked` (`difference`, the largest difference of a score;
  `logit_difference`, of an output against the spread of all of them;
  `top_score`, the CPU's highest score on the pictures; `agrees`; `check_ms`).
- The first load compiles the model and keeps the result next to the asset, in a
  folder named `.coreml-` plus the asset's digest, under the input size. Later
  loads reuse it. You can delete the folder; the next load builds it again. What
  version 1.3.0 compiled there is removed when the model is loaded.
- Leave room on the disk: what is compiled takes about twice the model's size
  (204 MB for our ResNet-50), and while a model is compiled anew the old copy is
  still there. What a killed load left behind is removed by the next load of the
  model once it is an hour old.
- If CoreML cannot run the whole model, the engine logs `coreml_session_failed`
  with a reason. With `accelerator_fallback = "cpu"` the model then runs on the
  CPU, and its slot and its answers report `cpu`; with `fail` the load is
  refused. Models need not share a device: `GET /models` gives the `backend` of
  each loaded one, and the `device` of `GET /system` is what the engine would
  choose.
- Detection, speech and tensor models stay on the CPU.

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
its CPU-bound work on a blocking thread, never on a request-handling thread. At
most `inference_permits` inferences run at once (`TORCH_INFERENCE_PERMITS`,
default the logical core count, 1 to 1024). A request that finds every permit
busy is not queued. The engine answers it at once with HTTP 429 `rate_limited`
and a `Retry-After: 1` header. A WebSocket media message gets an `error`
message with the same code, and the session stays open. A running inference
cannot be interrupted, so the permit and the model reference are held until the
inference thread finishes, even if the client has already disconnected. Raise
the permits only after a runner report shows headroom. A sustained
`inference_shed` log (warn, at most once a second, fields `route`,
`queue_depth`, `limit`) or growth of the `inference_shed_total{route}` counter
means the engine is saturated. The startup `pool_config` record (info) states
the values in force. A value of 0 permits is refused at startup with exit
status 2.

`inference_intra_threads` (`TORCH_INTRA_THREADS`, default 0) sets libtorch's
intra-op thread count per inference when it is above 0; 0 keeps libtorch's own
default so outputs do not change. Raise or lower it only with a runner report.
The engine applies it once at startup for the whole process, and if `permits`
times intra-op threads exceeds the core count, the CPU is oversubscribed. A
different thread count can also change the summation order inside libtorch, so
outputs are only promised to be bit-identical at 0. The maximum value is 1024,
and the `pool_config` record states it.

## Classify micro-batching (opt-in)

Off by default (ticket 0065, lane B). `inference_batch_max`
(`TORCH_BATCH_MAX`, default 1, 1 to 64) lets concurrent `/classify` requests
for the same model share one forward pass of up to that many rows under one
inference permit; At 1, requests skip the batcher and take the unbatched path.
Batching needs the prepare stage: with `inference_batch_max` above 1,
`inference_prepare_slots` (`TORCH_PREPARE_SLOTS`) must be above 0, otherwise
startup is refused with exit status 2. `inference_batch_wait_us`
(`TORCH_BATCH_WAIT_US`, default 0, at most 50000) is the longest a request may
wait for company; a request with no other request queued or running never
waits. `inference_batch_queue` (`TORCH_BATCH_QUEUE`, default
`inference_batch_max` times `inference_permits`, 1 to 4096) bounds the
requests waiting for a batch; a full queue is answered at once with HTTP 429
`rate_limited` and counted in `inference_shed_total`. Each request is ranked
with its own `top_k`. Batched scores match single-request scores within a
relative 5e-5, though not bit for bit. Batching helps only if the CPU runs a
batch faster per image than single images, so measure before you enable it.
Events: `stage_config` (info, once at startup), `batch_formed` (debug: `size`,
`wait_us`, `reason` full or timeout) and `batch_shed` (warn, at most once a
second, field `queue_len`); the `batch_size` histogram counts rows per
forward. A rising `batch_shed` means raising `inference_batch_queue`.

## Models added while the engine runs

From 1.4.0, as is everything in this section.

`POST /api/v1/models` adds a model and `DELETE /api/v1/models/{modelId}` removes
one. Both take effect at once and need no restart. Added models are kept in
`<model_root>/user-models.toml`, which the engine writes; the registry file is
never changed.

A model folder that takes no new files, such as a read-only mount, does not stop
the engine: it warns `import_folder_unavailable` and adding a model with its file
does not work.

To add a model with its file, put the file in `<model_root>/import/` and name it
in `import_file`. The engine checks its size against `max_model_bytes` and its
sha256 against `asset_digest`, then moves it into the model's folder. A refused
registration leaves the file where it was, unless a newer file has taken its name
by then: both stay, the refused one as `recovered-<id>.<extension>`
(`import_renamed`). Registering the same descriptor again
for a model that already has its files changes nothing: `import_file` is ignored
and the file stays in `import/`. Registering does not load the model:
load it to see that it works, and delete it if it does not.

If the engine or the computer stops while a model is being added, the file can
be left in `<model_root>/<id>/` as `asset.bin` or `asset.bin.tmp`, and the model
is not listed. Move that file back to `<model_root>/import/` before you add the
same id again: adding it writes over the file.

Deleting a model you added removes its files and its entry. Deleting a model of
the registry file removes its files only, so it is listed as not downloaded. A
model that is loaded, loading or downloading is not deleted (409).

At start the engine deletes the unfinished downloads that an earlier run left in
`<model_root>/.staging/`. A file it was still checking when it stopped is not
deleted but moved back to `<model_root>/import/`, under its own name, or as
`recovered-<id>.<extension>` when that name is taken or too long to have been
kept. If it cannot be moved it stays in `.staging/` and the next start tries
again. Nothing is touched while another engine runs on the same folder
(`staging_leftover_removed`, `staging_import_returned`, `staging_import_kept`,
`staging_not_claimed`).

`DELETE /models/{modelId}/download` cancels a running download (202, the job as
`cancelled`; 409 `model.no_download` when none is running). The partial file is
removed and the model can be downloaded again at once. A download that finds the
disk full fails with `model.storage_full` (status 507); one that cannot reach the server with
`model.source_unreachable`, and one the server answers with an error with
`model.source_unavailable`. A failed download logs `download_failed` (warn:
`model_id`, `reason`).

Responses of `/classify`, `/detect`, `/infer`, `/tts` and `/stt` name the model
in the `x-model-id` header, errors included once the model was found loaded.

## Running under a parent process

From 1.4.0.

Once bound, the engine logs `listening` with `address` and `port`. With
`TORCH_PORT=0` the system picks a free port, and a parent reads it from that line
on the engine's standard output; no other program can have taken it in between.

With `TORCH_EXIT_ON_STDIN_CLOSE=true` (default `false`) the engine stops when its
standard input ends, the way it stops on SIGTERM, so it does not outlive the
process that started it. What arrives on standard input is ignored. The graceful
stop is then limited to 3 s, whatever `shutdown_timeout_ms` says beyond that, and
the process ends within 5 s. When the engine is too busy to run that stop, it
ends itself 4.5 s after the end of input (`forced_stop`, exit status 1). Do not set it when standard input is `/dev/null`:
the engine would stop at once. Any value but `true` or `false` is refused at
start.

The engine does not start when `user-models.toml` cannot be read
(`registry_unreadable`). If a later registry file defines an id that you had
added, the registry file's entry is served (`registry_entry_shadowed`, warn).
The other events are `model.registered`, `model.registration_denied` and
`model_deleted`; a save or removal that fails is `user_registry_unwritable` or
`model_files_not_removed`.

## Image preparation per model

From 1.4.0.

A model registry entry says how its pictures are prepared. With none of these
five keys, the picture is stretched to `input_width` by `input_height` and
scaled to 0..1.

| Registry key | Default | Meaning |
| --- | --- | --- |
| `resize_shorter` | `0` | Resize the shorter side to this many pixels, keep the shape, then crop the centre to the input size. `0` stretches instead. |
| `resize_filter` | `"triangle"` | `"triangle"` or `"bicubic"`, for either kind of resize. |
| `resample` | left out | `"pillow"` prepares the picture as Pillow does; see below. |
| `image_mean` | `[]` | Subtracted from each channel after scaling to 0..1. |
| `image_std` | `[]` | Each channel is then divided by this. |

A typical public classifier with a 224 by 224 input:

```toml
resize_shorter = 256
resize_filter = "bicubic"
image_mean = [0.485, 0.456, 0.406]
image_std = [0.229, 0.224, 0.225]
```

The longer side of the resized picture is rounded down, and so is the crop
offset. The engine does not start when `resize_shorter` is smaller than the
larger input side or larger than 4096, when it is set on a detection model (a
crop would move the boxes), when only one of `image_mean` and `image_std` is
given, when either does not have one value per input channel, or when a value
is not finite or a deviation is not above zero. It logs
`registry_entry_refused` (error: `model_id`, `reason`), where `reason` names
the key. A registry that does not parse, such as a `resize_filter` other than
the two above or a negative `resize_shorter`, also stops the engine and logs
`registry_unreadable` (error: `reason` from the TOML reader, `line`). A picture
so long and thin that the resize would pass the 256 MiB decode limit is refused
as invalid input.

### The same pixels as Pillow (opt-in)

Most public models were trained and measured on pictures prepared with Pillow.
The engine's own decoder and resize differ from it by a few grey levels, which
can move a score by more than 0.1. A model that has to answer as its maker's
code does takes `resample = "pillow"`:

- a JPEG is read by libjpeg-turbo at full size, never reduced, also on
  `/detect`, whatever `inference_scaled_jpeg` says;
- the resize is Pillow 13.0.0's, byte for byte, bilinear (`"triangle"`) or
  `"bicubic"`, and a colour picture for a one-channel model turns grey as
  `convert("L")` does. The crop offset stays rounded down.

This holds for JPEG and 8-bit PNG. A CMYK, YCCK or lossless JPEG is read by the
engine's own decoder, so its pixels can differ from Pillow's. A 16-bit PNG can
differ too. EXIF orientation is not applied, as without the key.

Some cameras write small flaws into files whose picture is whole. Such a file is
read as Pillow reads it when libjpeg-turbo's first warning is one of these:
stray bytes before a marker, "Invalid SOS parameters for sequential JPEG" (a
scan header that names no last coefficient), an unknown JFIF version, or a
broken ICC colour profile (no profile is applied either way). Any other warning
refuses the file, though the engine's own decoder takes some of those files.

A file that ends early is refused with "This JPEG file is cut off.": one that
never reaches its end marker before the file ends or another picture begins, and
one whose picture data the library says runs
out before the picture is complete, as when a trailer with a marker of its own
follows the cut. Other refusals answer invalid input, also for a cut file whose
following bytes the library takes for damaged data or a damaged header. The library tells only its first warning, so
damage behind a harmless flaw is read as Pillow reads it, not refused. Each
refusal logs `jpeg_refused` (warn: `reason`, one of `cut_off`, `damaged`,
`header`, `too_large`).

The limits on size stay. libjpeg-turbo may hold at most 512 MiB while it works,
which covers a progressive picture of 8,192 a side without colour subsampling
(384 MiB of coefficients), and reads at most 100 progressive scans.

The key needs `input_channels` 1 or 3 (`registry_entry_refused` otherwise), and
a build with `--features turbojpeg`, which needs cmake, and nasm on x86. In a
build without it the model does not load: the answer is
`model.backend_unavailable` with the reason in `detail`, and the event is
`resample_unavailable` (`model_id`, `reason`). libjpeg-turbo is C code
that reads the uploaded bytes
([ADR 0010](adr/0010-libjpeg-turbo-for-large-photos.md)).

## Detector output per model

From 1.4.0.

The registry key `detector_output` says what a detection model answers with.

| Value | The model answers with | Overlapping boxes |
| --- | --- | --- |
| `"rows"` (default) | One `[1, N, 5 + classes]` tensor of `cx, cy, w, h, objectness, class probabilities`, boxes in input pixels. | Removed above `iou_threshold`. |
| `"detr"` | Two outputs, `logits` `[1, N, classes]` and `pred_boxes` `[1, N, 4]` (centre and size, 0 to 1), as D-FINE and RT-DETR do. | All kept. |

A `detr` model needs `format = "onnx"`. A class score is the sigmoid of its
logit, and each box takes its best class; `confidence_threshold` and
`max_detections` apply as usual. A request that names `iou_threshold` for it is
answered, with a warning that the value was ignored (`meta.warnings`, or
`warnings` on the WebSocket). A model without both outputs fails to load, with
`detector_output_missing` (error: `model_id`, `output`). The
engine does not start when the key is set on a model that is not a detector, or
`"detr"` on a format other than ONNX (`registry_entry_refused`), or when the
value is neither of the two (`registry_unreadable`).

## Asset variants and input layout (opt-in)

Both are off by default (ticket 0065, C1 and C6), and neither claims a speedup.
The paired spike found no variant 1.05x faster than the shipped channels-last
asset, and the input layout saves under 1 percent of a ResNet-18 request. The
settings exist so you can measure them.

`model_variant` (`TORCH_MODEL_VARIANT`, `plain`, `frozen`, `channels_last` or
`fused`, default `plain`) picks which sibling asset file of a model to run.
`plain` is `asset.bin` and is exactly today's behaviour, with no new log
record. Any other value reads the model's `manifest.json`, which may list
`"variants": {"frozen": {"file": "asset.frozen.bin", "digest": "sha256:...",
"size_bytes": N}}`; the file must sit next to `asset.bin`. A model that lists
no such variant serves `plain`, so one setting is safe for every model. Any
other value than the four names is refused at startup with exit status 2
(`config_rejected`). The digest of the file about to run is checked at load, as
for `asset.bin`: a mismatch is refused with `model.digest_mismatch`, logs
`asset_digest_mismatch` (warn: `model_id`, `variant`) and logs no selection. A
load that passes logs `asset_variant_selected` (info: `model_id`, `variant`
actually served, `requested`, `digest` the first 12 hex characters). That
record alone shows a wrong or missing variant: `variant` is `plain` while
`requested` is something else. The bench tool writes the variant files and
their digests: `python -m benchlib.variants` (every variant must match the
plain model within a relative 5e-5 before its file is written), and every torch
contender in the competitive benchmark serves the same file through
`BENCH_MODEL_VARIANT`.

`inference_input_layout` (`TORCH_INPUT_LAYOUT`, `nchw` or `channels_last`,
default `nchw`) sets the memory order `/classify` writes the normalized tensor
in. `channels_last` writes `[batch, height, width, channels]` and hands libtorch
a permuted view of logical shape `[batch, channels, height, width]`, so a model
with channels-last weights skips a transposing copy; no `unsafe` is needed. It
applies to `TorchScript` classifiers only. Scores agree with the default within
a relative 5e-5, and `nchw` is the original code path, bit for bit.

## Several requests at once on an ONNX model

From 1.4.0.

`inference_onnx_sessions` (`TORCH_ONNX_SESSIONS`, default `0`, at most 16) is the
number of ONNX Runtime sessions one model keeps, which is how many requests that
model can run at the same time. `0` means two on CoreML and one on the CPU. It is
never higher than `inference_permits`.

On the CPU, raise it together with `inference_intra_threads`: divide the cores by
the sessions (4 cores: 2 sessions of 2 threads). It helps only when several
clients share few cores: with 2 clients on 2 cores, ResNet-18 answered 1.19 times
as many requests. A lone request then uses fewer cores and takes longer, and every session keeps its own copy of the model in
memory. The `onnx_sessions_ready` log line shows the count in use. `1` restores
one request at a time. TorchScript models ignore this setting.

## Large photos at a reduced size (opt-in)

`inference_scaled_jpeg` (`TORCH_SCALED_JPEG`, default `false`) makes `/classify`
open a large JPEG directly at 1/2, 1/4 or 1/8 of its size, whichever is the
smallest that still covers the model's input. Everything else, including PNG,
CMYK and images that cannot shrink, keeps the regular decoder. `/detect` is not
affected.

- **Scores change slightly**, because the pixels are not exactly the same. Compare
  predictions on your own photos before you turn it on.
- **It uses C code.** libjpeg-turbo reads the uploaded bytes, so a memory bug in it
  could be a security problem. The regular decoder is written in Rust. The engine
  checks the declared size first and limits the library's memory and scan count
  ([ADR 0010](adr/0010-libjpeg-turbo-for-large-photos.md)).
- It needs a build with `--features turbojpeg`, which needs cmake, and nasm on x86.
  The downloads do not include it. Without the feature, `true` is refused at
  startup with exit status 2 (`config_rejected`).

`stage_config` logs the setting at startup, and `prepare_done` (debug) counts the
images that took this path in `scaled`.

## Freeze at load (opt-in)

Off by default (ticket 0065, C5) and no speedup is claimed: the paired spike
found freeze and `optimize_for_inference` add nothing over the shipped
channels-last asset. `freeze_at_load` (`TORCH_FREEZE_AT_LOAD`, default `false`)
makes the loader freeze each plain `TorchScript` asset once through libtorch
(`torch::jit::freeze_module` then `optimize_for_inference`) and serve the
result. The frozen copy is written beside the asset as
`<model_id>.asset.freeze-<digest12>.pt`, named after the verified source digest
so a changed asset is never served from a stale freeze, with a `<name>.sha256`
sidecar holding the digest of the frozen file. The engine writes it through an
exclusive-create partial file with a random name, and refuses a symlink or
another user's file at the cache path. The next load reuses the copy only when
its digest equals the sidecar; a mismatch or a missing sidecar refreezes. There
is no fallback directory. If the model directory is not writable and holds no
valid cache, the load is refused. The load logs `asset_variant_selected` (info:
`variant` `freeze_at_load`); a freeze that fails logs `freeze_failed` (warn:
`model_id` only) and refuses the load. The call needs the separate
`torviello-freeze-shim` crate, built with `--features freeze-shim` against the
libtorch in `LIBTORCH`; asking for the flag in a build without the feature is
refused at startup with exit status 2 (`config_rejected`). Flag off is today's
behaviour. The only `unsafe` code in the workspace is in that crate (ADR 0008).

## Asset digests and catalog freshness

Each load hashes the model file and checks the digest against the manifest.
`digest_cache` (`TORCH_DIGEST_CACHE`, default `true`) reuses a digest the
engine computed earlier while the file's length, mtime, inode and ctime are
unchanged and the file is older than two seconds (owner decision, ticket 0078).
Any write to the file moves its ctime, and a process without root cannot set it
back, so a changed file is always hashed again. Corruption that never touches
the file's metadata (bit rot) is caught only with the flag off, because then
every load hashes the file. A reused digest logs `asset_digest_reused` at
debug.

`GET /models` and every ready check serve a checked catalog entry for up to 250
ms without touching the disk. After that the engine checks the entry's file
stamp again. So it sees a change made outside it (a file edited, truncated or
removed) at most 250 ms late. It sees a model it commits itself at once.

## ONNX Runtime backend

The downloads include it; a source build needs `--features onnx`. Register a
model of any task with `format = "onnx"`; the asset digest is verified at
load exactly as for `torchscript` and a mismatch is refused with
`model.digest_mismatch`. A classifier takes f32 NCHW and gives the same logits
tensor, softmaxed in the shared output path. Scores agree with `torchscript`
within a relative 5e-5 (parity test `T-ONNX-1`). `inference_intra_threads`
(`TORCH_INTRA_THREADS`) sets the ONNX Runtime intra-op threads; 0 keeps its
default. Each ONNX session runs one forward at a time (see `inference_onnx_sessions`). Each successful load
logs `backend_selected` (info: `model_id`, `backend` `torchscript` or `onnx`).
A binary built without the feature answers an `onnx` load with
`model.backend_unavailable`. The dependency is `ort` 2.0.0-rc.15 (no stable 2.x
exists), licence MIT OR Apache-2.0, with ONNX Runtime itself MIT. Its
`download-binaries` feature fetches the prebuilt ONNX Runtime from the network
at build time, so only `--features onnx` builds (including `--all-features`)
need network access; default builds never compile `ort`. Measured on this CPU,
ONNX Runtime was slower than the shipped `TorchScript` ResNet-18 asset (ticket
0065, Task 0), so nothing here claims a speedup.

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
experiment (ticket 0065). The allocator decision stays with ticket 0061 and
needs evidence from the `performance-cpu` runner, never local timings.
