# torviello-serve

Model serving layer. Brand message: Serve models with predictable behavior.

Deployment and serving artifacts for this unit — container images, compose or
deploy manifests, environment and runtime configuration, monitoring dashboards
— live inside this unit, never at the repository root. See the root `README.md`
root-hygiene section and root `AGENTS.md`.

## Layout

- `domain/` — domain model, invariants, and ownership.
- `specifications/` — use cases, requirement IDs, and acceptance criteria; the page follows
  [ui-guidelines.md](specifications/ui-guidelines.md).
- `contracts/` — machine-readable interfaces and event schemas.
- `src/` — the local app's server: `domain/` (rules), `application/` (the engine), `infrastructure/` (files, network, browser).
- `tests/` — unit, contract, and integration tests (Rust), and the manifest tests (Python).
- `catalog/` — `catalog.toml`, the models Serve offers; `labels/`, the usual class names (ImageNet 1,000 and COCO 80),
  one per line; `check.py`, which checks and measures the entries with the photos in `photos.txt`.
- `web/` — the page of the local app, Torviello Serve ([web/README.md](web/README.md)).
- `evaluations/` — plans, datasets, reports, and release decisions.

## Packaging

Per [GOV-12](../torviello-enforcer/governance/rules/12-independent-unit-packaging.md), this unit is packageable as an independent, versioned artifact (serving distribution and deployment bundle); its packaging manifest, version, and build command live inside this unit, never at the repository root. Status: [packaging](packaging/README.md) builds one download per system with Serve and its engine; only the macOS one has been built, and none is released.

## Install

From version 1.4.0, once a release holds the download; the [install guide](../torviello-docs/docs/INSTALL.md#torviello-serve) says
what to expect and what this version does not do. A signed macOS download that a browser fetched needs the internet the
first time it starts: a bare program carries no notarisation ticket, so macOS asks Apple.
`curl` sets no quarantine flag, so macOS starts the programs; nothing is run with
`sudo` and no protection is switched off. A file that a browser downloaded stays as the system marked it.

```sh
# macOS with Apple silicon; on Linux x86_64 put linux-x86_64 for macos-arm64, and sha256sum for shasum -a 256
base=https://github.com/Evintkoo/torch-inference/releases/latest/download
curl -fLO $base/torviello-serve-macos-arm64.tar.gz && curl -fLO $base/checksums.txt \
  && grep ' torviello-serve-macos-arm64.tar.gz$' checksums.txt | shasum -a 256 -c - \
  && tar -xzf torviello-serve-macos-arm64.tar.gz -C "$HOME" && "$HOME/torviello-serve/torviello-serve"
```

```powershell
# Windows x86_64
$base = "https://github.com/Evintkoo/torch-inference/releases/latest/download"
$zip = "torviello-serve-windows-x86_64.zip"
Remove-Item $zip, checksums.txt -ErrorAction SilentlyContinue
curl.exe -fLO "$base/$zip"; curl.exe -fLO "$base/checksums.txt"
$sum = $null
$sum = (Get-FileHash $zip -Algorithm SHA256).Hash
if ($sum -and (Select-String -Quiet -SimpleMatch "$($sum.ToLower())  $zip" checksums.txt)) {
  tar.exe -xf $zip -C $HOME
  if ($LASTEXITCODE -eq 0) { & "$HOME\torviello-serve\torviello-serve.exe" }
} else { "The download does not match its checksum." }
```

## Validation

Run this unit's test categories from `tests/`, then record evaluation evidence in `evaluations/`. Follow `GOV-06` through `GOV-10` in `torviello-enforcer/governance/`.

## Local app

A Rust program that shows Serve's page on `127.0.0.1` and answers only that
page: a request of another web page is refused, and a link to Serve still opens
it. Programs on this computer may call it. It runs `torviello-engine` as a child, passes the listed calls to it under
`/engine/` and keeps the last hour of requests in memory. The build puts the page from
`web/dist` into the program; `TORVIELLO_SERVE_WEB_DIST` names another folder
with an `index.html`, such as the one of the tests. Set it for one command at a
time: exported in a shell it would also reach a release build, which then warns.

The tests run the real engine. Build it first, or name one in
`TORVIELLO_ENGINE_BIN`. The `turbojpeg` feature builds libjpeg-turbo, which
needs cmake, and nasm on x86; the catalog's models do not load without it.

```sh
(cd torviello-engine && cargo build --locked -p torviello-engine --features onnx,turbojpeg)
cd torviello-serve
cargo fmt --all --check
TORVIELLO_SERVE_WEB_DIST=tests/fixtures/page cargo clippy --all-targets --locked -- -D warnings
TORVIELLO_SERVE_WEB_DIST=tests/fixtures/page cargo test --locked
```

### A person's own models and settings

`POST /api/models/import` writes the file into the model folder as it arrives,
has the engine register, load and run it once, and keeps it only if that works.
An interrupted import is removed, at once or at the next start of Serve.
Settings are kept in `settings.json` in the data folder; a file that cannot be
used is kept as `settings.json.broken` and the first values are used.

### Catalog check

```sh
torviello-serve/catalog/check.py measure --record   # debug build of Serve, release build of the engine
torviello-serve/catalog/check.py release            # fails unless every entry may be released
```

`measure` compares the engine's answers with ONNX Runtime given the preparation
in the config published with each file (Pillow 13.0.0, pinned), on the photos of `photos.txt` (those without a path
are in a folder of your own, `--photos-dir`; git does not hold them). It
measures memory, and measures speed only with a release engine on a calm
computer. Every entry asks the engine for `resample = "pillow"`, so both
sides read the same pixels. The crop offsets stay rounded down, as in the
preprocessor of the ONNX repository each file comes from; torchvision, which
some of the models were first measured with, rounds them to the nearest pixel.
It writes `check.md` and `results.json` under `evaluations/reports/`.

The program lists and downloads only entries marked `passed`, which `--record`
writes when every check held and the speed was measured. The unit test
`release` fails when such an entry, its labels or the photo list changed since.
A debug build of Serve takes another catalog file with `--catalog <file>`.

## Self-hosted deployment

- `containers/`: engine image and two Compose files (private, public).
- `kubernetes/`: private base and a TLS ingress overlay.
- [RUNBOOK.md](RUNBOOK.md): one VM path and one Kubernetes path.
- `pyproject.toml`, `uv.lock`: the manifest tests
  (`uv run --directory torviello-serve --locked pytest`).

## Status

Self-hosted deployment support and the local app (images only); no managed
service. The local app is part of the releases from version 1.4.0 on; what stage 1
has proven and what is open is in the [stage 1 plan](evaluations/2026-12-30-stage-1-plan.md#proof-log). The image and the
manifests exist and the manifest tests pass. The image was built and run
locally on arm64 (ticket 0083). Nothing has been deployed to a cloud VM or a
Kubernetes cluster, the amd64 image was not built, no image is published, and
no release evidence is recorded. CI runs the manifest tests in `rules-check` and
the local app's checks in `serve`. `contracts/openapi.yaml` and
`contracts/serve-api.md` cover what the app answers.

Design ownership (GOV-12.09): all reusable design (UI components, layout, styles, tokens, brand assets, icons) goes in `torviello-design/`; other units import it and never keep their own copy.
