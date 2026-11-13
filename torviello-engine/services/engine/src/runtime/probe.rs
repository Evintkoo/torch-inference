// Copyright (c) 2026 Torviello.
//! Host capability probe for the accelerator planner.
use super::device::{BackendSupport, DeviceSupport};

/// Capability snapshot for the running binary and host.
pub(super) fn probe() -> DeviceSupport {
    DeviceSupport {
        metal: BackendSupport {
            compiled: cfg!(all(feature = "metal", target_os = "macos")),
            present: metal_present(),
        },
        vulkan: BackendSupport {
            compiled: cfg!(feature = "vulkan"),
            present: vulkan_present(),
        },
    }
}

#[cfg(all(feature = "metal", target_os = "macos"))]
fn metal_present() -> bool {
    tch::utils::has_mps()
}

#[cfg(not(all(feature = "metal", target_os = "macos")))]
fn metal_present() -> bool {
    false
}

#[cfg(feature = "vulkan")]
fn vulkan_present() -> bool {
    tch::utils::has_vulkan()
}

#[cfg(not(feature = "vulkan"))]
fn vulkan_present() -> bool {
    false
}
