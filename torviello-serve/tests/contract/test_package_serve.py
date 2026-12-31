# Copyright (c) 2026 Torviello.
"""T-PKG-1: what the one download holds, and what stops it from being packed or
released. With `TORVIELLO_SERVE_PACKAGE` set, a built archive is read too."""

import argparse
import importlib.util
import json
import os
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
SPEC = importlib.util.spec_from_file_location(
    "package_serve", ROOT / "torviello-serve/packaging/package_serve.py"
)
packer = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(packer)
driver, notices = packer.driver, packer.notices

FILES = [
    "torviello-serve/COMMERCIAL_LICENSE.md",
    "torviello-serve/LICENSE",
    "torviello-serve/NOTICE",
    "torviello-serve/README.txt",
    "torviello-serve/THIRD_PARTY_LICENSES.txt",
    "torviello-serve/torviello-engine",
    "torviello-serve/torviello-serve",
]


@pytest.fixture(autouse=True)
def not_the_jobs_own_files(monkeypatch):
    """A runner that runs these has a real summary and real outputs."""
    monkeypatch.delenv("GITHUB_STEP_SUMMARY", raising=False)
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)


def listed(archive: Path) -> dict[str, int]:
    """Name and permission bits of every file of an archive."""
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as packed:
            return {i.filename: i.external_attr >> 16 & 0o777 for i in packed.infolist()}
    with tarfile.open(archive) as packed:
        return {i.name: i.mode for i in packed.getmembers()}


def test_the_archive_holds_both_programs_the_licences_and_nothing_else(tmp_path):
    packed = packer.entries(b"serve", b"engine", "their licences\n", suffix="")
    archive = tmp_path / "a.tar.gz"
    driver.write_tar_gz(archive, packed, 0)
    modes = listed(archive)
    assert sorted(modes) == FILES == packer.names("")
    assert {name for name, mode in modes.items() if mode == 0o755} == set(FILES[-2:])
    assert [name for name, _, _ in packer.entries(b"s", b"e", "x", suffix=".exe")] == packer.names(
        ".exe"
    )


@pytest.mark.parametrize("gone", sorted(packer.TEXTS.values()))
def test_a_missing_licence_file_stops_the_packing(tmp_path, gone):
    for source in packer.TEXTS.values():
        (tmp_path / source).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / source, tmp_path / source)
    (tmp_path / gone).unlink()
    with pytest.raises(driver.PackagingError, match="missing licence file"):
        packer.entries(b"s", b"e", "x", suffix="", root=tmp_path)
    with pytest.raises(driver.PackagingError, match="missing licence file"):
        packer.entries(b"s", b"e", "", suffix="")


def test_the_notices_need_every_licence(tmp_path):
    (tmp_path / "LICENSE").write_text("onnx\n")
    with pytest.raises(notices.NoticeError, match="ThirdPartyNotices"):
        notices.onnxruntime(ROOT, tmp_path)
    with pytest.raises(notices.NoticeError, match="page's package"):
        notices.page(tmp_path)
    (tmp_path / "crate").mkdir()
    crate = {
        "name": "a",
        "version": "1",
        "license": "Apache-2.0",
        "authors": [],
        "manifest_path": str(tmp_path / "crate/Cargo.toml"),
    }
    with pytest.raises(notices.NoticeError, match="crate a 1"):
        notices.crate_texts([crate])
    with pytest.raises(notices.NoticeError, match="not built with turbojpeg"):
        notices.turbojpeg([crate])


def test_every_package_of_the_page_is_named():
    package = json.loads((ROOT / "torviello-serve/web/package.json").read_text(encoding="utf-8"))
    assert set(package["dependencies"]) <= set(notices.PAGE_PACKAGES)


