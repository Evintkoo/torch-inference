#!/usr/bin/env python3
# Copyright (c) 2026 Torviello.
"""Packs Torviello Serve and its engine into one download per system.

The engine is the binary of the release driver's `serve` profile, taken from the
archive that driver built; the archive is written with that driver's functions.
Python 3.11+ standard library only, and no shell script.

Usage, from the repository root:
    python torviello-serve/packaging/package_serve.py page-notices --out FILE
    python torviello-serve/packaging/package_serve.py build --engine-manifest M
        --page-notices FILE --onnxruntime DIR [--serve PROGRAM]
    python torviello-serve/packaging/package_serve.py require DIR
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import logging
import os
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import notices  # noqa: E402
import signing  # noqa: E402
import smoke  # noqa: E402

SPEC = importlib.util.spec_from_file_location(
    "torviello_package", ROOT / "torviello-engine" / "packaging" / "torviello_package.py")
driver = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(driver)

LOG = logging.getLogger("torviello.package_serve")
# The stable names the release offers, by the Rust target of the system.
ARCHIVES = {
    "aarch64-apple-darwin": "torviello-serve-macos-arm64.tar.gz",
    "x86_64-unknown-linux-gnu": "torviello-serve-linux-x86_64.tar.gz",
    "x86_64-pc-windows-msvc": "torviello-serve-windows-x86_64.zip",
}
FOLDER = "torviello-serve"
# Where each text file of the archive comes from, below the repository root.
TEXTS = {
    "COMMERCIAL_LICENSE.md": "COMMERCIAL_LICENSE.md",
    "LICENSE": "LICENSE",
    "NOTICE": "NOTICE",
    "README.txt": "torviello-serve/packaging/README.txt",
}
NOTICES = "THIRD_PARTY_LICENSES.txt"


def names(suffix: str) -> list[str]:
    """Every file of an archive; `suffix` is the system's for programs."""
    programs = [f"torviello-engine{suffix}", f"torviello-serve{suffix}"]
    return sorted(f"{FOLDER}/{name}" for name in [*programs, *TEXTS, NOTICES])


def entries(serve: bytes, engine: bytes, third_party: str, *, suffix: str,
            root: Path = ROOT) -> list[tuple[str, bytes, int]]:
    packed = [(f"torviello-serve{suffix}", serve, 0o755), (f"torviello-engine{suffix}", engine, 0o755)]
    for name, source in TEXTS.items():
        if not (root / source).is_file():
            raise driver.PackagingError(f"missing licence file or README: {source}")
        packed.append((name, (root / source).read_bytes(), 0o644))
    if not third_party.strip():
        raise driver.PackagingError(f"missing licence file: {NOTICES} would be empty")
    packed.append((NOTICES, third_party.encode("utf-8"), 0o644))
    return sorted((f"{FOLDER}/{name}", data, mode) for name, data, mode in packed)


def member(archive: Path, name: str) -> bytes:
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as packed:
            return packed.read(name)
    with tarfile.open(archive) as packed:
        return packed.extractfile(name).read()


def engine_of(manifest_path: Path) -> tuple[dict, bytes]:
    """The engine binary of a release driver's archive, checked against it."""
    driver.command_verify(argparse.Namespace(manifest=str(manifest_path)))
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if "turbojpeg" not in manifest["features"]:
        raise driver.PackagingError(
            "the engine was built without turbojpeg, which the catalog's models need: "
            "build the serve profile")
    version = driver.product_version(driver.load_manifest())
    if manifest["version"] != version:
        raise driver.PackagingError(f"the engine is {manifest['version']}, this source is {version}")
    (binary,) = [f for f in manifest["files"] if f["path"].startswith("bin/")]
    data = member(manifest_path.parent / manifest["artifact"]["name"], binary["path"])
    return manifest, data


def build_serve(target: str) -> Path:
    if os.environ.get("TORVIELLO_SERVE_WEB_DIST"):
        raise driver.PackagingError("TORVIELLO_SERVE_WEB_DIST is set: a release carries web/dist")
    unit = ROOT / "torviello-serve"
    driver.run(["cargo", "build", "--release", "--locked", "--offline", "-j", "2"], cwd=unit)
    suffix = ".exe" if "windows" in target else ""
    return unit / "target" / "release" / f"torviello-serve{suffix}"


