# Copyright (c) 2026 Torviello.
"""T-C-*: the container lane's cap check can fail, and the lane is labelled (H6, F11, F12)."""

import os
from pathlib import Path

import pytest
from benchlib import container, hostgate

GIB = 2**30


def _cgroup(root: Path, cpu_max: str, memory_max: str) -> Path:
    (root / "cpu.max").write_text(cpu_max, encoding="utf-8")
    (root / "memory.max").write_text(memory_max, encoding="utf-8")
    return root


def test_cap_check_reads_cgroup_limits(tmp_path: Path) -> None:
    caps = container.read_caps(_cgroup(tmp_path, "200000 100000\n", "4294967296\n"))
    assert caps == container.Caps(2.0, 4 * GIB)
    container.check_caps(caps)


def test_f11_cap_check_rejects_four_cpus(tmp_path: Path) -> None:
    caps = container.read_caps(_cgroup(tmp_path, "400000 100000", "4294967296"))
    with pytest.raises(container.CapMismatch, match="cpus"):
        container.check_caps(caps)


def test_f12_cap_check_rejects_eight_gib(tmp_path: Path) -> None:
    caps = container.read_caps(_cgroup(tmp_path, "200000 100000", str(8 * GIB)))
    with pytest.raises(container.CapMismatch, match="memory"):
        container.check_caps(caps)


def test_an_uncapped_container_is_rejected(tmp_path: Path) -> None:
    caps = container.read_caps(_cgroup(tmp_path, "max 100000", "max"))
    with pytest.raises(container.CapMismatch):
        container.check_caps(caps)


def test_docker_args_carry_the_caps_and_forbid_swap() -> None:
    args = container.docker_run_args("2026-12-03-competitive-cpu")
    assert "--cpus=2" in args and "--memory=4g" in args and "--memory-swap=4g" in args
    assert args[-1] == "2026-12-03-competitive-cpu-container"


def test_the_lane_label_names_the_caps_and_the_container(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("BENCH_LANE", "container")
    monkeypatch.setattr(container, "CGROUP", tmp_path)
    monkeypatch.setattr(
        container,
        "read_caps",
        lambda root=tmp_path: container.Caps(2.0, 4 * GIB),
    )
    from benchlib import host

    manifest = host.host_manifest()
    assert "container" in manifest["chip"] and manifest["cores"] == 2 and manifest["ram_gb"] == 4
    assert os.environ["BENCH_LANE"] == "container"


def test_proc_stat_busy_percent() -> None:
    first = "cpu  100 0 100 700 100 0 0 0 0 0"
    second = "cpu  200 0 200 1000 200 0 0 0 0 0"
    assert hostgate.parse_proc_stat(first, second) == pytest.approx(33.33, abs=0.01)
