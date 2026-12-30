# Copyright (c) 2026 Torviello.
"""T-GATE-*: load that appears during an interleaved round voids the round (campaign 4 defect)."""

from pathlib import Path
from types import SimpleNamespace

import pytest
from benchlib import campaign, hostgate

LIMITS = hostgate.HostLimits(max_load1=5.0)
WORKLOAD = SimpleNamespace(id="w2-classify-resnet18")
CONTENDERS = {cid: SimpleNamespace(id=cid) for cid in ("engine", "engine-prep")}
TUNED = {cid: {WORKLOAD.id: None} for cid in CONTENDERS}


def fake_group(contender, workload, config, models, protocol, golden, state, run, record=True):
    """Stands in for one measured group: records one row for each cell."""
    state.cells.setdefault(f"{workload.id}|{contender.id}|1", []).append({"rps": float(run)})
    state.done.append(f"{run}|{contender.id}|{workload.id}")


def quiet(_: hostgate.HostLimits) -> dict:
    return {"load1": 1.0}


def drive(tmp_path: Path, loads: list[float], runs: int = 2):
    """Run the campaign; each load-probe call after a group pops the next scripted value."""
    script = list(loads)

    def probe() -> float:
        return script.pop(0) if script else 1.0

    return campaign.run_campaign(
        CONTENDERS, TUNED, [WORKLOAD], [], campaign.Protocol(runs=runs, burn_in=0), None,
        tmp_path / "state.json", LIMITS, group_fn=fake_group, wait=quiet, load_probe=probe,
    )  # fmt: skip


def test_a_quiet_campaign_voids_nothing(tmp_path: Path) -> None:
    state = drive(tmp_path, [])
    assert state.voided == []
    assert len(state.cells["w2-classify-resnet18|engine|1"]) == 2


def test_t_gate_1_a_mid_round_spike_voids_and_repeats_the_round(tmp_path: Path) -> None:
    # round 0: first group quiet, second group sees load 9.0 -> void; the repeat is quiet
    state = drive(tmp_path, [1.0, 9.0])
    assert len(state.voided) == 1 and state.voided[0]["peak_load1"] == 9.0
    rows = state.cells["w2-classify-resnet18|engine|1"]
    assert len(rows) == 2  # exactly `runs` rows: the voided attempt left nothing behind
    assert len(state.hosts) == 2


def test_a_spike_in_the_last_group_voids_too(tmp_path: Path) -> None:
    state = drive(tmp_path, [1.0, 1.0, 1.0, 9.0])
    assert len(state.voided) == 1 and state.voided[0]["run"] == 1


def test_a_host_that_never_calms_gives_up(tmp_path: Path) -> None:
    with pytest.raises(hostgate.HostBusy, match="voided"):
        drive(tmp_path, [9.0] * 100)


def test_resume_skips_finished_rounds(tmp_path: Path) -> None:
    drive(tmp_path, [])
    again = drive(tmp_path, [9.0] * 100)  # would void forever if it re-measured
    assert len(again.hosts) == 2 and again.voided == []


def test_resume_skips_groups_measured_by_the_real_run_group(tmp_path: Path, monkeypatch) -> None:
    """The fake group above marks itself done; the real one must do so under the same key."""
    monkeypatch.setattr(campaign, "idle_rss", lambda handle: 1)
    monkeypatch.setattr(campaign, "parity_gate", lambda *_: SimpleNamespace(verdict="pass"))
    monkeypatch.setattr(campaign, "measure_cell", lambda *_: {"rps": 1.0})
    started = []

    def contender(cid: str) -> SimpleNamespace:
        def start(*_: object) -> SimpleNamespace:
            started.append(cid)
            return SimpleNamespace(ready_ms=1.0)

        return SimpleNamespace(id=cid, start=start, stop=lambda handle: None)

    contenders = {cid: contender(cid) for cid in CONTENDERS}
    tuned = {cid: {WORKLOAD.id: SimpleNamespace(workers=2)} for cid in CONTENDERS}
    for _ in range(2):
        state = campaign.run_campaign(
            contenders, tuned, [WORKLOAD], [], campaign.Protocol(runs=2, burn_in=1), None,
            tmp_path / "state.json", LIMITS, wait=quiet, load_probe=lambda: 1.0,
        )  # fmt: skip
    assert len(started) == 6  # 3 rounds x 2 contenders; the second call measures nothing
    assert {len(rows) for rows in state.cells.values()} == {2}


def test_f3_loads_every_core_before_it_checks_the_gate() -> None:
    """F3 read the host early, and its loops waited on a shared lock: it could report `accepted`."""
    from benchlib import faults

    assert faults.f3() == "refused"
