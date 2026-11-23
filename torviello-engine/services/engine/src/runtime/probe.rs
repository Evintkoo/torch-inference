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
}

impl Backend {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Vulkan => "vulkan",
        }
    }

    /// Whether this binary can drive the backend at all.
    #[must_use]
    pub const fn compiled(self) -> bool {
        match self {
            Self::Metal => cfg!(all(feature = "metal", target_os = "macos")),
            Self::Vulkan => cfg!(feature = "vulkan"),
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
    if !backend.compiled() {
        return Err(ProbeError::NotCompiled);
    }
    match backend {
        Backend::Metal => metal_exec(),
        Backend::Vulkan => vulkan_exec(),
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
            info: Some(info),
        },
        _ => BackendSupport {
            compiled,
            present: false,
            info: None,
        },
    }
}

/// Capability snapshot for the running binary and host.
#[must_use]
pub fn probe() -> DeviceSupport {
    tracing::debug!(step = "probe.has_mps", "probing metal");
    let metal = support_from(Backend::Metal.compiled(), probe_exec(Backend::Metal));
    tracing::debug!(step = "probe.has_vulkan", "probing vulkan");
    let vulkan = support_from(Backend::Vulkan.compiled(), probe_exec(Backend::Vulkan));
    for (backend, support) in [(Backend::Metal, metal), (Backend::Vulkan, vulkan)] {
        if let Some(info) = support.info {
            tracing::info!(
                event = "accelerator_probe",
                backend = backend.name(),
                device_class = info.device_name_class,
                driver_ver_class = info.driver_class,
                "accelerator executed the probe op"
            );
        }
    }
    DeviceSupport { metal, vulkan }
}

#[cfg(all(feature = "metal", target_os = "macos"))]
fn metal_exec() -> Result<ProbeInfo, ProbeError> {
    use tch::{Device, Kind, Tensor};

    if !tch::utils::has_mps() {
        return Err(ProbeError::DeviceAbsent);
    }
    let sum = Tensor::f_ones([2], (Kind::Float, Device::Mps))
        .and_then(|ones| ones.f_add(&ones))
        .and_then(|twice| twice.f_sum(Kind::Float))
        .and_then(|total| total.f_to_device(Device::Cpu))
        .and_then(|total| f64::try_from(&total))
        .map_err(|_| ProbeError::ExecutionFailed)?;
    if (sum - 4.0).abs() > f64::EPSILON {
        return Err(ProbeError::ExecutionFailed);
    }
    Ok(ProbeInfo {
        backend: "metal",
        device_name_class: if cfg!(target_arch = "aarch64") {
            "apple_silicon"
        } else {
            "mac_gpu"
        },
        memory_total_mib: macos_memory_mib(),
        driver_class: "libtorch_mps",
        precision: "fp32",
    })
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
    use tch::{Device, Kind, Tensor};

    if !tch::utils::has_vulkan() {
        return Err(ProbeError::DeviceAbsent);
    }
    let sum = Tensor::f_ones([2], (Kind::Float, Device::Vulkan))
        .and_then(|ones| ones.f_add(&ones))
        .and_then(|twice| twice.f_to_device(Device::Cpu))
        .and_then(|twice| twice.f_sum(Kind::Float))
        .and_then(|total| f64::try_from(&total))
        .map_err(|_| ProbeError::ExecutionFailed)?;
    if (sum - 4.0).abs() > f64::EPSILON {
        return Err(ProbeError::ExecutionFailed);
    }
    Ok(ProbeInfo {
        backend: "vulkan",
        device_name_class: "vulkan_gpu",
        memory_total_mib: None,
        driver_class: "libtorch_vulkan",
        precision: "fp32",
    })
}

#[cfg(not(feature = "vulkan"))]
fn vulkan_exec() -> Result<ProbeInfo, ProbeError> {
    Err(ProbeError::NotCompiled)
}
