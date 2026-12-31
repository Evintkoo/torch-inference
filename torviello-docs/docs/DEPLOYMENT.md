# Deployment and Rollback

Copyright (c) 2026 Torviello.

## Deployment profiles

- `cpu` (what the downloads are): from `torviello-engine/`, `cargo build --release --no-default-features --features engine,onnx`.
  It runs ONNX models. Without `onnx` the engine starts but can run only the reference test format.
- `persistence`: adds SQLite persistence (`--features persistence`).
- `telemetry`: adds the OpenTelemetry propagation surface (`--features telemetry`).
- `full`: persistence (SQLite), telemetry, and TorchScript (`--features full`).
  The local database stays embedded; no external database server is required.
- `vulkan`: Vulkan-first TorchScript execution (`--features vulkan`, which
  implies `torchscript`). It selects the Vulkan device when libtorch was built
  with `USE_VULKAN=1` and a device is available; otherwise it falls back to CPU
  and reports `cpu`. The downloadable CPU libtorch is not sufficient, and
  macOS requires MoltenVK.
- `metal`: Metal execution on macOS (`--features metal`, which implies
  `torchscript`). It uses the MPS device and falls back to CPU when unavailable.
- `coreml` has no Cargo feature of its own: a macOS build with `onnx` can use it
  once `coreml = true` is set. See [CONFIGURATION](CONFIGURATION.md).
- `cuda`, `rocm`, and `directml` have no Cargo feature or provider.
  Enabling one in configuration fails startup with `model.backend_unavailable`
  rather than silently claiming support.

Build the bundle with `python packaging/torviello_package.py build --profile
engine --offline` (or `full` for the complete package). The engine-only bundle
contains the backend binary and operator documents. The full bundle adds SQLite
persistence, telemetry, and TorchScript. Deploy with the signed release bundle
and verify the checksum and SBOM before starting the service. The default bind
is `127.0.0.1`. Remote deployments must terminate TLS 1.3 at the reverse proxy
and set an allowed CORS origin.

The release workflow publishes the CPU engine image to
`ghcr.io/evintkoo/torch-inference-engine` on every release tag. The images for
1.0.0 and 1.1.0 do not start: the model registry is not where the engine looks
for it. Use 1.2.0 or later, or build the image from a checkout:

```sh
docker build -f torviello-engine/containers/Dockerfile -t torviello-engine:local .
docker run --rm --network host \
  -v torviello-state:/var/lib/torviello \
  -e TORCH_AUTH_JWT_SECRET="$(openssl rand -hex 32)" \
  torviello-engine:local
```

The image binds `127.0.0.1` by default because local HS256 is loopback-only.
Host networking keeps that bind reachable only from the Docker host (Linux).
Docker Desktop without host networking must use the OIDC profile below; do not
expose a shared-secret profile on a published container interface.

Hosted deployments use OIDC instead of the local shared secret:

```sh
docker run --rm -p 127.0.0.1:8000:8000 \
  -e TORCH_HOST=0.0.0.0 \
  -e TORCH_AUTH_MODE=oidc \
  -e TORCH_OIDC_ISSUER=https://issuer.example \
  -e TORCH_OIDC_AUDIENCE=torviello-engine \
  -e TORCH_OIDC_JWKS_URL=https://issuer.example/.well-known/jwks.json \
  torviello-engine:local
```

A reverse proxy in another container must reach the engine on a shared network;
set `TORCH_HOST=0.0.0.0` only for that OIDC profile and restrict the published
port at the proxy or host firewall. In that profile the OIDC token check is the
network boundary, so never combine `0.0.0.0` with local HS256.

A release is made only from a commit that is on `main`: the `Release` workflow
stops a tag anywhere else.

Release images are signed keyless with cosign and pushed by digest. Verify the
signature against the release workflow identity before deploying:

```sh
cosign verify ghcr.io/evintkoo/torch-inference-engine:latest \
  --certificate-identity-regexp 'github.com/Evintkoo/torch-inference/.github/workflows/release.yml@refs/tags/' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

The engine is a resource server. It validates tokens but does not host login,
password recovery, MFA, or device authorization; the OIDC provider and the
client applications handle those.

The engine image is CPU-only and runs the `engine` profile: ONNX Runtime linked
in, without the `persistence` or `torchscript` features. No full image with
TorchScript and SQLite is published until the libtorch runtime is packaged with
the binary. Keep models on a volume at `/var/lib/torviello`. A locally built
persistence-enabled image writes SQLite there too: back it up before upgrades,
and do not run two containers against the same file because SQLite permits only
one writer.

## Compose and Kubernetes

[The deployment runbook](../../torviello-serve/RUNBOOK.md) covers a generic
Linux VM with Compose and a single-replica Kubernetes deployment (1.30 or
later), each with a private and a public auth path. What has been checked:

- The image and both Compose files ran locally on arm64 with Docker Desktop.
- The Kubernetes manifests pass client-side schema validation. They have not
  been applied to any cluster.
- The amd64 image, a Linux VM and an OIDC login have not been tried.

There is no autoscaling, no support for more than one replica, and no Helm
chart.

Requests without a valid token share one rate-limit budget, and authenticated
requests share another. Public health and metrics routes are exempt.

`GET /metrics` is public by default for local scraping. Keep it on a private
interface or move `/metrics` to `private_routes`. Do not expose an open metrics
endpoint to the internet. For the exported series, alert rules, and local run
command, see
[monitoring/README.md](../../torviello-serve/monitoring/README.md).

A release is cut from `main` only: a version tag on a commit that is not on
`main` releases nothing, the engine-only downloads and the image included.

## Rollback

1. Stop the service with SIGTERM and wait for the graceful shutdown timeout.
2. Restore the previous signed artifact and database migration checkpoint.
3. Start the prior release and check `/health/ready`.
4. Confirm error rate and latency return to the SLO baseline.
5. Record the rollback reason, actor, and evidence in the incident log.

Database migrations are forward-only, so rollback uses the pre-migration backup
or the previous release's compatible schema.
