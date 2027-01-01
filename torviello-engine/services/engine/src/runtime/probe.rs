// Copyright (c) 2026 Torviello.
//! Host capability probe for the accelerator planner (ticket 0003, FR2, FR3).
//!
//! A device is reported present only after a one-op tensor has run on it
//! (ENG-RULE-005): `has_mps()` or `has_vulkan()` alone is a claim, the
//! execution is the proof. Identity is reported as class buckets, never raw
//! driver or device strings (redaction).
use serde::Serialize;

use super::device::{BackendSupport, DeviceSupport};

/// Accelerator backends the probe can drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Metal,
    Vulkan,
    Coreml,
}

impl Backend {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Vulkan => "vulkan",
            Self::Coreml => "coreml",
        }
    }

    /// Whether this binary can drive the backend at all.
    #[must_use]
    pub const fn compiled(self) -> bool {
        match self {
            Self::Metal => cfg!(all(feature = "metal", target_os = "macos")),
            Self::Vulkan => cfg!(feature = "vulkan"),
            Self::Coreml => cfg!(all(feature = "onnx", target_os = "macos")),
        }
    }
}

/// Identity of a device that executed the probe op.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProbeInfo {
    pub backend: &'static str,
    pub device_name_class: &'static str,
    /// Total memory the device can use, when the host can state it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_total_mib: Option<u64>,
    pub driver_class: &'static str,
    pub precision: &'static str,
}

/// Why a backend is not usable on this host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeError {
    NotCompiled,
    DeviceAbsent,
    ExecutionFailed,
}

impl ProbeError {
    /// Stable code used in logs and `fallback_reason`.
    #[must_use]
    pub const fn reason_code(self) -> &'static str {
        match self {
            Self::NotCompiled => "not_compiled",
            Self::DeviceAbsent => "device_unavailable",
            Self::ExecutionFailed => "device_exec_failed",
        }
    }
}

/// Run a one-op tensor on the backend's device and describe the device.
pub fn probe_exec(backend: Backend) -> Result<ProbeInfo, ProbeError> {
    probe_exec_with(backend.compiled(), backend)
}

/// [`probe_exec`] with the compiled-in answer given, so the refusal for a
/// backend this binary was built without is testable in any build.
fn probe_exec_with(compiled: bool, backend: Backend) -> Result<ProbeInfo, ProbeError> {
    if !compiled {
        return Err(ProbeError::NotCompiled);
    }
    match backend {
        Backend::Metal => metal_exec(),
        Backend::Vulkan => vulkan_exec(),
        Backend::Coreml => coreml_exec(),
    }
}

/// Fold a probe result into planner input. A backend is present only when the
/// probe executed; a failed or absent probe never counts as present.
#[must_use]
pub fn support_from(compiled: bool, probe: Result<ProbeInfo, ProbeError>) -> BackendSupport {
    match probe {
        Ok(info) if compiled => BackendSupport {
            compiled,
            present: true,
            exec_failed: false,
            info: Some(info),
        },
        other => BackendSupport {
            compiled,
            present: false,
            exec_failed: compiled && other == Err(ProbeError::ExecutionFailed),
            info: None,
        },
    }
}

#[cfg(all(feature = "onnx", target_os = "macos"))]
fn coreml_exec() -> Result<ProbeInfo, ProbeError> {
    super::coreml::probe()
}

#[cfg(not(all(feature = "onnx", target_os = "macos")))]
fn coreml_exec() -> Result<ProbeInfo, ProbeError> {
    Err(ProbeError::NotCompiled)
}

