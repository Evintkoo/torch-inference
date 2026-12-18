# Copyright (c) 2026 Torviello.
"""Ticket 0003, FR5, H4/F4: GPU output must match the checked-in CPU reference.

The reference is a fixture, not output of the code under test, so the check
shares no code with the GPU path. F4 perturbs the fixture by 0.1 and expects a
real non-zero exit code.
"""

from __future__ import annotations

import copy
import json
import math
import subprocess
import sys
from pathlib import Path

import pytest
from benchlib import parity
from benchlib.paths import REPO_ROOT

FIXTURE = Path(parity.__file__).resolve().parents[1] / "fixtures" / "cpu-reference.json"
LABELS = ["red", "green", "blue", "bright", "dark"]


def synthetic(shift: float = 0.0) -> dict:
    cases = []
    for index, name in enumerate(LABELS):
        logits = [0.5] * len(LABELS)
        logits[index] = 3.0 + shift
        total = sum(math.exp(value) for value in logits)
        cases.append(
            {
                "name": name,
                "scores": {label: math.exp(logits[i]) / total for i, label in enumerate(LABELS)},
            }
        )
    return {"schema_version": 1, "metric": parity.METRIC, "cases": cases}


def test_tolerance_is_frozen() -> None:
    assert parity.T_PARITY == 1e-2


def test_identical_output_passes() -> None:
    result = parity.compare(synthetic(), synthetic())
    assert result["passed"] is True
    assert result["max_abs_diff"] == pytest.approx(0.0, abs=1e-12)
    assert len(result["cases"]) == 5


def test_difference_inside_the_tolerance_passes() -> None:
    result = parity.compare(synthetic(), synthetic(shift=0.005))
    assert result["passed"] is True
    assert 0 < result["max_abs_diff"] <= parity.T_PARITY


def test_f4_perturbed_reference_fails() -> None:
    result = parity.compare(synthetic(shift=0.1), synthetic())
    assert result["passed"] is False
    assert result["max_abs_diff"] > parity.T_PARITY


def test_the_checked_tolerance_is_not_widened_by_the_caller() -> None:
    # A caller-supplied tolerance above T_PARITY is refused: the gate must not be loosened.
    with pytest.raises(ValueError, match="T_PARITY"):
        parity.compare(synthetic(), synthetic(), tolerance=0.5)


def test_label_mismatch_fails() -> None:
    observed = copy.deepcopy(synthetic())
    observed["cases"][0]["scores"]["purple"] = observed["cases"][0]["scores"].pop("red")
    result = parity.compare(synthetic(), observed)
    assert result["passed"] is False


def test_missing_case_fails() -> None:
    observed = synthetic()
    observed["cases"].pop()
    result = parity.compare(synthetic(), observed)
    assert result["passed"] is False
    assert "dark" in result["missing_cases"]


def test_fixture_is_a_valid_cpu_reference() -> None:
    reference = json.loads(FIXTURE.read_text(encoding="utf-8"))
    assert reference["schema_version"] == 1
    assert reference["metric"] == parity.METRIC
    assert reference["device"] == "cpu"
    assert [case["name"] for case in reference["cases"]] == LABELS
    for case in reference["cases"]:
        assert set(case["scores"]) == set(LABELS)
        assert sum(case["scores"].values()) == pytest.approx(1.0, abs=1e-4)
        assert max(case["scores"], key=case["scores"].get) == case["name"]
    assert parity.compare(reference, reference)["passed"] is True


def run_cli(reference: Path, observed: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(  # noqa: S603
        [
            sys.executable,
            str(Path(parity.__file__)),
            "--reference",
            str(reference),
            "--observed",
            str(observed),
        ],
        check=False,
        capture_output=True,
        text=True,
        cwd=REPO_ROOT,
    )


def test_f4_cli_exits_1_on_a_perturbed_reference(tmp_path: Path) -> None:
    reference = tmp_path / "reference.json"
    observed = tmp_path / "observed.json"
    observed.write_text(json.dumps(synthetic()))
    reference.write_text(json.dumps(synthetic(shift=0.1)))
    failed = run_cli(reference, observed)
    assert failed.returncode == 1, failed.stdout + failed.stderr
    reference.write_text(json.dumps(synthetic()))
    passed = run_cli(reference, observed)
    assert passed.returncode == 0, passed.stdout + passed.stderr
