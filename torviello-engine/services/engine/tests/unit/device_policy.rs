// Copyright (c) 2026 Torviello.
//! T-POL-1..4: accelerator fallback policy (ticket 0003, FR1, FR3, PERF-04.04).
//! `probe_with` builds a real `DeviceSupport` value; nothing is mocked.

use torviello_engine::config::Accelerators;
use torviello_engine::runtime::device::{
    BackendSupport, DeviceSupport, FallbackPolicy, Refusal, decide,
};
use torviello_engine::runtime::probe::{Backend, ProbeInfo};

fn info(backend: &'static str) -> ProbeInfo {
    ProbeInfo {
        backend,
        device_name_class: if backend == "metal" {
            "apple_silicon"
        } else {
            "vulkan_gpu"
        },
        memory_total_mib: (backend == "metal").then_some(32_768),
        driver_class: if backend == "metal" {
            "libtorch_mps"
        } else {
            "libtorch_vulkan"
        },
        precision: "fp32",
    }
}

/// Backends listed are compiled and executed a probe op; the rest are not compiled.
fn probe_with(present: &[Backend]) -> DeviceSupport {
    let support = |backend: Backend| {
        if present.contains(&backend) {
            BackendSupport {
                compiled: true,
                present: true,
                exec_failed: false,
                info: Some(info(backend.name())),
            }
        } else {
            BackendSupport::default()
        }
    };
    DeviceSupport {
        metal: support(Backend::Metal),
        vulkan: support(Backend::Vulkan),
    }
}

/// Backends listed are compiled in but the host has no executable device.
fn compiled_without_device(compiled: &[Backend]) -> DeviceSupport {
    let support = |backend: Backend| BackendSupport {
        compiled: compiled.contains(&backend),
        present: false,
        exec_failed: false,
        info: None,
    };
    DeviceSupport {
        metal: support(Backend::Metal),
        vulkan: support(Backend::Vulkan),
    }
}

fn want(metal: bool, vulkan: bool) -> Accelerators {
    Accelerators {
        metal,
        vulkan,
        ..Accelerators::default()
    }
}

#[test]
fn t_pol_1_cpu_policy_with_absent_device_falls_back_with_a_reason() {
    let decision = decide(
        &want(true, false),
        compiled_without_device(&[Backend::Metal]),
        FallbackPolicy::Cpu,
    )
    .expect("cpu policy never refuses");
    assert_eq!((decision.requested, decision.selected), ("metal", "cpu"));
    assert_eq!(decision.fallback_reason, Some("device_unavailable"));
    assert_eq!(decision.device_name_class, "cpu");
}

#[test]
fn t_pol_2_fail_policy_with_absent_device_refuses() {
    let refused = decide(
        &want(true, false),
        compiled_without_device(&[Backend::Metal]),
        FallbackPolicy::Fail,
    );
    assert_eq!(
        refused,
        Err(Refusal {
            requested: "metal",
            reason: "device_unavailable"
        })
    );
}

#[test]
fn t_pol_3_fail_policy_with_present_device_selects_it_with_identity() {
    let decision = decide(
        &want(true, false),
        probe_with(&[Backend::Metal]),
        FallbackPolicy::Fail,
    )
    .expect("device present");
    assert_eq!(decision.selected, "metal");
    assert_eq!(decision.fallback_reason, None);
    assert_eq!(decision.device_name_class, "apple_silicon");
    assert_eq!(decision.memory_total_mib, Some(32_768));
    assert_eq!(decision.driver_class, "libtorch_mps");
    assert_eq!(decision.precision, "fp32");
    assert_eq!(decision.fallback_policy, FallbackPolicy::Fail);
}

#[test]
fn t_pol_4_uncompiled_accelerator_with_fail_policy_refuses() {
    let refused = decide(
        &want(false, true),
        DeviceSupport::default(),
        FallbackPolicy::Fail,
    );
    assert_eq!(
        refused,
        Err(Refusal {
            requested: "vulkan",
            reason: "not_compiled"
        })
    );
}

#[test]
fn uncompiled_accelerator_with_cpu_policy_falls_back_as_not_compiled() {
    let decision = decide(
        &want(false, true),
        DeviceSupport::default(),
        FallbackPolicy::Cpu,
    )
    .expect("cpu policy never refuses");
    assert_eq!(decision.selected, "cpu");
    assert_eq!(decision.fallback_reason, Some("not_compiled"));
}

#[test]
fn fail_policy_refuses_when_only_a_later_choice_is_available() {
    let refused = decide(
        &want(true, true),
        probe_with(&[Backend::Vulkan]),
        FallbackPolicy::Fail,
    );
    assert_eq!(
        refused,
        Err(Refusal {
            requested: "metal",
            reason: "not_compiled"
        })
    );
}

#[test]
fn fail_policy_with_nothing_requested_runs_on_cpu() {
    let decision = decide(&want(false, false), probe_with(&[]), FallbackPolicy::Fail)
        .expect("nothing was requested");
    assert_eq!((decision.requested, decision.selected), ("cpu", "cpu"));
    assert_eq!(decision.fallback_reason, None);
}

#[test]
fn policy_parses_only_cpu_and_fail() {
    assert_eq!("cpu".parse(), Ok(FallbackPolicy::Cpu));
    assert_eq!("fail".parse(), Ok(FallbackPolicy::Fail));
    for other in ["warn", "", "CPU", "metal", "Fail"] {
        assert!(other.parse::<FallbackPolicy>().is_err(), "{other}");
    }
    assert_eq!(FallbackPolicy::default(), FallbackPolicy::Cpu);
}

#[test]
fn refusal_names_the_request_and_reason_without_paths() {
    let text = Refusal {
        requested: "metal",
        reason: "device_unavailable",
    }
    .to_string();
    assert!(text.contains("metal") && text.contains("device_unavailable"));
}

/// A device that was reported present but failed its one-op execution is a
/// distinct, diagnosable reason (ENG-RULE-005).
#[test]
fn a_device_that_fails_its_probe_op_is_reported_as_device_exec_failed() {
    let failed = BackendSupport {
        compiled: true,
        present: false,
        exec_failed: true,
        info: None,
    };
    let support = DeviceSupport {
        metal: failed,
        ..DeviceSupport::default()
    };
    let decision = decide(&want(true, false), support, FallbackPolicy::Cpu).expect("cpu");
    assert_eq!(decision.selected, "cpu");
    assert_eq!(decision.fallback_reason, Some("device_exec_failed"));
    let refused = decide(&want(true, false), support, FallbackPolicy::Fail);
    assert_eq!(
        refused,
        Err(Refusal {
            requested: "metal",
            reason: "device_exec_failed"
        })
    );
}