/// Capability snapshot for the running binary and host. The `CoreML` probe compiles a
/// model, so it runs only when `coreml_requested`; a start without it pays nothing.
#[must_use]
pub fn probe(coreml_requested: bool) -> DeviceSupport {
    tracing::debug!(step = "probe.has_mps", "probing metal");
    let metal = support_from(Backend::Metal.compiled(), probe_exec(Backend::Metal));
    tracing::debug!(step = "probe.has_vulkan", "probing vulkan");
    let vulkan = support_from(Backend::Vulkan.compiled(), probe_exec(Backend::Vulkan));
    let compiled = Backend::Coreml.compiled();
    let coreml = if coreml_requested {
        tracing::debug!(step = "probe.coreml", "probing coreml");
        support_from(compiled, probe_exec(Backend::Coreml))
    } else {
        BackendSupport {
            compiled,
            ..BackendSupport::default()
        }
    };
    DeviceSupport {
        metal,
        vulkan,
        coreml,
    }
}

#[cfg(all(feature = "metal", target_os = "macos"))]
fn metal_exec() -> Result<ProbeInfo, ProbeError> {
    device_exec(
        tch::utils::has_mps(),
        tch::Device::Mps,
        sum_on_device,
        ProbeInfo {
            backend: "metal",
            device_name_class: mac_name_class(cfg!(target_arch = "aarch64")),
            memory_total_mib: macos_memory_mib(),
            driver_class: "libtorch_mps",
            precision: "fp32",
        },
    )
}

/// Class bucket for a Mac GPU: Apple silicon, or any other Mac GPU.
#[cfg(all(feature = "metal", target_os = "macos"))]
fn mac_name_class(apple_silicon: bool) -> &'static str {
    if apple_silicon {
        "apple_silicon"
    } else {
        "mac_gpu"
    }
}

#[cfg(not(all(feature = "metal", target_os = "macos")))]
fn metal_exec() -> Result<ProbeInfo, ProbeError> {
    Err(ProbeError::NotCompiled)
}

/// Unified memory size. tch 0.27 exposes no MPS memory query, so the host
/// total is the honest upper bound the Metal device can address.
#[cfg(all(feature = "metal", target_os = "macos"))]
fn macos_memory_mib() -> Option<u64> {
    let output = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()?;
    let bytes: u64 = String::from_utf8(output.stdout).ok()?.trim().parse().ok()?;
    Some(bytes / (1024 * 1024))
}

#[cfg(feature = "vulkan")]
fn vulkan_exec() -> Result<ProbeInfo, ProbeError> {
    device_exec(
        tch::utils::has_vulkan(),
        tch::Device::Vulkan,
        sum_on_host,
        ProbeInfo {
            backend: "vulkan",
            device_name_class: "vulkan_gpu",
            memory_total_mib: None,
            driver_class: "libtorch_vulkan",
            precision: "fp32",
        },
    )
}

/// The one-op proof shared by every backend: refuse an absent device, then
/// require `run(device)` (two ones added and summed on it) to give exactly 4.
#[cfg(any(all(feature = "metal", target_os = "macos"), feature = "vulkan"))]
fn device_exec(
    available: bool,
    device: tch::Device,
    run: impl FnOnce(tch::Device) -> Result<f64, tch::TchError>,
    info: ProbeInfo,
) -> Result<ProbeInfo, ProbeError> {
    if !available {
        return Err(ProbeError::DeviceAbsent);
    }
    let sum = run(device).map_err(|_| ProbeError::ExecutionFailed)?;
    if (sum - 4.0).abs() > f64::EPSILON {
        return Err(ProbeError::ExecutionFailed);
    }
    Ok(info)
}

/// `ones(2) + ones(2)`, summed on `device`, read back on the CPU (Metal).
#[cfg(all(feature = "metal", target_os = "macos"))]
fn sum_on_device(device: tch::Device) -> Result<f64, tch::TchError> {
    use tch::{Device, Kind, Tensor};
    Tensor::f_ones([2], (Kind::Float, device))
        .and_then(|ones| ones.f_add(&ones))
        .and_then(|twice| twice.f_sum(Kind::Float))
        .and_then(|total| total.f_to_device(Device::Cpu))
        .and_then(|total| f64::try_from(&total))
}

