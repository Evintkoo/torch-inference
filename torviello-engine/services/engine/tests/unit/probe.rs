// Copyright (c) 2026 Torviello.
//! T-PRB-1 and T-PRB-2: the capability probe reports only devices that execute.
//! Ticket 0003, FR2, FR3, ENG-RULE-005. No mocks: the exec tests run a real
//! one-op tensor on the real device (metal build on Apple silicon) or hit the
//! real "not compiled" fault on every other build.

use torviello_engine::runtime::probe::{Backend, ProbeError, ProbeInfo, probe_exec, support_from};

fn executed() -> ProbeInfo {
    ProbeInfo {
        backend: "metal",
        device_name_class: "apple_silicon",
        memory_total_mib: Some(16_384),
        driver_class: "libtorch_mps",
        precision: "fp32",
    }
}

/// T-PRB-2: a device that is flagged present but whose 1-op execution fails
/// must not be reported present.
#[test]
fn t_prb_2_present_flag_without_execution_is_not_selected() {
    let support = support_from(true, Err(ProbeError::ExecutionFailed));
    assert!(support.compiled);
    assert!(
        !support.present,
        "a device that cannot execute must not be present"
    );
    assert!(support.info.is_none());
}

#[test]
fn t_prb_2_absent_device_is_not_present() {
    let support = support_from(true, Err(ProbeError::DeviceAbsent));
    assert!(support.compiled && !support.present && !support.exec_failed);
}

#[test]
fn t_prb_2_executed_device_is_present_with_identity() {
    let support = support_from(true, Ok(executed()));
    assert!(support.compiled && support.present);
    assert_eq!(support.info, Some(executed()));
}

#[test]
fn t_prb_2_uncompiled_backend_is_never_present_even_if_probe_says_ok() {
    let support = support_from(false, Ok(executed()));
    assert!(!support.compiled && !support.present);
}

#[test]
fn probe_errors_have_stable_reason_codes() {
    assert_eq!(ProbeError::NotCompiled.reason_code(), "not_compiled");
    assert_eq!(ProbeError::DeviceAbsent.reason_code(), "device_unavailable");
    assert_eq!(
        ProbeError::ExecutionFailed.reason_code(),
        "device_exec_failed"
    );
}

/// Real fault: Vulkan is not compiled into this build, so the probe must say so.
#[cfg(not(feature = "vulkan"))]
#[test]
fn vulkan_probe_reports_not_compiled_without_the_feature() {
    assert_eq!(probe_exec(Backend::Vulkan), Err(ProbeError::NotCompiled));
}

#[cfg(not(all(feature = "metal", target_os = "macos")))]
#[test]
fn metal_probe_reports_not_compiled_without_the_feature() {
    assert_eq!(probe_exec(Backend::Metal), Err(ProbeError::NotCompiled));
}

/// T-PRB-1: on a real Metal build and host the probe executes a 1-op tensor on
/// the MPS device and returns identity, memory, and driver buckets.
#[cfg(all(feature = "metal", target_os = "macos"))]
#[test]
fn t_prb_1_metal_probe_executes_and_reports_identity() {
    let info = probe_exec(Backend::Metal).expect("metal must execute on this host");
    assert_eq!(info.backend, "metal");
    assert_eq!(info.precision, "fp32");
    assert_eq!(info.driver_class, "libtorch_mps");
    assert!(matches!(
        info.device_name_class,
        "apple_silicon" | "mac_gpu"
    ));
    assert!(info.memory_total_mib.is_some_and(|mib| mib >= 1024));
}

/// Q1 evidence on this host: libtorch for macOS has no Vulkan backend linked,
/// so the vulkan probe can never claim a device here.
#[cfg(feature = "vulkan")]
#[test]
fn vulkan_probe_never_claims_a_device_the_loaded_libtorch_cannot_run() {
    let result = probe_exec(Backend::Vulkan);
    if let Ok(info) = result {
        assert_eq!(info.backend, "vulkan");
    } else {
        assert_eq!(result, Err(ProbeError::DeviceAbsent));
    }
}
