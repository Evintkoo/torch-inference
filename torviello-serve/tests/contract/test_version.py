# Copyright (c) 2026 Torviello.
"""One download, one number: Serve has the version of the engine beside it."""

import re
from pathlib import Path

UNIT = Path(__file__).resolve().parents[2]


def first(pattern: str, path: Path) -> str:
    found = re.search(pattern, path.read_text(encoding="utf-8"), re.MULTILINE)
    assert found, f"no version in {path.name}"
    return found[1]


def test_serve_has_the_engines_version():
    engine = first(r'^version = "([^"]+)"', UNIT.parent / "torviello-engine" / "Cargo.toml")
    assert first(r'^version = "([^"]+)"', UNIT / "Cargo.toml") == engine
    assert first(r'name = "torviello-serve"\nversion = "([^"]+)"', UNIT / "Cargo.lock") == engine
    assert first(r"^  version: (\S+)", UNIT / "contracts" / "openapi.yaml") == engine
