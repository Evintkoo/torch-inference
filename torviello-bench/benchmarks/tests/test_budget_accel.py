# Copyright (c) 2026 Torviello.
"""Ticket 0003, H5/F5: budgets for accelerator profiles and the threshold freeze.

Measured thresholds (latency, throughput, memory) are written once from the
first accepted run on an isolated runner and never edited afterwards. Until
then they are ``null`` and the gate refuses to run outside a bootstrap run, so
an unmeasured budget can never pass as a gate.
"""

from __future__ import annotations

import copy
import json
import subprocess
import sys
from pathlib import Path

import pytest
from benchlib import budget as rules
from benchlib.paths import REPO_ROOT

BUDGET_DIR = Path(rules.__file__).resolve().parents[1] / "budgets"
MEASURED_MAX = (
    "p50_latency_ms_max",
    "p95_latency_ms_max",
    "p99_latency_ms_max",
    "idle_rss_bytes_max",
    "idle_cpu_percent_max",
    "peak_rss_bytes_max",
    "device_memory_peak_bytes_max",
)
MEASURED_MIN = ("throughput_rps_min",)


def result(scale: float = 1.0) -> dict:
    """A run result; ``scale`` = 1.25 makes every measured value 25% worse."""
    return {
        "latency": {
            "concurrency_1": {"p50_ms": 4.0 * scale, "p95_ms": 8.0 * scale, "p99_ms": 12.0 * scale},
            "concurrency_8": {"throughput_rps": 900.0 * (2 - scale)},
        },
        "idle": {"rss_bytes": 100_000_000 * scale, "cpu_percent": 0.5 * scale},
        "memory": {"peak_rss_bytes": 200_000_000 * scale},
        "device_memory": {"peak_bytes": 300_000_000 * scale, "source": "test"},
        "quality": {"accuracy": 1.0},
        "parity": {"max_abs_diff": 0.001},
    }


def unfrozen() -> dict:
    metrics = dict.fromkeys(MEASURED_MAX + MEASURED_MIN)
    metrics["quality_accuracy_min"] = 1.0
    metrics["parity_max_abs_diff_max"] = 0.01
    return {
        "schema_version": 1,
        "profile": "metal-torchscript",
        "device": "metal",
        "frozen": False,
        "metrics": metrics,
        "regression_tolerance_percent": 20,
    }


def frozen() -> dict:
    return rules.freeze(unfrozen(), result())


def test_unfrozen_budget_is_refused_outside_a_bootstrap_run() -> None:
    with pytest.raises(rules.BudgetUnfrozenError, match="p95_latency_ms_max"):
        rules.evaluate_budget(result(), unfrozen())


def test_bootstrap_run_checks_only_the_fixed_metrics() -> None:
    checks = rules.evaluate_budget(result(), unfrozen(), bootstrap=True)
    assert {check["metric"] for check in checks} == {"quality_accuracy", "parity_max_abs_diff"}
    assert all(check["passed"] for check in checks)


def test_bootstrap_still_fails_on_a_parity_miss() -> None:
    worse = result()
    worse["parity"]["max_abs_diff"] = 0.5
    checks = rules.evaluate_budget(worse, unfrozen(), bootstrap=True)
    assert not all(check["passed"] for check in checks)


def test_freeze_writes_limits_from_the_run_with_the_budget_margin() -> None:
    budget = frozen()
    assert budget["frozen"] is True
    metrics = budget["metrics"]
    assert metrics["p95_latency_ms_max"] == pytest.approx(8.0 * 1.2)
    assert metrics["throughput_rps_min"] == pytest.approx(900.0 * 0.8)
    assert metrics["device_memory_peak_bytes_max"] == pytest.approx(300_000_000 * 1.2)
    assert metrics["quality_accuracy_min"] == 1.0
    assert metrics["parity_max_abs_diff_max"] == 0.01


def test_a_frozen_budget_can_never_be_frozen_again() -> None:
    with pytest.raises(rules.BudgetFrozenError):
        rules.freeze(frozen(), result(scale=0.5))


