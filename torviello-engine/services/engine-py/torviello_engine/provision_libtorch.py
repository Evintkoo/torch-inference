# Copyright (c) 2026 Torviello.
"""Provision the libtorch runtime for the `torchscript` build on Apple silicon.

    python3 -m torviello_engine.provision_libtorch --dest ~/.cache/torviello/libtorch

tch 0.27 pins libtorch 2.15.0 and looks up a PyPI wheel name that PyPI no
longer publishes for macOS arm64, so the build download fails there. This tool
fetches the published wheel, verifies the SHA-256 PyPI lists for it, extracts
it, and prints the `LIBTORCH` value. Keep ``TORCH_VERSION`` equal to tch's.
Linux and Windows builds download libtorch themselves (``download-libtorch``).
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import sys
import urllib.request
import zipfile
from pathlib import Path

TORCH_VERSION = "2.15.0"
WHEEL_NAME = f"torch-{TORCH_VERSION}-cp311-cp311-macosx_14_0_arm64.whl"
INDEX_URL = f"https://pypi.org/pypi/torch/{TORCH_VERSION}/json"


def select_wheel(index: dict[str, object], filename: str = WHEEL_NAME) -> tuple[str, str]:
    """Return (url, sha256) of ``filename`` from a PyPI release JSON document."""
    for entry in index.get("urls", []):  # type: ignore[union-attr]
        if entry["filename"] == filename:
            return entry["url"], entry["digests"]["sha256"]
    raise LookupError(f"{filename} is not published for torch {TORCH_VERSION}")


def verify_digest(data: bytes, expected: str) -> None:
    """Raise unless ``data`` hashes to ``expected`` (hex SHA-256)."""
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("wheel digest does not match the PyPI listing")


def extract(data: bytes, dest: Path) -> Path:
    """Extract wheel bytes into ``dest`` refusing path escapes; return the torch dir."""
    dest.mkdir(parents=True, exist_ok=True)
    root = dest.resolve()
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name in archive.namelist():
            if not (root / name).resolve().is_relative_to(root):
                raise ValueError(f"unsafe path in wheel: {name}")
        archive.extractall(root)  # noqa: S202 - member paths were checked above
    return root / "torch"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--dest", type=Path, required=True)
    args = parser.parse_args(argv)
    with urllib.request.urlopen(INDEX_URL, timeout=30) as response:  # noqa: S310
        url, digest = select_wheel(json.load(response))
    with urllib.request.urlopen(url, timeout=600) as response:  # noqa: S310
        data = response.read()
    verify_digest(data, digest)
    torch_dir = extract(data, args.dest)
    sys.stdout.write(f"LIBTORCH={torch_dir}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
