# packaging

One download of Torviello Serve per system: `torviello-serve-macos-arm64.tar.gz`,
`torviello-serve-linux-x86_64.tar.gz` and `torviello-serve-windows-x86_64.zip`.
Each unpacks to a folder `torviello-serve/` with the two programs, `README.txt`,
`LICENSE`, `NOTICE`, `COMMERCIAL_LICENSE.md` and `THIRD_PARTY_LICENSES.txt`.
No model is inside; the catalog, the labels and the page are part of the program.

- `package_serve.py`: `stage` puts the two programs and their licences together, `pack` signs and writes the archive,
  `check` starts its programs and loads a model, `require` checks that a release has all three.
- `smoke.py`: what `check` does.
- `signing.py`: signs the macOS programs when the certificates are there, else records that they are not signed.
- `notices.py`: the licences of what is built into the programs.

The engine is the `serve` profile of
[packaging.toml](../../torviello-engine/packaging/packaging.toml): the `engine`
profile with `turbojpeg`.

## Signing

The manifest beside each archive has `signing` (`signed`, `notarized`, `how`), and the job summary says the same.

In `release.yml` the job `build-serve` builds and sees no secret. `sign-serve` runs on a fresh runner: it takes the
built programs, runs only the systems' tools and this folder's own Python (standard library), and is the one job with
the secrets. They live in the GitHub environment `release-signing`; only a pushed `v*` tag or a run started by hand
on `main` asks for it, and it stops if the commit is not on `main`. `test-serve` then starts and tests the signed
archive, the one that is published.

With the secrets, the macOS programs are signed with a Developer ID, the hardened runtime and a time stamp, and
notarised. A bare program cannot have the notarisation ticket stapled to it, so a Mac needs the internet the first
time it starts a signed download. Some secrets set and others not stops the build. Windows and Linux programs are not
signed: for Windows a signing service has to be chosen first. What the owner has to provide and set up is in the ticket
`torviello-roles/tickets/*-sign-*.md`. The signed path has never been run.

## Build on this system

Needs the page built in `../web/dist`, its packages in `../web/node_modules`,
the crates of both programs fetched, cmake, nasm on x86, and the `onnxruntime`
folder of the Python wheel of the version `notices.py` names. From the
repository root:

```sh
python torviello-serve/packaging/package_serve.py page-notices --out dist/page-notices.txt
python torviello-engine/packaging/torviello_package.py build --profile serve --offline
(cd torviello-serve && cargo build --release --locked)
python torviello-serve/packaging/package_serve.py stage \
  --engine-manifest dist/torviello-engine-*-serve-*.manifest.json \
  --serve torviello-serve/target/release/torviello-serve \
  --page-notices dist/page-notices.txt --onnxruntime <folder> --out dist/staged
python torviello-serve/packaging/package_serve.py pack --staged dist/staged
python torviello-serve/packaging/package_serve.py check dist/torviello-serve-<system>.tar.gz
```

Tests: `uv run --directory torviello-serve --locked pytest`; with
`TORVIELLO_SERVE_PACKAGE=<archive>` they also check a built one. The browser
test of a built download is `bun run test:package` in `../web`.

Releases are built by `.github/workflows/release.yml`; a run started by hand
builds and tests the three downloads and publishes nothing.
