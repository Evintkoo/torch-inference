# Copyright (c) 2026 Torviello.
"""T-LEVER-*: lever arms are engine rows, and the launcher waits for a quiet host."""

import json
import logging
import os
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
    assert set(compete.LEVERS) == {
        "engine-prep", "engine-mimalloc", "engine-omp",
        "engine-layout", "engine-batch", "engine-freeze", "engine-onnx",
    }  # fmt: skip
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


# --- ticket 0065 follow-up arms: layout, batch (lane B), freeze, onnx -------------------------


def test_layout_arm_is_the_same_binary_plus_the_channels_last_env() -> None:
    assert Engine(variant="layout").id == "engine-layout"
    assert Engine(variant="layout").binary == Engine().binary
    assert levers.arm_env("layout", Config(1, 2)) == {"TORCH_INPUT_LAYOUT": "channels_last"}


def test_batch_arm_needs_prepare_slots_and_sets_the_batch_env() -> None:
    env = levers.arm_env("batch", Config(2, 1))
    assert env == {
        "TORCH_PREPARE_SLOTS": "2", "TORCH_BATCH_MAX": "4", "TORCH_BATCH_WAIT_US": "2000",
    }  # fmt: skip
    assert Engine(variant="batch").binary == Engine().binary


def test_freeze_and_onnx_arms_have_their_own_binaries() -> None:
    plain = Engine().binary
    freeze, onnx = Engine(variant="freeze"), Engine(variant="onnx")
    assert freeze.binary == levers.arm_binary("freeze") != plain
    assert onnx.binary == levers.arm_binary("onnx") not in (plain, freeze.binary)
    assert levers.arm_env("freeze", Config(1, 2)) == {"TORCH_FREEZE_AT_LOAD": "true"}
    assert levers.arm_env("onnx", Config(1, 2)) == {}


def test_onnx_arm_registers_the_resnet_onnx_asset(tmp_path: Path) -> None:
    import hashlib
    import tomllib

    from benchlib import engine_assets
    from pipelines import registry

    root, registry_path = engine_assets.build(tmp_path, onnx=True)
    record = {r["id"]: r for r in tomllib.loads(registry_path.read_text())["models"]}
    entry = record[registry.BENCH_RESNET]
    source = registry.onnx_path(registry.BENCH_RESNET).read_bytes()
    digest = f"sha256:{hashlib.sha256(source).hexdigest()}"
    assert entry["format"] == "onnx" and entry["content_hash"] == digest
    assert (root / registry.BENCH_RESNET / "asset.bin").read_bytes() == source
    manifest = json.loads((root / registry.BENCH_RESNET / "manifest.json").read_text())
    assert manifest["digest"] == digest and manifest["variants"] == {}


def _engine_tree(tmp_path: Path) -> Path:
    engine = tmp_path / "torviello-engine"
    (engine / "services").mkdir(parents=True)
    (engine / "Cargo.lock").write_text("")
    (engine / "Cargo.toml").write_text("")
    return engine


def _recorder(calls: list, produce: bool = True):
    def run(command, **kwargs):
        calls.append((command, kwargs))
        if produce and "--target-dir" in command:
            binary = Path(command[command.index("--target-dir") + 1]) / "release/torviello-engine"
            binary.parent.mkdir(parents=True, exist_ok=True)
            binary.write_text("")
        return subprocess.CompletedProcess(command, 0)

    return run


def test_freeze_build_uses_its_features_target_and_libtorch(tmp_path: Path) -> None:
    _engine_tree(tmp_path)
    libtorch = tmp_path / "libtorch"
    libtorch.mkdir()
    calls: list = []
    path, _ = levers.build_arm(
        "freeze", tmp_path, run=_recorder(calls), cargo_running=lambda: False, libtorch=libtorch
    )
    command, kwargs = calls[0]
    assert command[:3] == ["nice", "-n", "10"] and "--locked" in command and "-j" in command
    assert command[command.index("--features") + 1] == "torchscript,freeze-shim"
    assert "--no-default-features" in command
    assert kwargs["env"]["LIBTORCH"] == str(libtorch) and kwargs["timeout"] == 20 * 60
    assert path is not None and path.parent.parent.name == "freeze"


def test_freeze_build_is_skipped_with_a_reason_without_libtorch(tmp_path: Path) -> None:
    _engine_tree(tmp_path)
    path, message = levers.build_arm(
        "freeze", tmp_path, run=None, cargo_running=lambda: False, libtorch=tmp_path / "none"
    )
    assert path is None and "freeze build skipped" in message and "LIBTORCH" in message


