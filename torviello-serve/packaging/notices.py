# Copyright (c) 2026 Torviello.
"""The licences of everything built into Torviello Serve and its engine.

Crate licence files are read from Cargo's own sources; the page's from the
packages Bun installed; ONNX Runtime's from its release's Python wheel, which
carries the notices of what is linked into it.
"""

from __future__ import annotations

import json
import re
import subprocess
from pathlib import Path

# ort-sys names the ONNX Runtime build it downloads; the two move together.
ORT_SYS = "2.0.0-rc.15"
ONNXRUNTIME = "1.31.0"
# What the built page holds besides Torviello's own code.
PAGE_PACKAGES = ("@fontsource/inter", "@fontsource/jetbrains-mono", "clsx", "svelte")
IJG = "This software is based in part on the work of the Independent JPEG Group."
LICENCE_FILE = re.compile(r"(?i)(licen[cs]e|copying|notice|unlicense)")
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
"""


class NoticeError(Exception):
    """Raised when a licence that has to be shipped cannot be found."""


def read(path: Path) -> str:
    if not path.is_file():
        raise NoticeError(f"missing licence file: {path}")
    return path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() + "\n"


def licence_files(folder: Path) -> list[Path]:
    return sorted(f for f in folder.iterdir() if f.is_file() and LICENCE_FILE.match(f.name))


def section(title: str, text: str) -> str:
    return f"{'=' * 78}\n{title}\n{'=' * 78}\n\n{text}\n"


def page(web: Path) -> str:
    parts = []
    for name in PAGE_PACKAGES:
        folder = web / "node_modules" / name
        files = licence_files(folder) if folder.is_dir() else []
        if not files:
            raise NoticeError(f"missing licence file of the page's package {name}")
        parts += [section(f"In the page: {name}", read(f)) for f in files]
    return "".join(parts)


def cargo(unit: Path, *arguments: str) -> str:
    command = ["cargo", *arguments, "--locked", "--offline"]
    # cargo metadata on this repository's own manifests
    return subprocess.run(  # noqa: S603
        command, cwd=unit, check=True, capture_output=True, encoding="utf-8"
    ).stdout  # noqa: S603


def crates(unit: Path, package: str, features: list[str], target: str) -> list[dict]:
    """What `cargo` links into `package` for `target`, as `cargo metadata` tells it."""
    selected = ["--no-default-features", "--features", ",".join(features)] if features else []
    tree = cargo(
        unit,
        "tree",
        "-p",
        package,
        "-e",
        "normal",
        "--target",
        target,
        "--prefix",
        "none",
        "-f",
        "{p}",
        *selected,
    )
    linked = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    enabled = ["--features", ",".join(f"{package}/{f}" for f in features)] if features else []
    told = json.loads(
        cargo(unit, "metadata", "--format-version", "1", "--filter-platform", target, *enabled)
    )
    known = {(p["name"], f"v{p['version']}"): p for p in told["packages"]}
    return [known[key] for key in sorted(linked) if known[key]["source"]]


def crate_texts(found: list[dict]) -> str:
    """Each licence text once, under the names of the crates it belongs to."""
    texts: dict[str, set[str]] = {}
    for crate in found:
        name = f"{crate['name']} {crate['version']}"
        files = licence_files(Path(crate["manifest_path"]).parent)
        if files:
            for file in files:
                texts.setdefault(read(file), set()).add(name)
        elif "MIT" in (crate["license"] or ""):
            holders = ", ".join(crate["authors"]) or f"the authors of {crate['name']}"
            texts.setdefault(f"Copyright (c) {holders}\n\n{MIT}", set()).add(name)
        else:
            raise NoticeError(f"missing licence file of the crate {name} ({crate['license']})")
    ordered = sorted(texts.items(), key=lambda item: sorted(item[1]))
    return "".join(
        section(f"Rust crates: {', '.join(sorted(names))}", text) for text, names in ordered
    )


def turbojpeg(found: list[dict]) -> str:
    """libjpeg-turbo is C code inside the crate that binds it."""
    for crate in found:
        if crate["name"] == "turbojpeg-sys":
            source = Path(crate["manifest_path"]).parent / "libjpeg-turbo"
            return section("libjpeg-turbo", f"{IJG}\n\n{read(source / 'LICENSE.md')}") + section(
                "libjpeg-turbo: README.ijg", read(source / "README.ijg")
            )
    raise NoticeError("the engine links no libjpeg-turbo: it was not built with turbojpeg")


def onnxruntime(root: Path, folder: Path) -> str:
    locked = (root / "torviello-engine" / "Cargo.lock").read_text(encoding="utf-8")
    if f'name = "ort-sys"\nversion = "{ORT_SYS}"' not in locked.replace("\r\n", "\n"):
        raise NoticeError(f"ort-sys is no longer {ORT_SYS}: name the ONNX Runtime it downloads")
    return "".join(
        section(f"ONNX Runtime {ONNXRUNTIME}: {name}", read(folder / name))
        for name in ("LICENSE", "ThirdPartyNotices.txt")
    )


def document(root: Path, *, features: list[str], target: str, page_notices: Path, ort: Path) -> str:
    engine = crates(root / "torviello-engine", "torviello-engine", features, target)
    serve = crates(root / "torviello-serve", "torviello-serve", [], target)
    both = {(c["name"], c["version"]): c for c in [*engine, *serve]}
    return "".join(
        [
            "The work of others that is built into torviello-serve and torviello-engine.\n\n",
            read(page_notices),
            section(
                "In the engine: Scalar API reference",
                read(root / "torviello-engine/services/engine/assets/scalar.LICENSE.txt"),
            ),
            onnxruntime(root, ort),
            turbojpeg(engine),
            crate_texts([both[key] for key in sorted(both)]),
        ]
    )
