# Copyright (c) 2026 Torviello.
"""Ticket 0003, NFR1/FR4: the device axis of the harness.

Accelerator evidence comes only from runners that declare ``ACCEL_ISOLATED=1``;
a benchmark never runs on a silent CPU fallback.
"""

from __future__ import annotations

import pytest
from benchlib import device


def test_devices_are_cpu_metal_vulkan() -> None:
    assert device.DEVICES == ("cpu", "metal", "vulkan")


def test_cpu_needs_no_isolation_marker() -> None:
    device.require_isolated("cpu", {})


@pytest.mark.parametrize("target", ["metal", "vulkan"])
def test_accelerators_refuse_to_run_without_the_isolation_marker(target: str) -> None:
    with pytest.raises(device.NotIsolatedError, match="ACCEL_ISOLATED"):
        device.require_isolated(target, {})
    for bad in ("0", "", "true", "yes", " 1"):
        with pytest.raises(device.NotIsolatedError):
            device.require_isolated(target, {"ACCEL_ISOLATED": bad})
    device.require_isolated(target, {"ACCEL_ISOLATED": "1"})


def test_unknown_device_is_rejected() -> None:
    with pytest.raises(ValueError, match="cuda"):
        device.require_isolated("cuda", {"ACCEL_ISOLATED": "1"})


BASE = (
    'schema = "x"\naccelerator_fallback = "cpu"\n\n[accelerators]\nmetal = false\nvulkan = false\n'
)


def test_cpu_config_is_unchanged() -> None:
    assert device.accelerator_config(BASE, "cpu") == BASE


def test_metal_config_enables_metal_and_forbids_silent_fallback() -> None:
    text = device.accelerator_config(BASE, "metal")
    assert "metal = true" in text
    assert "vulkan = false" in text
    assert 'accelerator_fallback = "fail"' in text


def test_vulkan_config_enables_vulkan_and_forbids_silent_fallback() -> None:
    text = device.accelerator_config(BASE, "vulkan")
    assert "vulkan = true" in text
    assert "metal = false" in text
    assert 'accelerator_fallback = "fail"' in text


def test_config_without_the_expected_keys_is_refused() -> None:
    with pytest.raises(ValueError, match="accelerator_fallback"):
        device.accelerator_config('schema = "x"\n[accelerators]\nmetal = false\n', "metal")


def ready(selected: str, reason: str | None = None) -> dict:
    accelerator = {"requested": "metal", "selected": selected}
    if reason:
        accelerator["fallback_reason"] = reason
    return {"ready": True, "accelerator": accelerator}


def test_selected_device_must_be_the_requested_one() -> None:
    device.assert_selected(ready("metal"), "metal")


def test_a_fallback_aborts_the_run_and_names_the_reason() -> None:
    with pytest.raises(device.DeviceFallbackError, match="device_unavailable"):
        device.assert_selected(ready("cpu", "device_unavailable"), "metal")


def test_missing_accelerator_object_aborts_the_run() -> None:
    with pytest.raises(device.DeviceFallbackError):
        device.assert_selected({"ready": True}, "metal")


def test_vram_sysfs_value_is_parsed_in_bytes() -> None:
    assert device.parse_vram_used("123456789\n") == 123456789
    with pytest.raises(ValueError):
        device.parse_vram_used("n/a")


def test_peak_device_memory_takes_the_maximum_sample() -> None:
    assert device.peak([10, 40, 20]) == 40
    with pytest.raises(ValueError, match="no samples"):
        device.peak([])


def test_metal_memory_is_unified_and_reported_as_process_rss() -> None:
    source = device.memory_source("metal", peak_rss_bytes=1234, vram_samples=[])
    assert source == {"source": "process_rss_unified_memory", "peak_bytes": 1234}


def test_vulkan_memory_without_a_source_aborts_instead_of_skipping() -> None:
    with pytest.raises(device.DeviceMemoryUnavailableError):
        device.memory_source("vulkan", peak_rss_bytes=1, vram_samples=[])


def test_vulkan_memory_uses_the_sampled_vram_peak() -> None:
    source = device.memory_source("vulkan", peak_rss_bytes=1, vram_samples=[5, 9, 7])
    assert source == {"source": "drm_mem_info_vram_used", "peak_bytes": 9}


def test_cpu_has_no_device_memory() -> None:
    assert device.memory_source("cpu", peak_rss_bytes=1, vram_samples=[]) is None


def test_profile_names_follow_the_device() -> None:
    assert device.profile_for("cpu") == "minimal-cpu-torchscript"
    assert device.profile_for("metal") == "metal-torchscript"
    assert device.profile_for("vulkan") == "vulkan-torchscript"


def test_runner_refuses_an_accelerator_run_outside_an_isolated_runner(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from benchlib import runner  # noqa: PLC0415

    monkeypatch.delenv(device.ISOLATED_ENV, raising=False)
    args = runner.parser().parse_args(["--device", "metal", "--binary", "does/not/exist"])
    with pytest.raises(device.NotIsolatedError):
        runner.run(args)


def test_runner_only_writes_the_parity_reference_from_cpu(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from benchlib import runner  # noqa: PLC0415

    monkeypatch.setenv(device.ISOLATED_ENV, "1")
    args = runner.parser().parse_args(
        ["--device", "vulkan", "--write-parity-reference", "x.json", "--binary", "does/not/exist"]
    )
    with pytest.raises(ValueError, match="CPU run only"):
        runner.run(args)


def test_runner_rejects_an_unknown_device() -> None:
    from benchlib import runner  # noqa: PLC0415

    with pytest.raises(SystemExit):
        runner.parser().parse_args(["--device", "cuda"])
