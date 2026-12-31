# packaging

One download of Torviello Serve per system: `torviello-serve-macos-arm64.tar.gz`,
`torviello-serve-linux-x86_64.tar.gz` and `torviello-serve-windows-x86_64.zip`.
Each unpacks to a folder `torviello-serve/` with the two programs, `README.txt`,
`LICENSE`, `NOTICE`, `COMMERCIAL_LICENSE.md` and `THIRD_PARTY_LICENSES.txt`.
No model is inside; the catalog, the labels and the page are part of the program.

- `package_serve.py`: packs, and `require` checks that a release has all three.
- `smoke.py`: starts the packed programs and loads a model with them.
- `signing.py`: signs both programs when the certificates are there, else records that they are not signed.
- `notices.py`: the licences of what is built into the programs.

The engine is the `serve` profile of
[packaging.toml](../../torviello-engine/packaging/packaging.toml): the `engine`
profile with `turbojpeg`.

## Signing

The manifest beside each archive has `signing` (`signed`, `notarized`, `how`), and the job summary says the same.
With the secrets, macOS programs are signed with a Developer ID, the hardened runtime and a time stamp, and
notarised (a bare program cannot be stapled, so macOS asks Apple when it first starts); Windows programs are signed
with `signtool`. Some secrets of a system set and others not stops the build. Linux programs carry no signature.
The certificates reach one step, of a pushed version tag or a run started by hand on `main`. What has to be provided is
in the ticket `torviello-roles/tickets/*-sign-*.md`. Neither real path has been run.

## Build on this system

Needs the page built in `../web/dist`, its packages in `../web/node_modules`,
the crates of both programs fetched, cmake, nasm on x86, and the `onnxruntime`
folder of the Python wheel of the version `notices.py` names. From the
repository root:

```sh
python torviello-serve/packaging/package_serve.py page-notices --out dist/page-notices.txt
python torviello-engine/packaging/torviello_package.py build --profile serve --offline
python torviello-serve/packaging/package_serve.py build \
  --engine-manifest dist/torviello-engine-*-serve-*.manifest.json \
  --page-notices dist/page-notices.txt --onnxruntime <folder>
```

Tests: `uv run --directory torviello-serve --locked pytest`; with
`TORVIELLO_SERVE_PACKAGE=<archive>` they also check a built one. The browser
test of a built download is `bun run test:package` in `../web`.

Releases are built by `.github/workflows/release.yml`; a run started by hand
builds and tests the three downloads and publishes nothing.
