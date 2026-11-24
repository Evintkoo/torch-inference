# Copyright (c) 2026 Torviello.
"""Ticket 0003, H6/F6 and NFR1: the CI wiring of accelerator builds and benchmarks.

These tests read the workflow as data. They prove structure (no cache in the
clean build, no hosted runner or pull request for GPU evidence); a green job
still needs a real CI run, which no local test can replace.
"""

from __future__ import annotations

import re

import yaml
from benchlib.paths import REPO_ROOT

WORKFLOW = REPO_ROOT / ".github" / "workflows" / "ci.yml"
BENCH_WORKFLOW = REPO_ROOT / ".github" / "workflows" / "accelerator-bench.yml"
ACTIONLINT = REPO_ROOT / ".github" / "actionlint.yaml"
HOSTED = {"ubuntu-latest", "macos-latest", "windows-latest"}


def jobs() -> dict:
    return yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))["jobs"]


def bench_jobs() -> dict:
    return yaml.safe_load(BENCH_WORKFLOW.read_text(encoding="utf-8"))["jobs"]


def uses(job: dict) -> list[str]:
    return [step["uses"] for step in job["steps"] if "uses" in step]


def commands(job: dict) -> str:
    return "\n".join(step.get("run", "") for step in job["steps"])


def matrix_features(job: dict) -> set[str]:
    return {entry["feature"] for entry in job["strategy"]["matrix"]["include"]}


def test_clean_build_builds_metal_and_vulkan_without_any_cache() -> None:
    job = jobs()["clean-build"]
    assert matrix_features(job) == {"metal", "vulkan"}
    assert not [action for action in uses(job) if "rust-cache" in action or "cache" in action]
    assert "cargo build --locked --features ${{ matrix.feature }}" in commands(job)


def test_clean_build_cannot_hide_a_compile_failure() -> None:
    job = jobs()["clean-build"]
    assert "continue-on-error" not in job
    assert all("continue-on-error" not in step for step in job["steps"])
    assert job["strategy"]["fail-fast"] is False
    assert "schedule" in job["if"] and "workflow_dispatch" in job["if"]


def test_cached_accelerator_builds_use_distinct_cache_keys() -> None:
    all_jobs = jobs()
    cached = all_jobs["accelerator-build"]
    assert matrix_features(cached) == {"metal", "vulkan"}
    keys = [
        step["with"]["shared-key"]
        for step in cached["steps"]
        if step.get("uses", "").startswith("Swatinem/rust-cache")
    ]
    assert keys == ["accelerator-${{ matrix.feature }}"]
    rust_key = next(
        step["with"]["shared-key"]
        for step in all_jobs["rust"]["steps"]
        if step.get("uses", "").startswith("Swatinem/rust-cache")
    )
    assert rust_key == "${{ matrix.os }}"


def test_accelerator_bench_runs_only_on_isolated_self_hosted_runners() -> None:
    job = bench_jobs()["accelerator-bench"]
    labels = job["runs-on"]
    assert labels[:2] == ["self-hosted", "accel-isolated"]
    assert labels[2] == "${{ matrix.profile }}"
    assert not HOSTED & set(labels)
    assert set(job["strategy"]["matrix"]["profile"]) == {"metal", "vulkan"}
    assert job["env"]["ACCEL_ISOLATED"] == "1"


def test_accelerator_bench_is_dispatch_only_and_uses_no_shared_cache() -> None:
    document = yaml.safe_load(BENCH_WORKFLOW.read_text(encoding="utf-8"))
    job = document["jobs"]["accelerator-bench"]
    assert job["if"] == "github.ref == 'refs/heads/main'"
    assert not [action for action in uses(job) if "cache" in action]
    # PyYAML reads the bare key `on` as the boolean True.
    triggers = document.get("on", document.get(True))
    assert set(triggers) == {"workflow_dispatch"}


def test_self_hosted_runners_are_unreachable_from_the_pull_request_workflow() -> None:
    document = yaml.safe_load(WORKFLOW.read_text(encoding="utf-8"))
    assert "accelerator-bench" not in document["jobs"]
    for name, job in document["jobs"].items():
        labels = job["runs-on"] if isinstance(job["runs-on"], list) else [job["runs-on"]]
        assert "self-hosted" not in labels, name


def test_accelerator_bench_runs_three_times_then_reports_median_and_spread() -> None:
    text = commands(bench_jobs()["accelerator-bench"])
    for run in ("run-1.json", "run-2.json", "run-3.json"):
        assert run in text
    assert text.count("--device ${{ matrix.profile }}") == 3
    assert "aggregate.py" in text
    assert text.count("--budget ${{ env.BUDGET }}") == 3


def test_bootstrap_freezes_only_on_the_first_run() -> None:
    steps = {
        step["name"]: step["run"]
        for step in bench_jobs()["accelerator-bench"]["steps"]
        if "run" in step and "name" in step
    }
    assert "bootstrap" in steps["Run 1"]
    assert "bootstrap" not in steps["Run 2"] and "bootstrap" not in steps["Run 3"]


def test_vulkan_bench_demands_a_libtorch_with_the_vulkan_backend() -> None:
    steps = bench_jobs()["accelerator-bench"]["steps"]
    guard = next(step for step in steps if step.get("name") == "Require a Vulkan-enabled libtorch")
    assert guard["if"] == "matrix.profile == 'vulkan'"
    assert "ACCEL_VULKAN_LIBTORCH" in guard["env"]["VULKAN_LIBTORCH"]


def test_runner_labels_are_declared_for_actionlint() -> None:
    config = yaml.safe_load(ACTIONLINT.read_text(encoding="utf-8"))
    assert set(config["self-hosted-runner"]["labels"]) == {"accel-isolated", "metal", "vulkan"}


def test_every_action_is_pinned_to_a_full_commit_sha() -> None:
    for name, job in {**jobs(), **bench_jobs()}.items():
        for action in uses(job):
            assert re.fullmatch(r"[\w./-]+@[0-9a-f]{40}", action), f"{name}: {action}"
