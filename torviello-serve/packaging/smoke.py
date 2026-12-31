# Copyright (c) 2026 Torviello.
"""Starts the packed programs and has them load a model that asks for Pillow's
preparation, as every catalog entry does. An engine built without `turbojpeg`
refuses it. The model is the engine's small test classifier, so nothing is
downloaded."""

from __future__ import annotations

import hashlib
import json
import re
import shutil
import socket
import subprocess
import tarfile
import tempfile
import time
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TINY = ROOT / "torviello-engine/services/engine/tests/fixtures/tiny-conv-a.onnx"
LIMIT = 60


class SmokeError(Exception):
    """Raised when the packed programs do not do what a download must."""


def unpack(archive: Path, folder: Path) -> Path:
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as packed:
            packed.extractall(folder)  # noqa: S202 - written by this packer
    else:
        with tarfile.open(archive) as packed:
            packed.extractall(folder, filter="data")
    return folder / "torviello-serve"


def seed(data: Path) -> None:
    """A person's own model, ready to load."""
    models = data / "models"
    (models / "tiny").mkdir(parents=True)
    shutil.copyfile(TINY, models / "tiny" / "asset.bin")
    digest = "sha256:" + hashlib.sha256(TINY.read_bytes()).hexdigest()
    manifest = {
        "model_id": "tiny",
        "digest": digest,
        "size_bytes": TINY.stat().st_size,
        "activated_at": 0,
    }
    (models / "tiny" / "manifest.json").write_text(json.dumps(manifest))
    (models / "user-models.toml").write_text(
        '[[models]]\nid = "tiny"\nversion = "1"\ntask = "classification"\nformat = "onnx"\n'
        f'content_hash = "{digest}"\nsource_url = ""\nlabels = ["one", "two", "three"]\n'
        'input_height = 16\ninput_width = 16\nresample = "pillow"\n'
    )


def ask(url: str, *, post: bool = False) -> tuple[int, str]:
    # the address of the Serve this check started, on 127.0.0.1
    request = urllib.request.Request(  # noqa: S310
        url, data=b"" if post else None, method="POST" if post else "GET"
    )
    # A proxy of the shell must not stand between this and the program.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(request, timeout=LIMIT) as answer:
            return answer.status, answer.read().decode()
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode()


def load(program: Path, data: Path) -> None:
    with socket.socket() as free:
        free.bind(("127.0.0.1", 0))
        port = free.getsockname()[1]
    command = [str(program), "--no-open", "--data-dir", str(data), "--port", str(port)]
    # the program unpacked from the archive this check was given, on a port found above
    serve = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)  # noqa: S603
    try:
        found = re.search(r"http://127\.0\.0\.1:(\d+)/", serve.stdout.readline())
        if not found:
            raise SmokeError("torviello-serve did not start")
        url = f"http://127.0.0.1:{found[1]}"
        until = time.monotonic() + LIMIT
        while (engine := json.loads(ask(f"{url}/api/status")[1])["engine"])["state"] != "running":
            if engine["state"] == "stopped" or time.monotonic() > until:
                raise SmokeError(f"the engine does not run: {engine['reason'] or engine['state']}")
            time.sleep(0.1)
        status, body = ask(f"{url}/engine/models/tiny/load", post=True)
        if status >= 300:
            raise SmokeError(f"the engine refused to load a catalog-like model ({status}): {body}")
    finally:
        serve.terminate()
        serve.wait(timeout=LIMIT)


def check(archive: Path) -> None:
    # Windows may still hold the engine's files for a moment after the end.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temporary:
        folder = Path(temporary)
        programs = unpack(archive, folder / "unpacked é")
        data = folder / "data é"
        seed(data)
        suffix = ".exe" if archive.suffix == ".zip" else ""
        load(programs / f"torviello-serve{suffix}", data)
