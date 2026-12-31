#!/usr/bin/env python3
# Copyright (c) 2026 Torviello.
"""Packs Torviello Serve and its engine into one download per system.

The engine is the binary of the release driver's `serve` profile, taken from the
archive that driver built; the archive is written with that driver's functions.
Python 3.11+ standard library only, and no shell script. `pack` runs where the
signing secrets are: it starts nothing that was built from this source or from
its dependencies.

Usage, from the repository root:
    python torviello-serve/packaging/package_serve.py page-notices --out FILE
    python torviello-serve/packaging/package_serve.py stage --engine-manifest M
        --serve PROGRAM --page-notices FILE --onnxruntime DIR --out STAGED
    python torviello-serve/packaging/package_serve.py pack --staged STAGED
    python torviello-serve/packaging/package_serve.py expect DIR macos=SHA256 ...
    python torviello-serve/packaging/package_serve.py check ARCHIVE
    python torviello-serve/packaging/package_serve.py require DIR
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import logging
import os
import re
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
    "torviello_package", ROOT / "torviello-engine" / "packaging" / "torviello_package.py"
)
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
# Every other file a release may hold: the engine's downloads under their
# versioned and stable names, the lists beside the archives, and the evidence.
ENGINE_FILES = re.compile(
    r"torviello-engine-((linux-x86_64|macos-arm64)\.tar\.gz|windows-x86_64\.(zip|msi))"
    r"|torviello-engine-\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?-(x86_64-pc-windows-msvc\.msi"
    r"|engine-(aarch64-apple-darwin\.tar\.gz|x86_64-unknown-linux-gnu\.tar\.gz|x86_64-pc-windows-msvc\.zip)"
    r"(\.sha256|\.manifest\.json)?)"
)
EVIDENCE = ("checksums.txt", "checksums.txt.bundle", "sbom.cdx.json")


def names(suffix: str) -> list[str]:
    """Every file of an archive; `suffix` is the system's for programs."""
    programs = [f"torviello-engine{suffix}", f"torviello-serve{suffix}"]
    return sorted(f"{FOLDER}/{name}" for name in [*programs, *TEXTS, NOTICES])


def entries(
    serve: bytes, engine: bytes, third_party: str, *, suffix: str, root: Path = ROOT
) -> list[tuple[str, bytes, int]]:
    packed = [
        (f"torviello-serve{suffix}", serve, 0o755),
        (f"torviello-engine{suffix}", engine, 0o755),
    ]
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
            "build the serve profile"
        )
    version = driver.product_version(driver.load_manifest())
    if manifest["version"] != version:
        raise driver.PackagingError(
            f"the engine is {manifest['version']}, this source is {version}"
        )
    (binary,) = [f for f in manifest["files"] if f["path"].startswith("bin/")]
    data = member(manifest_path.parent / manifest["artifact"]["name"], binary["path"])
    return manifest, data


def suffix_of(target: str) -> str:
    return ".exe" if "windows" in target else ""


