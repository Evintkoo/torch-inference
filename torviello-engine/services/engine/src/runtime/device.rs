// Copyright (c) 2026 Torviello.
//! Pure accelerator planner. It decides from configuration and a capability
//! snapshot; the probe that fills the snapshot lives next to the adapter.
use serde::Serialize;

use super::probe::ProbeInfo;
use crate::config::Accelerators;

/// What the binary was built with and what the host exposes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BackendSupport {
    pub compiled: bool,
    /// True only when a one-op tensor executed on the device.
    pub present: bool,
    /// Identity of the executed device; `None` unless `present`.
    pub info: Option<ProbeInfo>,
}

/// Support for each accelerator the engine can drive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeviceSupport {
    pub metal: BackendSupport,
    pub vulkan: BackendSupport,
}

/// Outcome of device selection, shared by the loader and `GET /health/ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceDecision {
    pub requested: &'static str,
    pub selected: &'static str,
    pub compiled: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<&'static str>,
}

/// Reason codes for `fallback_reason`.
pub const REASON_NOT_COMPILED: &str = "not_compiled";
pub const REASON_DEVICE_UNAVAILABLE: &str = "device_unavailable";

#[must_use]
pub fn decide(accelerators: &Accelerators, support: DeviceSupport) -> DeviceDecision {
    let mut compiled = vec!["cpu"];
    if support.metal.compiled {
        compiled.push("metal");
    }
    if support.vulkan.compiled {
        compiled.push("vulkan");
    }
    let wanted: Vec<(&'static str, BackendSupport)> = [
        ("metal", accelerators.metal, support.metal),
        ("vulkan", accelerators.vulkan, support.vulkan),
    ]
    .into_iter()
    .filter(|(_, enabled, _)| *enabled)
    .map(|(name, _, backend)| (name, backend))
    .collect();
    let Some(&(requested, ..)) = wanted.first() else {
        return DeviceDecision {
            requested: "cpu",
            selected: "cpu",
            compiled,
            fallback_reason: None,
        };
    };
    if let Some(&(selected, ..)) = wanted
        .iter()
        .find(|(_, backend)| backend.compiled && backend.present)
    {
        let fallback_reason = (selected != requested).then(|| reason(wanted[0]));
        return DeviceDecision {
            requested,
            selected,
            compiled,
            fallback_reason,
        };
    }
    DeviceDecision {
        requested,
        selected: "cpu",
        compiled,
        fallback_reason: Some(reason(wanted[0])),
    }
}

fn reason((_, backend): (&'static str, BackendSupport)) -> &'static str {
    if backend.compiled {
        REASON_DEVICE_UNAVAILABLE
    } else {
        REASON_NOT_COMPILED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            info: None,
        };
        DeviceSupport {
            metal: backend(metal),
            vulkan: backend(vulkan),
        }
    }

    #[test]
    fn nothing_requested_selects_cpu_without_a_reason() {
        let decision = decide(&acc(false, false), support((true, true), (true, true)));
        assert_eq!(decision.requested, "cpu");
        assert_eq!(decision.selected, "cpu");
        assert_eq!(decision.fallback_reason, None);
        assert_eq!(decision.compiled, vec!["cpu", "metal", "vulkan"]);
    }

    #[test]
    fn requested_accelerator_present_is_selected() {
        let decision = decide(&acc(true, false), support((true, true), (false, false)));
        assert_eq!((decision.requested, decision.selected), ("metal", "metal"));
        assert_eq!(decision.fallback_reason, None);
        assert_eq!(decision.compiled, vec!["cpu", "metal"]);
    }

    #[test]
    fn feature_absent_falls_back_with_not_compiled() {
        let decision = decide(&acc(true, false), DeviceSupport::default());
        assert_eq!((decision.requested, decision.selected), ("metal", "cpu"));
        assert_eq!(decision.fallback_reason, Some("not_compiled"));
        assert_eq!(decision.compiled, vec!["cpu"]);
    }

    #[test]
    fn device_missing_falls_back_with_device_unavailable() {
        let decision = decide(&acc(false, true), support((false, false), (true, false)));
        assert_eq!((decision.requested, decision.selected), ("vulkan", "cpu"));
        assert_eq!(decision.fallback_reason, Some("device_unavailable"));
    }

    #[test]
    fn second_choice_is_used_and_the_first_miss_is_explained() {
        let decision = decide(&acc(true, true), support((true, false), (true, true)));
        assert_eq!((decision.requested, decision.selected), ("metal", "vulkan"));
        assert_eq!(decision.fallback_reason, Some("device_unavailable"));
    }

    #[test]
    fn serializes_without_a_reason_when_none() {
        let value = serde_json::to_value(decide(&acc(false, false), DeviceSupport::default()))
            .expect("json");
        assert!(value.get("fallback_reason").is_none());
        assert_eq!(value["selected"], "cpu");
    }
}