def engine_archive(folder: Path, features: list[str], version: str | None = None) -> Path:
    """An archive and manifest as the release driver writes them."""
    archive = folder / "engine.tar.gz"
    driver.write_tar_gz(archive, [("bin/torviello-engine", b"engine", 0o755)], 0)
    manifest = folder / "engine.tar.gz.manifest.json"
    manifest.write_text(
        json.dumps(
            {
                "artifact": {"name": archive.name, "sha256": driver.sha256_file(archive)},
                "features": features,
                "target": "aarch64-apple-darwin",
                "version": version or driver.product_version(driver.load_manifest()),
                "files": [{"path": "bin/torviello-engine"}],
            }
        )
    )
    return manifest


def test_an_engine_without_turbojpeg_or_of_another_version_is_refused(tmp_path):
    good = ["engine", "onnx", "turbojpeg"]
    assert packer.engine_of(engine_archive(tmp_path, good))[1] == b"engine"
    with pytest.raises(driver.PackagingError, match="without turbojpeg"):
        packer.engine_of(engine_archive(tmp_path, ["engine", "onnx"]))
    with pytest.raises(driver.PackagingError, match="this source is"):
        packer.engine_of(engine_archive(tmp_path, good, "0.0.1"))


@pytest.mark.skipif(sys.platform != "darwin", reason="codesign is macOS's")
def test_the_packed_programs_are_the_signed_ones(tmp_path):
    program = tmp_path / "program"
    subprocess.run(["lipo", "/bin/ls", "-thin", "x86_64", "-output", program], check=True)
    subprocess.run(["codesign", "--remove-signature", program], check=True)
    unsigned = program.read_bytes()

    def adhoc(programs, _secrets, _work):
        packer.signing.sign_macos(programs, "-")
        return {"notarized": False, "how": "ad-hoc"}

    given = {name: "x" for name in packer.signing.SECRETS["apple"]}
    programs = {"torviello-serve": unsigned, "torviello-engine": unsigned}
    packed, record = packer.signed(
        "aarch64-apple-darwin", programs, given, signers={"apple": adhoc}
    )
    assert record["signed"] and len(packed) == 2
    for number, data in enumerate(packed):
        assert data != unsigned
        out = tmp_path / f"out{number}"
        out.write_bytes(data)
        packer.signing.verify_macos([out])


def staged_folder(folder: Path) -> Path:
    """What the build job hands to the signing job."""
    staged = folder / "staged"
    staged.mkdir()
    programs = {"torviello-serve": b"serve", "torviello-engine": b"engine"}
    for name, data in programs.items():
        (staged / name).write_bytes(data)
    (staged / packer.NOTICES).write_text("their licences\n")
    (staged / "staged.json").write_text(
        json.dumps(
            {
                "target": "aarch64-apple-darwin",
                "engine_version": "1.0.0",
                "engine_features": ["turbojpeg"],
                "programs": {
                    name: packer.hashlib.sha256(data).hexdigest() for name, data in programs.items()
                },
            }
        )
    )
    return staged


def test_packing_takes_the_staged_programs_and_records_the_signing(tmp_path, monkeypatch):
    monkeypatch.setenv("SIGNING_ALLOWED", "false")
    told = tmp_path / "output"
    monkeypatch.setenv("GITHUB_OUTPUT", str(told))
    staged = staged_folder(tmp_path)
    args = argparse.Namespace(staged=str(staged), out=str(tmp_path / "out"))
    assert packer.pack(args) == 0
    archive = tmp_path / "out/torviello-serve-macos-arm64.tar.gz"
    assert sorted(listed(archive)) == FILES
    assert packer.member(archive, "torviello-serve/torviello-engine") == b"engine"
    record = json.loads((tmp_path / f"out/{archive.name}.manifest.json").read_text())
    assert record["signing"]["signed"] is False and "may not use" in record["signing"]["how"]
    digest = driver.sha256_file(archive)
    assert told.read_text() == f"sha256_macos={digest}\n"
    assert packer.main(["expect", str(tmp_path / "out"), f"macos={digest}"]) == 0
    for wrong in [f"macos={'0' * 64}", "macos=", f"linux={digest}"]:
        assert packer.main(["expect", str(tmp_path / "out"), wrong]) == 1, wrong
    (staged / "torviello-engine").write_bytes(b"other")
    with pytest.raises(driver.PackagingError, match="torviello-engine"):
        packer.pack(args)