def test_onnx_build_failure_is_a_skip_with_the_cargo_exit_code(tmp_path: Path) -> None:
    _engine_tree(tmp_path)

    def run(command, **kwargs):
        assert command[command.index("--features") + 1] == "torchscript,onnx"
        return subprocess.CompletedProcess(command, 101)

    path, message = levers.build_arm("onnx", tmp_path, run=run, cargo_running=lambda: False)
    assert path is None and "onnx build skipped" in message and "101" in message


def test_plain_build_runs_only_when_older_than_the_newest_engine_source(tmp_path: Path) -> None:
    engine = _engine_tree(tmp_path)
    binary = engine / "target/release/torviello-engine"
    binary.parent.mkdir(parents=True)
    binary.write_text("")
    os.utime(binary, (1000, 1000))
    calls: list = []
    fresh, message = levers.build_plain(
        tmp_path, run=_recorder(calls), cargo_running=lambda: False, newest=lambda _: 900.0
    )
    assert calls == [] and fresh == binary and "up to date" in message
    stale, _ = levers.build_plain(
        tmp_path, run=_recorder(calls), cargo_running=lambda: False, newest=lambda _: 2000.0
    )
    command = calls[0][0]
    assert stale == binary and command[:3] == ["nice", "-n", "10"]
    assert command[command.index("--features") + 1] == "torchscript"
    assert command[-2:] == ["-p", "torviello-engine"] and "--locked" in command
    assert calls[0][1]["cwd"] == engine and "--target-dir" not in command


def test_plain_build_is_also_needed_when_the_binary_is_missing(tmp_path: Path) -> None:
    _engine_tree(tmp_path)
    calls: list = []
    levers.build_plain(
        tmp_path, run=_recorder(calls), cargo_running=lambda: False, newest=lambda _: 1.0
    )
    assert len(calls) == 1


def test_newest_engine_change_sees_the_latest_source_file(tmp_path: Path) -> None:
    engine = _engine_tree(tmp_path)
    source = engine / "services/lib.rs"
    source.write_text("")
    os.utime(source, (5000, 5000))
    assert levers.newest_engine_change(tmp_path) >= 5000


def test_env_name_check_on_a_fake_binary(tmp_path: Path) -> None:
    binary = tmp_path / "engine"
    binary.write_bytes(b"\x00junk TORCH_PREPARE_SLOTS\x00TORCH_BATCH_MAX\x00")
    assert levers.missing_env_names(binary, ["TORCH_PREPARE_SLOTS", "TORCH_BATCH_MAX"]) == []
    missing = levers.missing_env_names(binary, ["TORCH_BATCH_MAX", "TORCH_BATCH_WAIT_US"])
    assert missing == ["TORCH_BATCH_WAIT_US"]


def test_env_name_check_on_the_real_release_binary_when_it_exists() -> None:
    binary = Engine().binary
    if not binary.exists():
        pytest.skip("no release binary built")
    assert levers.missing_env_names(binary, ["TORCH_INFERENCE_PERMITS"]) == []
    assert levers.missing_env_names(binary, ["TORCH_NO_SUCH_VARIABLE_ZZ"]) != []


def test_every_arm_that_sets_an_env_var_requires_its_name_in_the_binary() -> None:
    config = Config(2, 1)
    for variant in ("prep", "layout", "batch", "freeze", "omp"):
        required = set(levers.REQUIRED_ENV[variant])
        assert set(levers.arm_env(variant, config)) - {"OMP_WAIT_POLICY"} <= required


def test_prepare_arms_refuses_an_arm_whose_binary_lacks_its_env_var(tmp_path: Path) -> None:
    engine = _engine_tree(tmp_path)
    binary = engine / "target/release/torviello-engine"
    binary.parent.mkdir(parents=True)
    binary.write_bytes(b"TORCH_PREPARE_SLOTS TORCH_INPUT_LAYOUT")  # the 2026-12-07 stale binary
    kept, messages = levers.prepare_arms(
        ["engine-prep", "engine-layout", "engine-batch", "engine-omp"],
        tmp_path,
        run=_recorder([]),
        cargo_running=lambda: False,
        newest=lambda _: 0.0,
    )
    assert kept == ["engine-prep", "engine-layout", "engine-omp"]
    refusal = next(m for m in messages if "engine-batch" in m)
    assert "refused" in refusal and "TORCH_BATCH_MAX" in refusal


def test_prepare_arms_drops_an_arm_whose_build_was_skipped(tmp_path: Path) -> None:
    _engine_tree(tmp_path)
    kept, messages = levers.prepare_arms(
        ["engine-onnx"],
        tmp_path,
        run=lambda command, **kw: subprocess.CompletedProcess(command, 1),
        cargo_running=lambda: False,
        newest=lambda _: 0.0,
    )
    assert kept == [] and any("onnx build skipped" in m for m in messages)


def test_the_launcher_runs_every_lever_arm_by_default() -> None:
    parser_defaults = compete.default_arms()
    assert parser_defaults == list(compete.LEVERS)