def signed(target: str, programs: dict[str, bytes], given: dict[str, str]) -> tuple[list[bytes], dict]:
    """The programs' bytes, signed where the certificates are there."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temporary:
        folder = Path(temporary)
        for name, data in programs.items():
            (folder / name).write_bytes(data)
            (folder / name).chmod(0o755)
        work = folder / "work"
        work.mkdir(mode=0o700)
        record = signing.apply(target, [folder / name for name in programs], given, work)
        return [(folder / name).read_bytes() for name in programs], record


def pack(args: argparse.Namespace) -> int:
    # Taken before anything is started, the programs under test included.
    given = signing.take(os.environ)
    manifest, engine = engine_of(Path(args.engine_manifest).resolve())
    target = manifest["target"]
    if target not in ARCHIVES:
        raise driver.PackagingError(f"no download is offered for {target}")
    serve = Path(args.serve) if args.serve else build_serve(target)
    third_party = notices.document(
        ROOT, features=manifest["features"], target=target,
        page_notices=Path(args.page_notices), ort=Path(args.onnxruntime))
    suffix = ".exe" if "windows" in target else ""
    programs = {f"torviello-serve{suffix}": serve.read_bytes(), f"torviello-engine{suffix}": engine}
    (serve_bytes, engine_bytes), signature = signed(target, programs, given)
    packed = entries(serve_bytes, engine_bytes, third_party, suffix=suffix)

    output = Path(args.out).resolve()
    output.mkdir(parents=True, exist_ok=True)
    archive = output / ARCHIVES[target]
    write = driver.write_zip if archive.suffix == ".zip" else driver.write_tar_gz
    write(archive, packed, driver.source_epoch())
    try:
        smoke.check(archive)
    except smoke.SmokeError as error:
        archive.unlink()
        raise driver.PackagingError(f"the packed programs do not work: {error}") from error
    digest = driver.sha256_file(archive)
    (output / f"{archive.name}.sha256").write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
    record = {
        "schema": driver.SCHEMA,
        "product": "torviello-serve",
        "engine_version": manifest["version"],
        "engine_features": manifest["features"],
        "target": target,
        "signing": signature,
        "source_revision": driver.source_revision(),
        "source_state": driver.source_state(),
        "artifact": {"name": archive.name, "sha256": digest, "bytes": archive.stat().st_size},
        "files": [{"path": name, "sha256": hashlib.sha256(data).hexdigest(),
                   "bytes": len(data), "mode": f"0{mode:o}"} for name, data, mode in packed],
    }
    written = output / f"{archive.name}.manifest.json"
    written.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    driver.emit(json.dumps(record["artifact"], indent=2))
    return 0


def page_notices(args: argparse.Namespace) -> int:
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(notices.page(Path(args.web)), encoding="utf-8")
    return 0


def require(args: argparse.Namespace) -> int:
    """A release holds every system's download, and its checksums cover them."""
    folder = Path(args.folder)
    listing = folder / "checksums.txt"
    if not listing.is_file():
        raise driver.PackagingError("checksums.txt is missing")
    listed = dict(line.split()[::-1] for line in listing.read_text(encoding="utf-8").splitlines())
    for name in ARCHIVES.values():
        if not (folder / name).is_file():
            raise driver.PackagingError(f"the release is missing {name}")
        if listed.get(name) != driver.sha256_file(folder / name):
            raise driver.PackagingError(f"checksums.txt does not cover {name}")
    driver.emit(f"complete: {', '.join(ARCHIVES.values())}")
    return 0


def main(argv: list[str] | None = None) -> int:
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(message)s")
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    collect = commands.add_parser("page-notices", help="collect the licences of what is in the page")
    collect.add_argument("--out", required=True)
    collect.add_argument("--web", default=str(ROOT / "torviello-serve" / "web"),
                         help="the page's folder, with its node_modules")
    collect.set_defaults(handler=page_notices)
    build = commands.add_parser("build", help="pack this system's download and start it once")
    build.add_argument("--engine-manifest", required=True, help="of the driver's `serve` profile")
    build.add_argument("--page-notices", required=True)
    build.add_argument("--onnxruntime", required=True,
                       help=f"the onnxruntime folder of the {notices.ONNXRUNTIME} wheel")
    build.add_argument("--serve", help="a built torviello-serve; else it is built here")
    build.add_argument("--out", default=str(ROOT / "dist"))
    build.set_defaults(handler=pack)
    gate = commands.add_parser("require", help="fail unless a release folder has every download")
    gate.add_argument("folder")
    gate.set_defaults(handler=require)
    args = parser.parse_args(argv)
    try:
        return args.handler(args)
    except (driver.PackagingError, notices.NoticeError, signing.SigningError) as error:
        LOG.error("packaging error: %s", error)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
