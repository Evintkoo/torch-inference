# Copyright (c) 2026 Torviello.
"""T-HOST-*: the benchmark must refuse a busy, throttled or battery-powered host."""

import multiprocessing
import os

import pytest
from benchlib.hostgate import (
    HostBusy,
    HostLimits,
    check,
    parse_cpu_busy,
    parse_power,
    parse_thermal,
    read_host,
)

TOP_SAMPLE = "CPU usage: 54.99% user, 42.59% sys, 2.41% idle \n"


def test_parse_cpu_busy_reads_the_last_sample() -> None:
    text = "CPU usage: 10.0% user, 5.0% sys, 85.0% idle\n" + TOP_SAMPLE
    assert parse_cpu_busy(text) == pytest.approx(97.59)


def test_parse_power_ac_and_battery() -> None:
    assert parse_power("Now drawing from 'AC Power'\n -InternalBattery-0") == "ac"
    assert parse_power("Now drawing from 'Battery Power'\n") == "battery"


def test_parse_thermal_reports_a_recorded_warning() -> None:
    quiet = (
        "Note: No thermal warning level has been recorded\n"
        "Note: No performance warning level has been recorded\n"
    )
    assert parse_thermal(quiet) == "nominal"
    hot = "CPU_Scheduler_Limit \t= 70\nCPU_Available_CPUs \t= 8\n"
    assert parse_thermal(hot) == "throttled"


def test_read_host_has_every_field() -> None:
    record = read_host(sample_seconds=1)
    assert {"load1", "cpu_busy_pct", "power", "thermal", "cores"} <= set(record)
    assert record["cores"] == os.cpu_count()


def _spin(
    stop: multiprocessing.synchronize.Event, running: multiprocessing.synchronize.Semaphore
) -> None:
    running.release()
    while not stop.is_set():
        pass


def test_a_busy_host_is_refused_f3() -> None:
    stop = multiprocessing.Event()
    running = multiprocessing.Semaphore(0)
    workers = [
        multiprocessing.Process(target=_spin, args=(stop, running))
        for _ in range(os.cpu_count() or 4)
    ]
    for worker in workers:
        worker.start()
    try:
        # Sample only once every worker spins: spawning one interpreter per core
        # can take longer than any fixed sleep on a loaded host.
        for _ in workers:
            assert running.acquire(timeout=60), "a spinner never started"
        with pytest.raises(HostBusy) as raised:
            check(HostLimits(max_load1=100.0, max_cpu_busy_pct=30.0, sample_seconds=2))
        assert "cpu_busy" in str(raised.value)
    finally:
        stop.set()
        for worker in workers:
            worker.join()


def test_battery_power_is_refused() -> None:
    with pytest.raises(HostBusy) as raised:
        check(
            HostLimits(max_load1=100.0, max_cpu_busy_pct=100.0, sample_seconds=1),
            record={
                "load1": 0.1,
                "cpu_busy_pct": 1.0,
                "power": "battery",
                "thermal": "nominal",
                "cores": 10,
            },
        )
    assert "power" in str(raised.value)


def test_battery_is_accepted_only_with_the_owner_override_and_load_is_still_checked() -> None:
    record = {
        "load1": 0.1,
        "cpu_busy_pct": 1.0,
        "power": "battery",
        "thermal": "nominal",
        "cores": 10,
    }
    limits = HostLimits(
        max_load1=100.0, max_cpu_busy_pct=100.0, sample_seconds=1, allow_battery=True
    )
    assert check(limits, record=record)["power"] == "battery"
    strict = HostLimits(
        max_load1=0.05, max_cpu_busy_pct=100.0, sample_seconds=1, allow_battery=True
    )
    with pytest.raises(HostBusy) as raised:
        check(strict, record=record)
    assert "load1" in str(raised.value)
