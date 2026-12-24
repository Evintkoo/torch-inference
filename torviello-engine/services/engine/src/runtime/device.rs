// Copyright (c) 2026 Torviello.
//! Pure accelerator planner. It decides from configuration, a capability
//! snapshot and the fallback policy; the probe that fills the snapshot lives
//! next to the adapter (ticket 0003, FR1, FR3).
use std::fmt;
use std::str::FromStr;

use serde::Serialize;

use super::probe::ProbeInfo;
use crate::config::Accelerators;

/// What the binary was built with and what the host exposes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BackendSupport {
    pub compiled: bool,
    /// True only when a one-op tensor executed on the device.
    pub present: bool,
    /// The device was reported present but the one-op probe did not execute.
    pub exec_failed: bool,
    /// Identity of the executed device; `None` unless `present`.
    pub info: Option<ProbeInfo>,
}

/// Support for each accelerator the engine can drive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceSupport {
    pub metal: BackendSupport,
    pub vulkan: BackendSupport,
    pub coreml: BackendSupport,
}

/// What to do when a requested accelerator cannot be used (PERF-04.04).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FallbackPolicy {
    /// Run on the CPU and say why.
    #[default]
    Cpu,
    /// Refuse to start.
    Fail,
}

impl FallbackPolicy {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Fail => "fail",
        }
    }
}

impl FromStr for FallbackPolicy {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "cpu" => Ok(Self::Cpu),
            "fail" => Ok(Self::Fail),
            _ => Err(()),
        }
    }
}

/// Startup refusal under `fallback = fail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refusal {
    pub requested: &'static str,
    pub reason: &'static str,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "accelerator {} refused ({}) and accelerator_fallback is fail",
            self.requested, self.reason
        )
    }
}

impl std::error::Error for Refusal {}

/// Outcome of device selection, shared by the loader and `GET /health/ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceDecision {
    pub requested: &'static str,
    pub selected: &'static str,
    pub compiled: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<&'static str>,
    pub fallback_policy: FallbackPolicy,
    pub device_name_class: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_total_mib: Option<u64>,
    pub driver_class: &'static str,
    pub precision: &'static str,
}

/// Reason codes for `fallback_reason`.
pub const REASON_NOT_COMPILED: &str = "not_compiled";
pub const REASON_DEVICE_UNAVAILABLE: &str = "device_unavailable";
pub const REASON_DEVICE_EXEC_FAILED: &str = "device_exec_failed";

/// Identity of the CPU device, used when nothing else is selected.
const CPU_NAME_CLASS: &str = "cpu";
const CPU_DRIVER_CLASS: &str = "none";
const PRECISION: &str = "fp32";

/// Choose a device. Under `FallbackPolicy::Fail` any request that cannot be
/// met is a [`Refusal`], never a silent CPU run.
pub fn decide(
    accelerators: &Accelerators,
    support: DeviceSupport,
    policy: FallbackPolicy,
) -> Result<DeviceDecision, Refusal> {
    let mut compiled = vec!["cpu"];
    if support.metal.compiled {
        compiled.push("metal");
    }
    if support.vulkan.compiled {
        compiled.push("vulkan");
    }
    if support.coreml.compiled {
        compiled.push("coreml");
    }
    let wanted: Vec<(&'static str, BackendSupport)> = [
        ("metal", accelerators.metal, support.metal),
        ("vulkan", accelerators.vulkan, support.vulkan),
        ("coreml", accelerators.coreml, support.coreml),
    ]
    .into_iter()
    .filter(|(_, enabled, _)| *enabled)
    .map(|(name, _, backend)| (name, backend))
    .collect();
    let cpu = |requested, fallback_reason| DeviceDecision {
        requested,
        selected: "cpu",
        compiled: compiled.clone(),
        fallback_reason,
        fallback_policy: policy,
        device_name_class: CPU_NAME_CLASS,
        memory_total_mib: None,
        driver_class: CPU_DRIVER_CLASS,
        precision: PRECISION,
    };
    let Some(&(requested, ..)) = wanted.first() else {
        return Ok(cpu("cpu", None));
    };
    let first_miss = reason(wanted[0]);
    let found = wanted
        .iter()
        .find(|(_, backend)| backend.compiled && backend.present);
    if policy == FallbackPolicy::Fail && found.is_none_or(|(name, _)| *name != requested) {
        return Err(Refusal {
            requested,
            reason: first_miss,
        });
    }
    let Some(&(selected, backend)) = found else {
        return Ok(cpu(requested, Some(first_miss)));
    };
    let info = backend.info;
    Ok(DeviceDecision {
        requested,
        selected,
        compiled,
        fallback_reason: (selected != requested).then_some(first_miss),
        fallback_policy: policy,
        device_name_class: info.map_or("unknown", |info| info.device_name_class),
        memory_total_mib: info.and_then(|info| info.memory_total_mib),
        driver_class: info.map_or("unknown", |info| info.driver_class),
        precision: info.map_or(PRECISION, |info| info.precision),
    })
}

