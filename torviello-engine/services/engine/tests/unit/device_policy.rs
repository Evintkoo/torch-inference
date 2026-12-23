// Copyright (c) 2026 Torviello.
//! T-POL-1..4: accelerator fallback policy (ticket 0003, FR1, FR3, PERF-04.04).
//! `probe_with` builds a real `DeviceSupport` value; nothing is mocked.

#[path = "../support/engine_config.rs"]
mod engine_config;
#[path = "../support/ref_model.rs"]
mod ref_model;
#[path = "../support/rt_log.rs"]
mod rt_log;

use std::sync::Arc;
use std::time::Duration;

use torviello_engine::AppError;
use torviello_engine::api::classify::Prepared;
use torviello_engine::asset::AssetStore;
use torviello_engine::asset::variant::ModelVariant;
use torviello_engine::config::Accelerators;
use torviello_engine::model::ModelRegistry;
use torviello_engine::runtime::ModelManager;
use torviello_engine::runtime::batch::Batcher;
use torviello_engine::runtime::device::{
    BackendSupport, DeviceSupport, FallbackPolicy, Refusal, decide,
};
use torviello_engine::runtime::pool::InferencePool;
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
        coreml: support(Backend::Coreml),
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
        coreml: support(Backend::Coreml),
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
fn coreml_is_selected_when_present_and_refused_or_explained_when_not() {
    let want = Accelerators {
        coreml: true,
        ..Accelerators::default()
    };
    let chosen = decide(&want, probe_with(&[Backend::Coreml]), FallbackPolicy::Fail);
    assert_eq!(chosen.expect("present").selected, "coreml");
    let missing = decide(&want, DeviceSupport::default(), FallbackPolicy::Cpu).expect("cpu");
    assert_eq!((missing.requested, missing.selected), ("coreml", "cpu"));
    assert_eq!(missing.fallback_reason, Some("not_compiled"));
    assert_eq!(
        decide(&want, DeviceSupport::default(), FallbackPolicy::Fail),
        Err(Refusal {
            requested: "coreml",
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

/// The policy's wire name round-trips through its parser and its serde form.
#[test]
fn fallback_policy_names_round_trip() {
    for (policy, name) in [(FallbackPolicy::Cpu, "cpu"), (FallbackPolicy::Fail, "fail")] {
        assert_eq!(policy.as_str(), name);
        assert_eq!(name.parse::<FallbackPolicy>(), Ok(policy));
        assert_eq!(
            serde_json::to_string(&policy).expect("json"),
            format!("\"{name}\"")
        );
    }
    assert!("cuda".parse::<FallbackPolicy>().is_err());
}

// The tests below run in a process with no tracing subscriber, so `tracing`
// hands every event to the `log` fallback installed by `rt_log`: that path
// builds each event's field values a second time, and these tests read them back.

fn manager(config: &torviello_engine::config::Config) -> Result<ModelManager, AppError> {
    let root = std::env::temp_dir().join(format!("torviello-rt-log-{}", uuid::Uuid::new_v4()));
    let assets = Arc::new(AssetStore::new(&root, 1024).expect("store"));
    ModelManager::new(config, assets, Arc::new(ModelRegistry::default()))
}

#[test]
fn the_device_decision_and_its_fallback_reach_the_log() {
    rt_log::install();
    let mut config = engine_config::config();
    config.accelerators.vulkan = true;
    let manager = manager(&config).expect("cpu fallback starts");
    let compiled = manager.device_decision().compiled.join(",");
    assert!(
        rt_log::lines("Device selected")
            .iter()
            .any(|line| line.contains(&format!("compiled=\"{compiled}\""))),
        "{compiled}"
    );
    let reason = manager.device_decision().fallback_reason.expect("reason");
    assert!(
        rt_log::lines("Requested accelerator unavailable")
            .iter()
            .any(|line| line.contains(&format!("reason_code=\"{reason}\"")))
    );
}

#[cfg(all(feature = "metal", target_os = "macos"))]
#[test]
fn a_selected_accelerator_logs_its_probe_classes() {
    rt_log::install();
    let mut config = engine_config::config();
    config.accelerators.metal = true;
    let manager = manager(&config).expect("metal starts on this host");
    let class = manager.device_decision().device_name_class;
    assert!(
        rt_log::lines("accelerator executed the probe op")
            .iter()
            .any(|line| line.contains(&format!("device_class=\"{class}\"")))
    );
}

#[test]
fn a_shed_a_wait_that_expires_and_a_run_log_their_numbers() {
    rt_log::install();
    let pool = InferencePool::with_wait(1, Duration::from_millis(30), 1).expect("pool");
    let held = pool.admit("rt-shed").expect("admit");
    assert!(pool.admit("rt-shed").is_err());
    assert!(
        rt_log::lines("inference shed")
            .iter()
            .any(|line| line.contains("route=\"rt-shed\"") && line.contains("queue_depth=1"))
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    // The log is rate limited per pool, so the wait gets a pool of its own.
    let waiting = InferencePool::with_wait(1, Duration::from_millis(30), 1).expect("pool");
    let _busy = waiting.admit("rt-busy").expect("admit");
    assert!(runtime.block_on(waiting.admit_wait("rt-wait")).is_err());
    assert!(
        rt_log::lines("inference wait expired")
            .iter()
            .any(|line| line.contains("route=\"rt-wait\"") && line.contains("waited_ms="))
    );
    drop(held);
    let ran = runtime.block_on(pool.run("rt-run", || Ok(5_u8)));
    assert_eq!(ran.expect("run"), 5);
    assert!(rt_log::lines("inference finished").iter().any(
        |line| line.contains("route=\"rt-run\"")
            && line.contains("wait_us=")
            && line.contains("run_us=")
    ));
}

#[tokio::test]
async fn a_batch_logs_its_size_and_why_it_ran() {
    rt_log::install();
    let state = ref_model::state_with_model(engine_config::config()).await;
    let pool = Arc::new(InferencePool::new(2).expect("pool"));
    for (max, reason) in [(1, "full"), (4, "timeout")] {
        let batcher = Batcher::new(max, Duration::ZERO, 4)
            .expect("batcher")
            .with_pool(Arc::clone(&pool));
        let guard = state.models.acquire(ref_model::MODEL_ID).expect("guard");
        let prepared = Prepared {
            data: vec![1.0, 2.0],
            shape: [1, 1, 1, 2],
            rows: 1,
        };
        let ranked = batcher.submit(guard, prepared, 1).await.expect("submit");
        assert_eq!(ranked[0].predictions[0].label, "beta");
        assert!(
            rt_log::lines("batch formed")
                .iter()
                .any(|line| line.contains(&format!("reason=\"{reason}\""))
                    && line.contains("size=1")),
            "{reason}"
        );
    }
}

#[tokio::test]
async fn a_requested_variant_that_is_served_logs_the_digest_prefix() {
    rt_log::install();
    let mut config = engine_config::config();
    config.model_variant = ModelVariant::Frozen;
    let state = ref_model::state_with_model(config).await;
    let digest = state
        .assets
        .manifest(ref_model::MODEL_ID)
        .expect("manifest")
        .digest;
    let prefix = &digest["sha256:".len()..][..12];
    assert!(
        rt_log::lines("asset variant selected")
            .iter()
            .any(|line| line.contains(&format!("digest=\"{prefix}\""))
                && line.contains("requested=\"frozen\"")),
        "{prefix}"
    );
}