def test_freeze_does_not_mutate_its_input() -> None:
    original = unfrozen()
    snapshot = copy.deepcopy(original)
    rules.freeze(original, result())
    assert original == snapshot


def test_frozen_budget_passes_the_run_that_froze_it() -> None:
    checks = rules.evaluate_budget(result(), frozen())
    assert checks and all(check["passed"] for check in checks)


def test_h5_a_run_25_percent_worse_fails_the_gate() -> None:
    checks = rules.evaluate_budget(result(scale=1.25), frozen())
    failed = {check["metric"] for check in checks if not check["passed"]}
    assert {"p95_latency_ms", "throughput_rps", "device_memory_peak_bytes"} <= failed


def test_f5_halving_the_p95_budget_fails_the_gate() -> None:
    budget = frozen()
    budget["metrics"]["p95_latency_ms_max"] /= 2
    checks = rules.evaluate_budget(result(), budget)
    p95 = next(check for check in checks if check["metric"] == "p95_latency_ms")
    assert p95["passed"] is False


@pytest.mark.parametrize("name", ["classify-metal.json", "classify-vulkan.json"])
def test_checked_in_accelerator_budgets_are_unfrozen_and_invent_no_numbers(name: str) -> None:
    budget = json.loads((BUDGET_DIR / name).read_text(encoding="utf-8"))
    assert budget["frozen"] is False
    for key in MEASURED_MAX + MEASURED_MIN:
        assert budget["metrics"][key] is None, f"{key} must stay null until the first real run"
    assert budget["metrics"]["quality_accuracy_min"] == 1.0
    assert budget["metrics"]["parity_max_abs_diff_max"] == 0.01
    assert budget["device"] == name.removeprefix("classify-").removesuffix(".json")
    assert budget["profile"] == f"{budget['device']}-torchscript"


def test_the_cpu_budget_is_unchanged_and_still_gates() -> None:
    budget = json.loads((BUDGET_DIR / "classify-cpu.json").read_text(encoding="utf-8"))
    assert budget["metrics"]["p95_latency_ms_max"] == 250
    assert budget["metrics"]["throughput_rps_min"] == 500


def run_gate(
    tmp_path: Path, budget: dict, outcome: dict, *extra: str
) -> subprocess.CompletedProcess[str]:
    (tmp_path / "budget.json").write_text(json.dumps(budget))
    (tmp_path / "result.json").write_text(json.dumps(outcome))
    return subprocess.run(  # noqa: S603
        [
            sys.executable,
            str(Path(rules.__file__)),
            "--result",
            str(tmp_path / "result.json"),
            "--budget",
            str(tmp_path / "budget.json"),
            *extra,
        ],
        check=False,
        capture_output=True,
        text=True,
        cwd=REPO_ROOT,
    )


def test_f5_cli_exits_1_when_the_p95_budget_is_halved(tmp_path: Path) -> None:
    good = run_gate(tmp_path, frozen(), result())
    assert good.returncode == 0, good.stdout + good.stderr
    halved = frozen()
    halved["metrics"]["p95_latency_ms_max"] /= 2
    bad = run_gate(tmp_path, halved, result())
    assert bad.returncode == 1, bad.stdout + bad.stderr


def test_cli_refuses_an_unfrozen_budget_without_bootstrap(tmp_path: Path) -> None:
    refused = run_gate(tmp_path, unfrozen(), result())
    assert refused.returncode == 2, refused.stdout + refused.stderr
    assert "unfrozen" in (refused.stdout + refused.stderr)


def test_cli_bootstrap_freezes_the_budget_file_once(tmp_path: Path) -> None:
    first = run_gate(tmp_path, unfrozen(), result(), "--bootstrap")
    assert first.returncode == 0, first.stdout + first.stderr
    written = json.loads((tmp_path / "budget.json").read_text())
    assert written["frozen"] is True
    assert written["metrics"]["p95_latency_ms_max"] == pytest.approx(8.0 * 1.2)
    second = run_gate(tmp_path, written, result(scale=0.5), "--bootstrap")
    assert second.returncode == 2, second.stdout + second.stderr
    assert json.loads((tmp_path / "budget.json").read_text()) == written