def release_folder(folder: Path) -> None:
    lines = []
    for name in packer.ARCHIVES.values():
        (folder / name).write_bytes(name.encode())
        lines.append(f"{driver.sha256_file(folder / name)}  {name}\n")
    (folder / "checksums.txt").write_text("".join(lines))


@pytest.mark.parametrize("name", sorted(packer.ARCHIVES.values()))
def test_a_release_without_one_download_fails(tmp_path, name):
    release_folder(tmp_path)
    args = argparse.Namespace(folder=str(tmp_path))
    assert packer.require(args) == 0
    (tmp_path / name).write_bytes(b"other")
    with pytest.raises(driver.PackagingError, match="does not cover"):
        packer.require(args)
    (tmp_path / name).unlink()
    with pytest.raises(driver.PackagingError, match="missing"):
        packer.require(args)


# The engine's files of release v1.3.0 as GitHub lists them, and what Serve adds.
PUBLISHED = [
    "checksums.txt",
    "checksums.txt.bundle",
    "sbom.cdx.json",
    *[
        f"torviello-engine-1.3.0-engine-{archive}{more}"
        for archive in [
            "aarch64-apple-darwin.tar.gz",
            "x86_64-pc-windows-msvc.zip",
            "x86_64-unknown-linux-gnu.tar.gz",
        ]
        for more in ["", ".manifest.json", ".sha256"]
    ],
    "torviello-engine-1.3.0-x86_64-pc-windows-msvc.msi",
    "torviello-engine-linux-x86_64.tar.gz",
    "torviello-engine-macos-arm64.tar.gz",
    "torviello-engine-windows-x86_64.msi",
    "torviello-engine-windows-x86_64.zip",
    *[
        f"{name}{more}"
        for name in packer.ARCHIVES.values()
        for more in [".manifest.json", ".sha256"]
    ],
]


def test_a_release_takes_its_own_files(tmp_path):
    release_folder(tmp_path)
    for name in PUBLISHED:
        if not (tmp_path / name).exists():
            (tmp_path / name).write_bytes(b"x")
    assert packer.require(argparse.Namespace(folder=str(tmp_path))) == 0


@pytest.mark.parametrize(
    "added",
    [
        "setup.exe",
        "install.sh",
        "torviello-serve-macos-arm64.tar.gz.sh",
        "torviello-engine-macos-arm64.tar.gz.exe",
        "torviello-engine-setup.msi",
        "torviello-engine-1.3.0-engine-evil.tar.gz",
        "torviello-serve-setup.zip",
    ],
)
def test_a_release_with_a_file_it_does_not_expect_fails(tmp_path, added):
    release_folder(tmp_path)
    (tmp_path / added).write_bytes(b"x")
    with pytest.raises(driver.PackagingError, match="not expected"):
        packer.require(argparse.Namespace(folder=str(tmp_path)))


@pytest.mark.skipif("TORVIELLO_SERVE_PACKAGE" not in os.environ, reason="no built archive named")
def test_the_built_archive():
    archive = Path(os.environ["TORVIELLO_SERVE_PACKAGE"])
    assert archive.name in packer.ARCHIVES.values()
    suffix = ".exe" if archive.suffix == ".zip" else ""
    assert sorted(listed(archive)) == packer.names(suffix)
    record = json.loads(
        archive.with_name(f"{archive.name}.manifest.json").read_text(encoding="utf-8")
    )
    assert isinstance(record["signing"]["signed"], bool) and record["signing"]["how"]
    third_party = packer.member(archive, "torviello-serve/THIRD_PARTY_LICENSES.txt").decode()
    for needed in [
        notices.IJG,
        "libjpeg-turbo",
        f"ONNX Runtime {notices.ONNXRUNTIME}",
        "SIL OPEN FONT LICENSE",
        "In the page: svelte",
        "Scalar",
        "axum ",
        "ort-sys ",
    ]:
        assert needed in third_party, needed
