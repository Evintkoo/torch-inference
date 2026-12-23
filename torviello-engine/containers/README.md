# Containers

Copyright (c) 2026 Torviello.

Container definitions live here; release and package definitions live in
`packaging/` (ED-024, REL-01.01).

## Build and run

From the repository root:

```sh
docker compose -f torviello-engine/containers/compose.yaml --profile cpu up --build
```

The default image builds the engine-only profile, runs as the unprivileged
`torviello` user, binds `127.0.0.1:8000` inside the container, and includes the
project and third-party notices under `/usr/share/doc/torviello/`. Compose
publishes it on `127.0.0.1:8000` only.

## Scope

- `Dockerfile` builds the `engine` release profile (`engine,onnx`). The `full` profile needs a
  prepared libtorch cache and is not built by this image.
- Vulkan and Metal are implemented in the TorchScript adapter but need a
  libtorch built for the target device. The published engine image is CPU-only;
  an accelerator container needs its own prepared runtime and smoke test.
- Release tags publish the CPU engine image to
  `ghcr.io/evintkoo/torch-inference-engine` with semver, commit, and `latest` tags,
  after starting it and calling it. The 1.0.0 and 1.1.0 images do not start;
  use 1.2.0 or later.
- Models, and SQLite in a `persistence` or `full` build, live under
  `/var/lib/torviello`; the compose file mounts a volume there.
- The base images are pinned by digest.
- Cloud VM and Kubernetes deployment:
  [torviello-serve/RUNBOOK.md](../../torviello-serve/RUNBOOK.md).

## Validation

Apply [HPA-4](../../torviello-enforcer/requirements/assurance-standard.md) to
every change here. From the repository root:

```sh
docker compose -f torviello-engine/containers/compose.yaml config --quiet
uv run --project torviello-enforcer --locked pytest torviello-engine/packaging/tests
```

A compose file that renders is not a published image: record the CI image
build and smoke run as release evidence (REL-01).

## Status

The CPU engine Dockerfile and compose file are defined; the image was built and
run locally on arm64 (ticket 0083). No accelerator image exists, and no
published release image has been verified to start.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
