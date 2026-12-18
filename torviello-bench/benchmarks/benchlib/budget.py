# Copyright (c) 2026 Torviello.
from __future__ import annotations

import argparse
import copy
import json
import sys
from pathlib import Path
from typing import Any

DEFAULT_MARGIN_PERCENT = 20.0

METRIC_PATHS = {
    "p50_latency_ms": ("latency", "concurrency_1", "p50_ms"),
    "max_latency_ms": ("latency", "concurrency_1", "max_ms"),
    "p95_latency_ms": ("latency", "concurrency_1", "p95_ms"),
    "p99_latency_ms": ("latency", "concurrency_1", "p99_ms"),
    "throughput_rps": ("latency", "concurrency_8", "throughput_rps"),
    "cold_start_ms": ("cold_start", "process_to_live_ms"),
    "ready_ms": ("cold_start", "process_to_ready_ms"),
    "load_ms": ("cold_start", "load_ms"),
    "idle_rss_bytes": ("idle", "rss_bytes"),
    "idle_cpu_percent": ("idle", "cpu_percent"),
    "peak_rss_bytes": ("memory", "peak_rss_bytes"),
    "artifact_bytes": ("artifacts", "artifact_bytes"),
    "binary_bytes": ("artifacts", "binary_bytes"),
    "model_bytes": ("artifacts", "model_bytes"),
    "dependency_count": ("artifacts", "dependency_count"),
    "runtime_libraries_bytes": ("artifacts", "runtime_libraries_bytes"),
    "quality_accuracy": ("quality", "accuracy"),
    "device_memory_peak_bytes": ("device_memory", "peak_bytes"),
    "parity_max_abs_diff": ("parity", "max_abs_diff"),
}


class BudgetUnfrozenError(RuntimeError):
    """A budget with unmeasured thresholds was used outside a bootstrap run."""


class BudgetFrozenError(RuntimeError):
    """Thresholds are measured once; a frozen budget is never rewritten."""


def versioned_metric(result: dict[str, Any], name: str) -> float | int:
    value: Any = result
    for key in METRIC_PATHS[name]:
        value = value[key]
    return value


def unfrozen_metrics(budget: dict[str, Any]) -> list[str]:
    """Names of thresholds that still await their first measurement."""
    return [key for key, limit in budget["metrics"].items() if limit is None]


def is_frozen(budget: dict[str, Any]) -> bool:
    return budget.get("frozen", True) is not False and not unfrozen_metrics(budget)


def freeze(budget: dict[str, Any], result: dict[str, Any]) -> dict[str, Any]:
    """Write measured thresholds from ``result`` once; never rewrite a frozen budget.

    A ``_max`` limit becomes the measured value plus the budget margin and a
    ``_min`` limit the value minus it. Thresholds that already carry a number
    (quality, parity) are fixed by design and are left untouched.
    """
    if is_frozen(budget):
        raise BudgetFrozenError("budget is frozen; thresholds are measured once and never edited")
    margin = float(budget.get("regression_tolerance_percent", DEFAULT_MARGIN_PERCENT)) / 100
    frozen = copy.deepcopy(budget)
    for key in unfrozen_metrics(budget):
        if key.endswith("_max"):
            frozen["metrics"][key] = versioned_metric(result, key.removesuffix("_max")) * (
                1 + margin
            )
        elif key.endswith("_min"):
            frozen["metrics"][key] = versioned_metric(result, key.removesuffix("_min")) * (
                1 - margin
            )
    frozen["frozen"] = True
    return frozen


def evaluate_budget(
    result: dict[str, Any], budget: dict[str, Any], bootstrap: bool = False
) -> list[dict[str, Any]]:
    """Check ``result`` against the thresholds.

    An unfrozen budget is refused unless this is a bootstrap run, in which case
    only the thresholds that already carry a number are checked.
    """
    pending = unfrozen_metrics(budget)
    if pending and not bootstrap:
        raise BudgetUnfrozenError(
            f"budget has unfrozen thresholds ({', '.join(pending)}); "
            "freeze them from the first accepted run on an isolated runner with --bootstrap"
        )
    checks = []
    for key, limit in budget["metrics"].items():
        if limit is None:
            continue
        if key.endswith("_max"):
            metric = key.removesuffix("_max")
            actual = versioned_metric(result, metric)
            passed = actual <= limit
            comparison = "max"
        elif key.endswith("_min"):
            metric = key.removesuffix("_min")
            actual = versioned_metric(result, metric)
            passed = actual >= limit
            comparison = "min"
        else:
            continue
        checks.append(
            {
                "metric": metric,
                "actual": actual,
                "limit": limit,
                "comparison": comparison,
                "passed": passed,
            }
        )
    return checks


def compare_baseline(
    result: dict[str, Any], baseline: dict[str, Any], tolerance_percent: float
) -> list[dict[str, Any]]:
    checks = []
    for metric in ("p95_latency_ms", "peak_rss_bytes", "artifact_bytes", "cold_start_ms"):
        actual = versioned_metric(result, metric)
        previous = versioned_metric(baseline, metric)
        allowed = previous * (1 + tolerance_percent / 100)
        checks.append(
            {
                "metric": metric,
                "baseline": previous,
                "actual": actual,
                "tolerance_percent": tolerance_percent,
                "passed": actual <= allowed,
            }
        )
    actual_throughput = versioned_metric(result, "throughput_rps")
    previous_throughput = versioned_metric(baseline, "throughput_rps")
    minimum = previous_throughput * (1 - tolerance_percent / 100)
    checks.append(
        {
            "metric": "throughput_rps",
            "baseline": previous_throughput,
            "actual": actual_throughput,
            "tolerance_percent": tolerance_percent,
            "passed": actual_throughput >= minimum,
        }
    )
    return checks


def main(argv: list[str] | None = None) -> int:
    """Gate a results file against a budget. Exit 0 pass, 1 fail, 2 refused."""
    parser = argparse.ArgumentParser(description=main.__doc__)
    parser.add_argument("--result", type=Path, required=True)
    parser.add_argument("--budget", type=Path, required=True)
    parser.add_argument("--bootstrap", action="store_true")
    args = parser.parse_args(argv)
    result = json.loads(args.result.read_text(encoding="utf-8"))
    budget = json.loads(args.budget.read_text(encoding="utf-8"))
    try:
        frozen = freeze(budget, result) if args.bootstrap else None
        checks = evaluate_budget(result, budget, bootstrap=args.bootstrap)
    except (BudgetUnfrozenError, BudgetFrozenError) as error:
        sys.stderr.write(f"budget refused: {error}\n")
        return 2
    sys.stdout.write(json.dumps(checks, indent=2) + "\n")
    passed = all(check["passed"] for check in checks)
    if passed and frozen is not None:
        args.budget.write_text(json.dumps(frozen, indent=2) + "\n", encoding="utf-8")
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
