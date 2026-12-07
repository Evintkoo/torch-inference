# Copyright (c) 2026 Torviello.
"""T-LEVER-*: lever arms are engine rows, and the launcher waits for a quiet host."""

import logging
import subprocess
from pathlib import Path

import pytest
from benchlib import compete, hostgate, levers
from benchlib.contenders.base import Config
from benchlib.contenders.engine import Engine

BUSY = hostgate.HostBusy("load1 70 > 5.0")


def test_prep_arm_differs_from_engine_only_by_its_slots_env() -> None:
    config = Config(2, 1)
    prep, plain = Engine(variant="prep"), Engine()
    assert prep.id == "engine-prep" and plain.id == "engine"
    assert levers.arm_env("prep", config) == {"TORCH_PREPARE_SLOTS": "2"}
    assert levers.arm_env(None, config) == {}
    assert prep.extra_grid == plain.extra_grid and prep.role == "lever"


def test_mimalloc_arm_uses_its_own_binary_and_no_extra_env() -> None:
    arm = Engine(variant="mimalloc")
    assert arm.binary == levers.MIMALLOC_BINARY != Engine().binary
    assert levers.arm_env("mimalloc", Config(1, 2)) == {}


def test_omp_arm_differs_from_engine_only_by_the_spin_policy_env() -> None:
    config = Config(1, 2)
    assert Engine(variant="omp").id == "engine-omp"
    assert levers.arm_env("omp", config) == {"OMP_WAIT_POLICY": "ACTIVE"}


def test_arms_are_registered_as_contenders_but_not_in_the_default_campaign() -> None:
    assert set(compete.LEVERS) == {"engine-prep", "engine-mimalloc", "engine-omp"}
    assert not set(compete.LEVERS) & set(compete.FACTORIES)
    assert all(compete.LEVERS[cid]().id == cid for cid in compete.LEVERS)


def test_wait_polls_every_60s_logs_each_poll_and_returns_when_quiet(caplog) -> None:
    results = [BUSY, BUSY, {"load1": 2.0}]
    sleeps: list[float] = []

    def check(_: hostgate.HostLimits) -> dict:
        item = results.pop(0)
        if isinstance(item, Exception):
            raise item
        return item

    with caplog.at_level(logging.INFO, logger="benchlib.levers"):
        host = levers.wait_until_quiet(
            hostgate.HostLimits(), max_wait_s=3600, check=check, sleep=sleeps.append
        )
    assert host["load1"] == 2.0 and sleeps == [60, 60]
    assert sum("quiet_poll" in r.message for r in caplog.records) == 3


def test_wait_gives_up_after_the_max_wait() -> None:
    now = [0.0]

    def sleep(seconds: float) -> None:
        now[0] += seconds

    def check(_: hostgate.HostLimits) -> dict:
        raise BUSY

    with pytest.raises(levers.QuietTimeout, match="load1 70"):
        levers.wait_until_quiet(
            hostgate.HostLimits(),
            max_wait_s=150,
            check=check,
            sleep=sleep,
            clock=lambda: now[0],
        )
    assert now[0] == 180  # polled at 0, 60, 120, 180 then gave up


def test_build_is_skipped_with_a_message_without_a_lockfile(tmp_path: Path) -> None:
    (tmp_path / "torviello-engine").mkdir()
    ran: list[list[str]] = []
    path, message = levers.build_mimalloc(tmp_path, run=lambda *a, **k: ran.append(a[0]))
    assert path is None and "Cargo.lock" in message and ran == []


def test_build_command_is_nice_j2_locked_with_a_separate_target(tmp_path: Path) -> None:
    engine = tmp_path / "torviello-engine"
    engine.mkdir()
    (engine / "Cargo.lock").write_text("")
    (engine / "Cargo.toml").write_text("")
    calls: list[list[str]] = []

    def run(command, **kwargs):
        calls.append(command)
        binary = Path(command[command.index("--target-dir") + 1]) / "release/torviello-engine"
        binary.parent.mkdir(parents=True)
        binary.write_text("")
        return subprocess.CompletedProcess(command, 0)

    path, _ = levers.build_mimalloc(tmp_path, run=run, cargo_running=lambda: False)
    command = calls[0]
    assert command[:3] == ["nice", "-n", "10"] and "-j" in command and "2" in command
    assert "--locked" in command and "--release" in command
    assert command[command.index("--features") + 1] == "torchscript,mimalloc"
    target = command[command.index("--target-dir") + 1]
    assert target != str(engine / "target") and path is not None


def test_build_refuses_to_overlap_another_cargo(tmp_path: Path) -> None:
    engine = tmp_path / "torviello-engine"
    engine.mkdir()
    (engine / "Cargo.lock").write_text("")
    (engine / "Cargo.toml").write_text("")
    path, message = levers.build_mimalloc(tmp_path, run=None, cargo_running=lambda: True)
    assert path is None and "another cargo" in message
