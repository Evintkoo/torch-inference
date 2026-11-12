# Copyright (c) 2026 Torviello.
"""Pure helpers of the model export tool; the exporters need torch and run on the host."""

import hashlib
import json
import tomllib

from torviello_engine import model_export


def test_digest_matches_sha256_of_the_bytes() -> None:
    data = b"fixture"
    assert model_export.sha256_digest(data) == "sha256:" + hashlib.sha256(data).hexdigest()


def test_manifest_uses_the_engine_store_fields() -> None:
    manifest = model_export.manifest_for("demo", b"abc", activated_at=7)
    assert manifest == {
        "model_id": "demo",
        "digest": model_export.sha256_digest(b"abc"),
        "size_bytes": 3,
        "activated_at": 7,
    }


def test_write_asset_round_trips(tmp_path) -> None:
    model_export.write_asset(tmp_path / "m", "demo", b"abc")
    assert (tmp_path / "m" / "asset.bin").read_bytes() == b"abc"
    manifest = json.loads((tmp_path / "m" / "manifest.json").read_text())
    assert manifest["digest"] == model_export.sha256_digest(b"abc")


def test_registry_entry_is_valid_toml_with_the_digest() -> None:
    entry = model_export.registry_entry(
        model_id="demo",
        display_name="Demo",
        task="detection",
        data=b"abc",
        license_id="MIT",
        description="d",
        labels=["a", 'b"c'],
        size=64,
    )
    parsed = tomllib.loads(entry)["models"][0]
    assert parsed["content_hash"] == model_export.sha256_digest(b"abc")
    assert parsed["labels"] == ["a", 'b"c']
    assert parsed["input_height"] == 64
