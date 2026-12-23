# Copyright (c) 2026 Torviello.
"""The published engine image must be able to start: its paths and features."""

from __future__ import annotations

import posixpath
import re
import tomllib
from pathlib import Path

ENGINE = Path(__file__).resolve().parents[2]
DOCKERFILE = (ENGINE / "containers" / "Dockerfile").read_text()
RUNTIME = DOCKERFILE[DOCKERFILE.rindex("\nFROM ") :].replace("\\\n", " ")
CONFIG = tomllib.loads((ENGINE / "config" / "default.toml").read_text())
FEATURES = ",".join(
    tomllib.loads((ENGINE / "packaging" / "packaging.toml").read_text())["profiles"]["engine"][
        "features"
    ]
)


def image_env() -> dict[str, str]:
    lines = re.findall(r"^ENV (.+)$", RUNTIME, re.MULTILINE)
    return dict(item.split("=", 1) for line in lines for item in line.split())


def is_in_image(path: str) -> bool:
    workdir = re.findall(r"^WORKDIR (\S+)$", RUNTIME, re.MULTILINE)[-1]
    wanted = posixpath.normpath(posixpath.join(workdir, path))
    for line in re.findall(r"^COPY (.+)$", RUNTIME, re.MULTILINE):
        *sources, target = [part for part in line.split() if not part.startswith("--")]
        base = posixpath.normpath(posixpath.join(workdir, target))
        for source in sources:
            local = ENGINE.parent / source
            if local.is_dir() and wanted.startswith(f"{base}/"):
                if (local / posixpath.relpath(wanted, base)).is_file():
                    return True
            elif wanted in (base, posixpath.join(base, posixpath.basename(source))):
                return True
    return False


def test_the_files_the_engine_reads_at_startup_are_in_the_image() -> None:
    env = image_env()
    assert is_in_image(env["TORCH_CONFIG"])
    assert is_in_image(env.get("TORCH_MODEL_REGISTRY", CONFIG["model_registry"]))
    assert is_in_image(CONFIG["schema"])


def test_models_are_stored_on_the_state_volume() -> None:
    assert image_env().get("TORCH_MODEL_ROOT", "").startswith("/var/lib/torviello/")
    compose = (ENGINE / "containers" / "compose.yaml").read_text()
    assert ":/var/lib/torviello\n" in compose


def test_image_and_release_build_the_packaged_engine_features() -> None:
    assert f"ARG CARGO_FEATURES={FEATURES}\n" in DOCKERFILE
    release = (ENGINE.parent / ".github" / "workflows" / "release.yml").read_text()
    compose = (ENGINE / "containers" / "compose.yaml").read_text()
    for text in (release, compose):
        assert re.findall(r"CARGO_FEATURES[=:] ?(\S+)", text) in ([], [FEATURES])


def test_compose_builds_from_the_repository_root() -> None:
    compose = (ENGINE / "containers" / "compose.yaml").read_text()
    assert "context: ../..\n" in compose
