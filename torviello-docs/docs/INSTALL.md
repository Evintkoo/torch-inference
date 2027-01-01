# Installation

Copyright (c) 2026 Torviello.

There are two downloads. **Torviello Serve** is the one for trying image models
on your own computer, with a page in your browser. **The engine** is the one for
putting inference into your own software or onto a server.

## Torviello Serve

From version 1.4.0. Until 1.4.0 is on the [releases
page](https://github.com/Evintkoo/torch-inference/releases), this download does
not exist and the commands below fail.

Serve is one download with two programs that belong together. It runs on a Mac
with Apple silicon, on Linux x86_64 and on Windows x86_64. Open a terminal,
copy the command for your system and press Enter. It downloads Serve, checks
the file, unpacks it into your home folder and starts it. Nothing needs
administrator rights.

macOS:

```sh
base=https://github.com/Evintkoo/torch-inference/releases/latest/download
curl -fLO $base/torviello-serve-macos-arm64.tar.gz && curl -fLO $base/checksums.txt \
  && grep ' torviello-serve-macos-arm64.tar.gz$' checksums.txt | shasum -a 256 -c - \
  && tar -xzf torviello-serve-macos-arm64.tar.gz -C "$HOME" && "$HOME/torviello-serve/torviello-serve"
```

Linux:

```sh
base=https://github.com/Evintkoo/torch-inference/releases/latest/download
curl -fLO $base/torviello-serve-linux-x86_64.tar.gz && curl -fLO $base/checksums.txt \
  && grep ' torviello-serve-linux-x86_64.tar.gz$' checksums.txt | sha256sum -c - \
  && tar -xzf torviello-serve-linux-x86_64.tar.gz -C "$HOME" && "$HOME/torviello-serve/torviello-serve"
```

Windows (PowerShell):

```powershell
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

### First use

1. Your browser opens the page. If it does not, open the address the terminal
   shows. It is `http://127.0.0.1:8421`, or a number up to 8431 when that one is
   taken.
2. The page offers a small model (MobileNetV4, 15 MB) with its size and its
   licence. Press Download. It is downloaded from Hugging Face, not from us. It is
   a converted copy of the maker's model.
3. Drop a photo on the page. The names it finds and the time it took appear
   beside the photo.

Keep the terminal window open while you use Serve. To stop it, press Ctrl+C
there. To start it again, run `~/torviello-serve/torviello-serve` (Windows:
`& "$HOME\torviello-serve\torviello-serve.exe"`). A second start opens the page
of the one that runs.

### What this version does not do

- Images only: naming what is in a photo and finding objects. No chat, no
  speech.
- Your own model must be an ONNX file of up to 1 GiB, a classifier or a
  detector. YOLOv8 models do not work.
- As many models are loaded at once as Settings allows: 4 unless you change it.
- Every program and every logged-in user of this computer can use Serve while it
  runs. Other computers cannot reach it.
- A new port in Settings takes effect when you stop Serve and start it again.
- On a Mac the Neural Engine is off at first. Turned on in Settings (then
  restart the engine there), it is used for classifiers only. Their scores can
  differ slightly, and two names scored almost alike can change places. A model
  that fails the engine's own comparison with the processor stays on the
  processor; the page says what each loaded model runs on.
- The two classifiers on offer learned from ImageNet, whose terms allow research
  use only. Read the licence note of a model before you use it for more.
- The macOS programs may not be signed, and the Windows and Linux programs are
  not. Start them with the commands above. Files fetched by these commands are
  not marked as downloaded from the internet. A copy that a web browser
  downloads is marked: macOS then does not start an unsigned one, and Windows
  warns first.
- It was tried on macOS 26.6.2 on an Apple M4. Linux and Windows will be tested
  by machine at each release; no person has tried them. The Linux programs are
  built on GitHub's current Ubuntu image, so an older Linux may not start them.

On one computer (Apple M4, macOS 26.6.2) all three models on offer answered on
24 photos as the preparation published with each file does. The page shows the
time of each answer on your computer.

### Update and remove

To update, stop Serve first (Ctrl+C in its window), then run the command again.
If Serve is still running, on macOS and Linux the command only opens the page of
the old one: stop it and start Serve again. On Windows the files in use cannot be
replaced, so nothing is started: stop Serve and run the command again. Your
models and settings stay: they are in a folder of their own, not beside the
programs.

| System | Models, settings and log |
| --- | --- |
| macOS | `~/Library/Application Support/Torviello Serve` |
| Windows | `%LOCALAPPDATA%\Torviello Serve` |
| Linux | `~/.local/share/Torviello Serve` (or under `$XDG_DATA_HOME`) |

To remove Serve, delete the folder `torviello-serve` in your home folder, the
downloaded archive and `checksums.txt`, and the folder above. If you chose
another model folder in Settings, delete that one too. Trouble: see the
[runbook](../../torviello-serve/RUNBOOK.md#local-app).

## The engine

Each release has one bundle per platform, plus `checksums.txt` and its cosign
signature. The `Release` workflow builds and signs them. The links below always
point at the newest release; the files are on the [releases
page](https://github.com/Evintkoo/torch-inference/releases/latest). The bundle
is the `engine` profile: one self-contained CPU binary, no libtorch.

### What the engine download runs

The `engine` bundle is one self-contained file of about 32 MB (ONNX Runtime is
linked in). It starts, serves the API, health, metrics and the model catalog,
and runs ONNX models and the `reference` test format. A TorchScript model
returns `BackendUnavailable` from it, because that backend is not compiled in.

| Backend | Tasks it runs | Where it is |
| --- | --- | --- |
| `reference` | the lifecycle and contract tests | in the download |
| TorchScript with libtorch | image classification, object detection, tensor models, speech to text, speech synthesis | the `full` build from source |
| ONNX | image classification, object detection, tensor models, speech to text, speech synthesis | in the download (1.1.0 and later) |

The benchmark on the landing page measured the TorchScript build with libtorch,
so its size row is that build, not this download.

| Platform | Download |
| --- | --- |
| macOS, Apple silicon | `torviello-engine-macos-arm64.tar.gz` |
| Linux, x86_64 | `torviello-engine-linux-x86_64.tar.gz` |
| Windows, x86_64 | `torviello-engine-windows-x86_64.msi` (or `.zip`) |

Prefix each name with
`https://github.com/Evintkoo/torch-inference/releases/latest/download/`.

### macOS and Linux

```sh
curl -LO https://github.com/Evintkoo/torch-inference/releases/latest/download/torviello-engine-macos-arm64.tar.gz
curl -LO https://github.com/Evintkoo/torch-inference/releases/latest/download/checksums.txt
shasum -a 256 -c --ignore-missing checksums.txt   # sha256sum on Linux
tar -xzf torviello-engine-macos-arm64.tar.gz
cd share/torviello
../../bin/torviello-engine
```

The engine listens on `127.0.0.1:8000`. It expects the packaged layout
(`torviello-engine/config/default.toml` under the current folder), so start it
from `share/torviello`. In a second terminal, check it:

```sh
curl http://127.0.0.1:8000/health/live    # 200
curl http://127.0.0.1:8000/health         # "degraded" until a model is loaded
```

`/health/ready` returns 503 until a model is loaded, which is expected on a
fresh install. The binary takes no command-line flags: `--help` starts the
server.

On macOS, a bundle downloaded in a browser is quarantined, and Gatekeeper will
refuse the unsigned binary. Clear it once with `xattr -dr com.apple.quarantine
torviello-engine-macos-arm64.tar.gz` before extracting (`curl` downloads are
not quarantined). Platform signing and notarization are not done yet
(REL-01.05).

For a service install, copy the bundle to `/opt/torviello`, keeping the `bin/`
and `share/torviello/` layout, install the systemd unit from
`packaging/systemd/` (Linux), and inject secrets through
`/etc/torviello/engine.env`. The unit runs from `/opt/torviello/share/torviello`
and writes models under `/var/lib/torviello/models`.

### Windows

The engine uses the Microsoft Visual C++ Redistributable (x64, 2015 to 2022), which
is present on current Windows; install it from Microsoft if the engine reports a
missing `VCRUNTIME140.dll`.

1. Download `torviello-engine-windows-x86_64.msi` and check its SHA-256 against
   `checksums.txt`.
2. Run the MSI (double-click, or `msiexec /i <file> /qn` for a silent install).
   It copies the engine to `Program Files\Torviello Engine` and adds its `bin\`
   directory to the system `PATH`.
3. Open a new terminal and run `torviello-engine`, then check
   `http://127.0.0.1:8000/health/live` from a second terminal.
4. Configure with environment variables (`TORCH_CONFIG`, `TORCH_AUTH_JWT_SECRET`,
   `TORCH_PORT`, ...) exactly as documented for the compose deployment.

Verified so far: the macOS bundle from the release workflow was extracted into
a clean directory and started. It answered `/health/live` with
200 and stopped cleanly on `SIGTERM`. The same workflow builds the Linux and
Windows bundles and verifies their manifests, but their clean-host start checks
are still open (tickets 0002 and 0018).

## Build from source

The packaging driver needs Python 3.11+ and the pinned Rust toolchain. It runs
on Windows, macOS, and Linux without a shell script.

```sh
python packaging/torviello_package.py validate
python packaging/torviello_package.py prepare --profile engine
python packaging/torviello_package.py build --profile engine --offline
python packaging/torviello_package.py verify dist/<artifact>.manifest.json
```

`prepare` may use the network; `build --offline` does not. See
[packaging/README.md](../../torviello-engine/packaging/README.md) for profiles, outputs, and the
prepared libtorch-cache limitation for the `full` profile.

## Run and call it

For a step-by-step quickstart (libtorch provisioning, build, model export,
token, start, load, classify, stop), see the engine
[README](../../torviello-engine/README.md#quickstart-macos-apple-silicon-verified-on-this-host).
Readiness (`GET /health/ready`) reports which device is in use under
`accelerator`.

## Upgrade

1. Back up the SQLite database and model registry.
2. Stop the service gracefully.
3. Replace the artifact. There is no separate migration command: a build with
   persistence applies its database migrations when it starts.
4. Start the service and verify readiness.
5. If verification fails, follow the rollback path in
   [DEPLOYMENT.md](DEPLOYMENT.md).

Migration is forward-only, so keep the pre-upgrade backup until the release has
passed its observation window.

### If you used the Neural Engine with 1.3.0

If you ran version 1.3.0 on macOS with `accelerators.coreml = true`, check what
you did with its answers.

**What was wrong:** an ONNX image classifier whose input has an open height and
width (as both classifiers that Torviello Serve offers do) and that ends in a
global average pool could answer from one pixel of its last layer instead of all
of them. The classes were wrong, with no error and no log line. Do not rely on
answers given with that setting for such a model.

**Not affected:** ResNet-18, whose sizes are fixed, answered correctly. Detection
and speech models stayed on the processor, and so did every model with `coreml`
off, which is the default.

**Not tested:** models with open sizes and no global average pool. Treat their
answers as unreliable too.

**What to do:** update to 1.4.0, once it is on the releases page. Until then, set
`coreml = false` under `[accelerators]`. More:
[CoreML on Apple silicon](CONFIGURATION.md#coreml-on-apple-silicon).