def stage(args: argparse.Namespace) -> int:
    """The build job's half: the two programs and the licences of what is in
    them, with what `pack` has to know."""
    manifest, engine = engine_of(Path(args.engine_manifest).resolve())
    target = manifest["target"]
    if target not in ARCHIVES:
        raise driver.PackagingError(f"no download is offered for {target}")
    third_party = notices.document(
        ROOT,
        features=manifest["features"],
        target=target,
        page_notices=Path(args.page_notices),
        ort=Path(args.onnxruntime),
    )
    suffix = suffix_of(target)
    programs = {
        f"torviello-serve{suffix}": Path(args.serve).read_bytes(),
        f"torviello-engine{suffix}": engine,
    }
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    for name, data in programs.items():
        (out / name).write_bytes(data)
    (out / NOTICES).write_text(third_party, encoding="utf-8")
    record = {
        "target": target,
        "engine_version": manifest["version"],
        "engine_features": manifest["features"],
        "programs": {name: hashlib.sha256(data).hexdigest() for name, data in programs.items()},
    }
    (out / "staged.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    driver.emit(f"staged: {target}")
    return 0


def signed(
    target: str,
    programs: dict[str, bytes],
    given: dict[str, str],
    *,
    allowed: bool = True,
    signers=None,
) -> tuple[list[bytes], dict]:
    """The programs' bytes, signed where the certificates are there."""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temporary:
        folder = Path(temporary)
        for name, data in programs.items():
            (folder / name).write_bytes(data)
            (folder / name).chmod(0o755)
        work = folder / "work"
        work.mkdir(mode=0o700)
        record = signing.apply(
            target,
            [folder / name for name in programs],
            given,
            work,
            allowed=allowed,
            signers=signers,
        )
        return [(folder / name).read_bytes() for name in programs], record


def pack(args: argparse.Namespace) -> int:
    """The signing job's half: signs what was staged and writes the archive."""
    # Taken before anything is started, so that no tool inherits them unasked.
    given = signing.take(os.environ)
    allowed = os.environ.get("SIGNING_ALLOWED") != "false"
    staged = Path(args.staged)
    record = json.loads((staged / "staged.json").read_text(encoding="utf-8"))
    target = record["target"]
    if target not in ARCHIVES:
        raise driver.PackagingError(f"no download is offered for {target}")
    suffix = suffix_of(target)
    programs = {}
    for name in (f"torviello-serve{suffix}", f"torviello-engine{suffix}"):
        programs[name] = (staged / name).read_bytes()
        if hashlib.sha256(programs[name]).hexdigest() != record["programs"][name]:
            raise driver.PackagingError(f"{name} is not the program that was staged")
    third_party = (staged / NOTICES).read_text(encoding="utf-8")
    (serve_bytes, engine_bytes), signature = signed(target, programs, given, allowed=allowed)
    packed = entries(serve_bytes, engine_bytes, third_party, suffix=suffix)

    output = Path(args.out).resolve()
    output.mkdir(parents=True, exist_ok=True)
    archive = output / ARCHIVES[target]
    write = driver.write_zip if archive.suffix == ".zip" else driver.write_tar_gz
    write(archive, packed, driver.source_epoch())
    digest = driver.sha256_file(archive)
    (output / f"{archive.name}.sha256").write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
    manifest = {
        "schema": driver.SCHEMA,
        "product": "torviello-serve",
        "engine_version": record["engine_version"],
        "engine_features": record["engine_features"],
        "target": target,
        "signing": signature,
        "source_revision": driver.source_revision(),
        "source_state": driver.source_state(),
        "artifact": {"name": archive.name, "sha256": digest, "bytes": archive.stat().st_size},
        "files": [
            {
                "path": name,
                "sha256": hashlib.sha256(data).hexdigest(),
                "bytes": len(data),
                "mode": f"0{mode:o}",
            }
            for name, data, mode in packed
        ],
    }
    written = output / f"{archive.name}.manifest.json"
    written.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    driver.emit(json.dumps(manifest["artifact"], indent=2))
    # The job's output: what every later job holds the archive to.
    if told := os.environ.get("GITHUB_OUTPUT"):
        with Path(told).open("a", encoding="utf-8") as out:
            out.write(f"sha256_{system_of_archive(archive.name)}={digest}\n")
    return 0


def system_of_archive(name: str) -> str:
    """`macos` of `torviello-serve-macos-arm64.tar.gz`."""
    return name.split("-")[2]


def expect(args: argparse.Namespace) -> int:
    """The downloaded archives are the ones the signing job wrote."""
    names = {system_of_archive(name): name for name in ARCHIVES.values()}
    for wanted in args.digests:
        system, _, digest = wanted.partition("=")
        archive = Path(args.folder) / names.get(system, f"no archive for {system}")
        if not digest or not archive.is_file() or driver.sha256_file(archive) != digest:
            raise driver.PackagingError(
                f"{archive.name} is not what the signing job wrote: digest {digest!r}"
            )
    driver.emit(f"as signed: {', '.join(args.digests)}")
    return 0


def check(args: argparse.Namespace) -> int:
    """Starts the programs of a packed download once."""
    try:
        smoke.check(Path(args.archive).resolve())
    except smoke.SmokeError as error:
        raise driver.PackagingError(f"the packed programs do not work: {error}") from error
    driver.emit(f"works: {Path(args.archive).name}")
    return 0


def page_notices(args: argparse.Namespace) -> int:
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(notices.page(Path(args.web)), encoding="utf-8")
    return 0


def require(args: argparse.Namespace) -> int:
    """A release holds every system's download, its checksums cover them, and it
    holds no file that is not expected."""
    folder = Path(args.folder)
    ours = {
        f"{name}{more}" for name in ARCHIVES.values() for more in ("", ".sha256", ".manifest.json")
    }
    strangers = sorted(
        path.name
        for path in folder.iterdir()
        if path.name not in ours
        and path.name not in EVIDENCE
        and not ENGINE_FILES.fullmatch(path.name)
    )
    if strangers:
        raise driver.PackagingError(f"not expected in a release: {', '.join(strangers)}")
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
    collect = commands.add_parser(
        "page-notices", help="collect the licences of what is in the page"
    )
    collect.add_argument("--out", required=True)
    collect.add_argument(
        "--web",
        default=str(ROOT / "torviello-serve" / "web"),
        help="the page's folder, with its node_modules",
    )
    collect.set_defaults(handler=page_notices)
    staging = commands.add_parser("stage", help="put this system's programs and licences together")
    staging.add_argument("--engine-manifest", required=True, help="of the driver's `serve` profile")
    staging.add_argument("--serve", required=True, help="the built torviello-serve")
    staging.add_argument("--page-notices", required=True)
    staging.add_argument(
        "--onnxruntime",
        required=True,
        help=f"the onnxruntime folder of the {notices.ONNXRUNTIME} wheel",
    )
    staging.add_argument("--out", required=True)
    staging.set_defaults(handler=stage)
    packing = commands.add_parser("pack", help="sign what was staged and write the download")
    packing.add_argument("--staged", required=True)
    packing.add_argument("--out", default=str(ROOT / "dist"))
    packing.set_defaults(handler=pack)
    expecting = commands.add_parser("expect", help="fail unless the archives are the signed ones")
    expecting.add_argument("folder")
    expecting.add_argument("digests", nargs="+", metavar="SYSTEM=SHA256")
    expecting.set_defaults(handler=expect)
    checking = commands.add_parser("check", help="start the programs of a download once")
    checking.add_argument("archive")
    checking.set_defaults(handler=check)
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
