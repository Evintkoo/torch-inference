# Copyright (c) 2026 Torviello.
"""Pure parts of the libtorch provisioning tool."""

import hashlib
import io
import zipfile

import pytest
from torviello_engine import provision_libtorch as tool


def _index() -> dict[str, object]:
    return {
        "urls": [
            {
                "filename": "torch-2.15.0-cp312-none-any.whl",
                "url": "https://x/a",
                "digests": {"sha256": "a"},
            },
            {"filename": tool.WHEEL_NAME, "url": "https://x/b", "digests": {"sha256": "b"}},
        ]
    }


def test_select_wheel_returns_url_and_digest() -> None:
    assert tool.select_wheel(_index()) == ("https://x/b", "b")


def test_select_wheel_fails_loudly_when_the_wheel_is_gone() -> None:
    with pytest.raises(LookupError):
        tool.select_wheel({"urls": []})


def test_digest_mismatch_is_rejected() -> None:
    tool.verify_digest(b"abc", hashlib.sha256(b"abc").hexdigest())
    with pytest.raises(ValueError):
        tool.verify_digest(b"abd", hashlib.sha256(b"abc").hexdigest())


def _zip(names: list[str]) -> bytes:
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name in names:
            archive.writestr(name, "x")
    return buffer.getvalue()


def test_extract_places_torch_dir_and_rejects_path_escape(tmp_path) -> None:
    torch_dir = tool.extract(_zip(["torch/lib/libtorch_cpu.dylib"]), tmp_path / "lt")
    assert (torch_dir / "lib" / "libtorch_cpu.dylib").is_file()
    with pytest.raises(ValueError):
        tool.extract(_zip(["../escape.txt"]), tmp_path / "lt2")