/// `ones(2) + ones(2)` on `device`, moved to the CPU and summed there (Vulkan
/// has no sum kernel in libtorch 2.15).
#[cfg(feature = "vulkan")]
fn sum_on_host(device: tch::Device) -> Result<f64, tch::TchError> {
    use tch::{Device, Kind, Tensor};
    Tensor::f_ones([2], (Kind::Float, device))
        .and_then(|ones| ones.f_add(&ones))
        .and_then(|twice| twice.f_to_device(Device::Cpu))
        .and_then(|twice| twice.f_sum(Kind::Float))
        .and_then(|total| f64::try_from(&total))
}

#[cfg(not(feature = "vulkan"))]
fn vulkan_exec() -> Result<ProbeInfo, ProbeError> {
    Err(ProbeError::NotCompiled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backend_not_compiled_in_is_refused_before_any_device_call() {
        for backend in [Backend::Metal, Backend::Vulkan, Backend::Coreml] {
            assert_eq!(
                probe_exec_with(false, backend),
                Err(ProbeError::NotCompiled)
            );
        }
    }

    #[test]
    fn coreml_is_probed_only_when_asked_for() {
        let compiled = Backend::Coreml.compiled();
        let idle = probe(false).coreml;
        assert_eq!((idle.compiled, idle.present), (compiled, false));
        let asked = probe(true).coreml;
        assert_eq!((asked.compiled, asked.present), (compiled, compiled));
        assert_eq!(asked.info.is_some(), compiled);
    }

    #[cfg(any(all(feature = "metal", target_os = "macos"), feature = "vulkan"))]
    fn info() -> ProbeInfo {
        ProbeInfo {
            backend: "test",
            device_name_class: "test_gpu",
            memory_total_mib: None,
            driver_class: "test",
            precision: "fp32",
        }
    }

    #[cfg(any(all(feature = "metal", target_os = "macos"), feature = "vulkan"))]
    #[test]
    fn the_one_op_proof_needs_a_present_device_a_run_and_the_exact_sum() {
        let cpu = tch::Device::Cpu;
        // A run that would succeed: only the absence check can refuse here.
        assert_eq!(
            device_exec(false, cpu, |_| Ok(4.0), info()),
            Err(ProbeError::DeviceAbsent)
        );
        let failed = |_| Err(tch::TchError::Kind("no kernel".to_owned()));
        assert_eq!(
            device_exec(true, cpu, failed, info()),
            Err(ProbeError::ExecutionFailed)
        );
        assert_eq!(
            device_exec(true, cpu, |_| Ok(3.0), info()),
            Err(ProbeError::ExecutionFailed)
        );
        assert_eq!(device_exec(true, cpu, |_| Ok(4.0), info()), Ok(info()));
        // The device given is the one handed to the run.
        assert_eq!(
            device_exec(true, cpu, |d| Ok(if d == cpu { 4.0 } else { 0.0 }), info()),
            Ok(info())
        );
    }

    #[cfg(all(feature = "metal", target_os = "macos"))]
    #[test]
    fn the_metal_proof_sums_to_four_and_names_the_gpu_class() {
        assert_eq!(sum_on_device(tch::Device::Cpu).ok(), Some(4.0));
        assert_eq!(mac_name_class(true), "apple_silicon");
        assert_eq!(mac_name_class(false), "mac_gpu");
    }

    #[cfg(feature = "vulkan")]
    #[test]
    fn the_vulkan_proof_sums_to_four_on_the_host() {
        assert_eq!(sum_on_host(tch::Device::Cpu).ok(), Some(4.0));
    }

    /// A backend that is said to be compiled in and is not still has no probe.
    #[test]
    fn a_backend_without_its_code_has_no_probe() {
        for backend in [Backend::Metal, Backend::Vulkan, Backend::Coreml] {
            let answer = probe_exec_with(true, backend);
            if !backend.compiled() {
                assert!(
                    matches!(answer, Err(ProbeError::NotCompiled)),
                    "{backend:?}"
                );
            }
        }
    }
}
