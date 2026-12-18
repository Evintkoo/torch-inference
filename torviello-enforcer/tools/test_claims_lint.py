# Copyright (c) 2026 Torviello.
"""Ticket 0003, H7/F7, NFR2: public text states no accelerator performance
number or speedup without a link to a dated report under evaluations/reports.

The tool is imported by path because the generated rule tests forbid a shared
helper module; this test file is hand written and may import it.
"""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from pathlib import Path

import pytest

TOOL = Path(__file__).resolve().parent / "claims_lint.py"
REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("claims_lint", TOOL)
assert spec and spec.loader
claims_lint = importlib.util.module_from_spec(spec)
sys.modules["claims_lint"] = claims_lint
spec.loader.exec_module(claims_lint)

LINK = "[report](torviello-bench/evaluations/reports/2026-12-01-classify-metal/summary.md)"


@pytest.mark.parametrize(
    "line",
    [
        "Torviello is 3x faster on Metal.",
        "Metal reaches 1200 req/s on an M4.",
        "GPU p95 latency is 2.5 ms.",
        "Vulkan cuts latency by 40%.",
        "Up to 3.5× speedup with the accelerator.",
        "Accelerated inference uses 512 MiB of device memory.",
    ],
)
def test_f7_an_accelerator_number_without_a_report_link_fails(line: str) -> None:
    findings = claims_lint.lint_text(line + "\n", "README.md")
    assert len(findings) == 1, line
    assert findings[0].path == "README.md" and findings[0].line == 1


def test_a_claim_with_a_report_link_in_the_same_paragraph_passes() -> None:
    text = f"Torviello is 3x faster on Metal.\nSee {LINK}.\n"
    assert claims_lint.lint_text(text, "README.md") == []
    assert claims_lint.lint_text(f"3x faster on Metal ({LINK}).\n", "README.md") == []


def test_a_link_in_another_paragraph_does_not_cover_the_claim() -> None:
    text = f"Torviello is 3x faster on Metal.\n\nSee {LINK}.\n"
    assert len(claims_lint.lint_text(text, "README.md")) == 1


def test_a_link_that_is_not_a_report_does_not_cover_the_claim() -> None:
    text = "3x faster on Metal ([notes](docs/notes.md)).\n"
    assert len(claims_lint.lint_text(text, "README.md")) == 1


@pytest.mark.parametrize(
    "line",
    [
        "Metal and Vulkan are selected only when the build and the device allow it.",
        "CPU p95 is 250 ms in the budget.",
        "Version 3 of the API adds 12 routes.",
        "Vulkan support: compiled, unsupported at runtime with the official libtorch.",
        "Retention is 7 days.",
    ],
)
def test_text_without_both_an_accelerator_and_a_number_passes(line: str) -> None:
    assert claims_lint.lint_text(line + "\n", "README.md") == []


def test_code_blocks_are_not_claims() -> None:
    text = "```\nmetal 3x faster 1200 req/s\n```\n"
    assert claims_lint.lint_text(text, "README.md") == []


def test_the_repository_has_no_unlinked_accelerator_claims() -> None:
    assert claims_lint.lint_repository(REPO) == []


def test_f7_the_cli_exits_1_on_a_planted_claim_and_0_when_clean(tmp_path: Path) -> None:
    bad = tmp_path / "README.md"
    bad.write_text("Torviello is 3x faster on Metal.\n", encoding="utf-8")
    failed = subprocess.run(  # noqa: S603
        [sys.executable, str(TOOL), str(bad)], check=False, capture_output=True, text=True
    )
    assert failed.returncode == 1, failed.stdout + failed.stderr
    assert "README.md:1" in failed.stdout
    bad.write_text(f"3x faster on Metal, see {LINK}.\n", encoding="utf-8")
    passed = subprocess.run(  # noqa: S603
        [sys.executable, str(TOOL), str(bad)], check=False, capture_output=True, text=True
    )
    assert passed.returncode == 0, passed.stdout + passed.stderr


def test_the_repository_scan_covers_the_public_surfaces() -> None:
    scanned = {path.relative_to(REPO).as_posix() for path in claims_lint._public_files(REPO)}
    assert "README.md" in scanned
    assert "torviello-docs/docs/BACKEND_MATRIX.md" in scanned
    assert "torviello-docs/docs/SUPPORTED_PLATFORMS.md" in scanned


def test_f7_the_real_readme_with_a_planted_claim_fails(tmp_path: Path) -> None:
    planted = tmp_path / "README.md"
    planted.write_text(
        (REPO / "README.md").read_text(encoding="utf-8") + "\nTorviello is 3x faster on Metal.\n",
        encoding="utf-8",
    )
    findings = claims_lint.lint_file(planted, "README.md")
    assert [finding.text for finding in findings] == ["Torviello is 3x faster on Metal."]