fn reason((_, backend): (&'static str, BackendSupport)) -> &'static str {
    if backend.compiled && backend.exec_failed {
        REASON_DEVICE_EXEC_FAILED
    } else if backend.compiled {
        REASON_DEVICE_UNAVAILABLE
    } else {
        REASON_NOT_COMPILED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(accelerators: &Accelerators, support: &DeviceSupport) -> DeviceDecision {
        decide(accelerators, *support, FallbackPolicy::Cpu).expect("the cpu policy never refuses")
    }

    fn acc(metal: bool, vulkan: bool) -> Accelerators {
        Accelerators {
            metal,
            vulkan,
            ..Accelerators::default()
        }
    }

    fn support(metal: (bool, bool), vulkan: (bool, bool)) -> DeviceSupport {
        let backend = |(compiled, present): (bool, bool)| BackendSupport {
            compiled,
            present,
            exec_failed: false,
            info: None,
        };
        DeviceSupport {
            metal: backend(metal),
            vulkan: backend(vulkan),
            ..DeviceSupport::default()
        }
    }

    #[test]
    fn nothing_requested_selects_cpu_without_a_reason() {
        let decision = plan(&acc(false, false), &support((true, true), (true, true)));
        assert_eq!(decision.requested, "cpu");
        assert_eq!(decision.selected, "cpu");
        assert_eq!(decision.fallback_reason, None);
        assert_eq!(decision.compiled, vec!["cpu", "metal", "vulkan"]);
    }

    #[test]
    fn requested_accelerator_present_is_selected() {
        let decision = plan(&acc(true, false), &support((true, true), (false, false)));
        assert_eq!((decision.requested, decision.selected), ("metal", "metal"));
        assert_eq!(decision.fallback_reason, None);
        assert_eq!(decision.compiled, vec!["cpu", "metal"]);
    }

    #[test]
    fn feature_absent_falls_back_with_not_compiled() {
        let decision = plan(&acc(true, false), &DeviceSupport::default());
        assert_eq!((decision.requested, decision.selected), ("metal", "cpu"));
        assert_eq!(decision.fallback_reason, Some("not_compiled"));
        assert_eq!(decision.compiled, vec!["cpu"]);
    }

    #[test]
    fn device_missing_falls_back_with_device_unavailable() {
        let decision = plan(&acc(false, true), &support((false, false), (true, false)));
        assert_eq!((decision.requested, decision.selected), ("vulkan", "cpu"));
        assert_eq!(decision.fallback_reason, Some("device_unavailable"));
    }

    #[test]
    fn second_choice_is_used_and_the_first_miss_is_explained() {
        let decision = plan(&acc(true, true), &support((true, false), (true, true)));
        assert_eq!((decision.requested, decision.selected), ("metal", "vulkan"));
        assert_eq!(decision.fallback_reason, Some("device_unavailable"));
    }

    #[test]
    fn serializes_without_a_reason_when_none() {
        let value = serde_json::to_value(plan(&acc(false, false), &DeviceSupport::default()))
            .expect("json");
        assert!(value.get("fallback_reason").is_none());
        assert_eq!(value["selected"], "cpu");
    }
}
