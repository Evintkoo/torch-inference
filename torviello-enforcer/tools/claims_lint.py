# Copyright (c) 2026 Torviello.
"""Lint public text for unevidenced accelerator performance claims.

A paragraph that mentions an accelerator (Metal, Vulkan, GPU, ...) and states a
performance number or a speedup must link a dated report under
``evaluations/reports/`` in the same paragraph (ticket 0003, PERF-04, NFR2).
Fenced code blocks are not prose and are skipped.

    python torviello-enforcer/tools/claims_lint.py [path ...]

With no path the public surfaces of the repository are scanned. Exit status:
0 clean, 1 findings.
"""

from __future__ import annotations

import re
import sys
from dataclasses import dataclass
from pathlib import Path

ACCELERATOR = re.compile(
    r"\b(metal|vulkan|gpus?|mps|accelerat\w*|cuda|rocm|coreml|directml)\b", re.IGNORECASE
)
NUMBER_WITH_UNIT = re.compile(
    r"\d[\d,.]*\s?(?:ms|µs|req/s|rps|tokens?/s|tok/s|fps|%|mib|gib|mb|gb|x|×)(?![\w])",
    re.IGNORECASE,
)
SPEEDUP_WORD = re.compile(r"\b(faster|speed-?ups?|outperform\w*|lower latency)\b", re.IGNORECASE)
REPORT_LINK = re.compile(r"\]\([^)\s]*evaluations/reports/[^)\s]+\)")
SUFFIXES = {".md", ".svelte", ".html"}
# Public surfaces. The normative corpus (torviello-enforcer) states requirements,
# not measured claims, and the evaluation reports are the evidence itself.
PUBLIC_ROOTS = (
    "README.md",
    "torviello-docs/docs",
    "torviello-engine/README.md",
    "torviello-landing",
)
EXCLUDED_PARTS = {"evaluations", "node_modules", ".svelte-kit", "build", "dist"}


@dataclass(frozen=True)
class Finding:
    path: str
    line: int
    text: str

    def render(self) -> str:
        return f"{self.path}:{self.line}: accelerator claim without a linked report: {self.text}"


def _paragraphs(text: str) -> list[list[tuple[int, str]]]:
    """Consecutive non-blank lines, with fenced code removed."""
    paragraphs: list[list[tuple[int, str]]] = []
    current: list[tuple[int, str]] = []
    fenced = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        if fenced:
            continue
        if line.strip():
            current.append((number, line))
        elif current:
            paragraphs.append(current)
            current = []
    if current:
        paragraphs.append(current)
    return paragraphs


def _is_claim(line: str) -> bool:
    return bool(ACCELERATOR.search(line)) and bool(
        NUMBER_WITH_UNIT.search(line) or SPEEDUP_WORD.search(line)
    )


def lint_text(text: str, path: str) -> list[Finding]:
    findings = []
    for paragraph in _paragraphs(text):
        block = "\n".join(line for _, line in paragraph)
        if REPORT_LINK.search(block):
            continue
        findings.extend(
            Finding(path, number, line.strip()) for number, line in paragraph if _is_claim(line)
        )
    return findings


def lint_file(path: Path, display: str | None = None) -> list[Finding]:
    return lint_text(path.read_text(encoding="utf-8", errors="replace"), display or str(path))


def _public_files(root: Path) -> list[Path]:
    files: list[Path] = []
    for entry in PUBLIC_ROOTS:
        base = root / entry
        if base.is_file():
            files.append(base)
        elif base.is_dir():
            files.extend(
                path
                for path in sorted(base.rglob("*"))
                if path.is_file()
                and path.suffix in SUFFIXES
                and not EXCLUDED_PARTS & set(path.relative_to(base).parts)
            )
    return files


def lint_repository(root: Path) -> list[Finding]:
    findings: list[Finding] = []
    for path in _public_files(root):
        findings.extend(lint_file(path, str(path.relative_to(root))))
    return findings


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if args:
        findings = [finding for name in args for finding in lint_file(Path(name))]
    else:
        findings = lint_repository(Path(__file__).resolve().parents[2])
    for finding in findings:
        sys.stdout.write(finding.render() + "\n")
    return 1 if findings else 0


if __name__ == "__main__":
    raise SystemExit(main())
