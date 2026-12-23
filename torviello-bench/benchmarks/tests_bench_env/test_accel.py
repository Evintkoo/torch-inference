# Copyright (c) 2026 Torviello.
"""T-CML-8: Neural Engine rows stay out of the CPU comparison, and "faster" needs separation."""

from benchlib import accel, compete


def rows(arm, clients, values):
    return [{"arm": arm, "clients": clients, "rps": value} for value in values]


def test_neural_engine_rows_never_reach_cpu_verdicts():
    accelerated = {accel.NEW, "fastapi-ort-coreml"}
    assert not accelerated & {*compete.FACTORIES, *compete.LEVERS, *compete.RIVALS}
    assert "LOCAL-ONLY" in accel.LABEL


def test_faster_needs_every_new_run_beyond_every_other_run():
    clear = accel.summarise(rows(accel.NEW, 1, [500, 520, 510]) + rows(accel.OLD, 1, [100, 90]))
    assert clear["1"][accel.OLD] == {
        "runs": 2, "rps_median": 95.0, "ratio": 5.37, "separated": True,
    }  # fmt: skip
    overlap = accel.summarise(rows(accel.NEW, 1, [500, 90]) + rows(accel.OLD, 1, [100, 80]))
    assert overlap["1"][accel.OLD]["separated"] is False


def test_both_coreml_arms_are_marked_as_accelerators():
    arms = accel.arms(None, None)
    assert {arms[a]()[0].role for a in (accel.NEW, "fastapi-ort-coreml")} == {"accelerator"}
