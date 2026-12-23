// Copyright (c) 2026 Torviello.
//! Startup device planning and its log events (ticket 0003): the planner is
//! pure, this module probes the host once and reports the outcome once.
use super::device::{self, DeviceDecision};
use super::probe;
use crate::config::Config;

/// Probe the host and choose the device under the configured fallback policy.
/// Pure of logging so startup can pre-check it before any state is built.
///
/// # Errors
/// A [`device::Refusal`] when the policy is `fail` and the request cannot be met.
pub fn plan_device(config: &Config) -> Result<DeviceDecision, device::Refusal> {
    device::decide(
        &config.accelerators,
        probe::probe(config.accelerators.coreml),
        config.fallback_policy(),
    )
}

/// Log the refusal that aborts startup. Fields are codes, never paths or raw errors.
pub fn log_refusal(refusal: device::Refusal) {
    tracing::error!(
        event = "accelerator_refused",
        requested = refusal.requested,
        reason_code = refusal.reason,
        "Requested accelerator unavailable and accelerator_fallback is fail; refusing to start"
    );
}

pub(super) fn log_decision(decision: &DeviceDecision) {
    if decision.selected != "cpu" {
        tracing::info!(
            event = "accelerator_probe",
            backend = decision.selected,
            device_class = decision.device_name_class,
            driver_ver_class = decision.driver_class,
            "accelerator executed the probe op"
        );
    }
    tracing::info!(
        event = "accelerator_selected",
        requested = decision.requested,
        selected = decision.selected,
        compiled = decision.compiled.join(","),
        "Device selected"
    );
    if let Some(reason_code) = decision.fallback_reason {
        tracing::warn!(
            event = "accelerator_fallback",
            requested = decision.requested,
            selected = decision.selected,
            reason_code,
            "Requested accelerator unavailable; using the fallback device"
        );
    }
}
