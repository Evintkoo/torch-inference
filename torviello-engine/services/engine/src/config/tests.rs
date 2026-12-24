// Copyright (c) 2026 Torviello.
//! Unit tests for `config` (moved out of config.rs for the CQ-02 500-line bound; ticket 0048).

use super::{
    Accelerators, AccessControl, AuthMode, Config, FileConfig, InputLayout, env_allowlist,
    env_bool, env_parse, is_loopback_host, secure_url,
};

fn valid_config() -> Config {
    Config {
        host: "127.0.0.1".to_owned(),
        port: 8000,
        auth_enabled: true,
        auth_mode: AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: 1024,
        max_batch_size: 8,
        timeout_ms: 1000,
        retention_max_age_days: 7,
        max_queue_depth: 4,
        inference_permits: 4,
        inference_queue_wait_ms: 0,
        inference_prepare_slots: 0,
        inference_batch_max: 1,
        inference_batch_wait_us: 0,
        inference_batch_queue: 4,
        model_variant: crate::asset::variant::ModelVariant::Plain,
        inference_input_layout: crate::runtime::layout::InputLayout::Nchw,
        inference_intra_threads: 0,
        inference_adaptive_threads: false,
        freeze_at_load: false,
        digest_cache: true,
        inference_scaled_jpeg: false,
        model_registry: "registry.toml".to_owned(),
        database_url: "sqlite://data/engine.db".to_owned(),
        model_root: "torviello-engine/models".to_owned(),
        max_model_bytes: 1024,
        max_loaded_models: 2,
        download_concurrency: 2,
        download_timeout_ms: 1000,
        model_source_allowlist: vec!["models.example".to_owned()],
        max_frame_bytes: 1024,
        shutdown_timeout_ms: 1000,
        max_size_bytes: 1024,
        rate_limit_per_minute: 60,
        decompression_max_expansion_bytes: 1024,
        tls_min_version: "1.3".to_owned(),
        cors_allowed_origin: "https://console.example".to_owned(),
        accelerator_fallback: "cpu".to_owned(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    }
}

#[test]
fn rejects_empty_limits() {
    let config = Config {
        host: String::new(),
        port: 0,
        auth_enabled: true,
        auth_mode: super::AuthMode::Local,
        oidc_issuer: String::new(),
        oidc_audience: String::new(),
        oidc_jwks_url: String::new(),
        oidc_clock_skew_seconds: 60,
        max_body_bytes: 0,
        max_batch_size: 0,
        timeout_ms: 0,
        retention_max_age_days: 0,
        max_queue_depth: 0,
        inference_permits: 4,
        inference_queue_wait_ms: 0,
        inference_prepare_slots: 0,
        inference_batch_max: 1,
        inference_batch_wait_us: 0,
        inference_batch_queue: 4,
        model_variant: crate::asset::variant::ModelVariant::Plain,
        inference_input_layout: crate::runtime::layout::InputLayout::Nchw,
        inference_intra_threads: 0,
        inference_adaptive_threads: false,
        freeze_at_load: false,
        digest_cache: true,
        inference_scaled_jpeg: false,
        model_registry: String::new(),
        database_url: String::new(),
        model_root: String::new(),
        max_model_bytes: 0,
        max_loaded_models: 0,
        download_concurrency: 0,
        download_timeout_ms: 0,
        model_source_allowlist: Vec::new(),
        max_frame_bytes: 0,
        shutdown_timeout_ms: 0,
        max_size_bytes: 0,
        rate_limit_per_minute: 0,
        decompression_max_expansion_bytes: 0,
        tls_min_version: String::new(),
        cors_allowed_origin: String::new(),
        accelerator_fallback: String::new(),
        accelerators: Accelerators::default(),
        access_control: AccessControl::default(),
    };
    assert!(config.validate().is_err());
}

#[test]
fn valid_configuration_reports_bind_and_backend() {
    let config = valid_config();
    config.validate().expect("valid");
    assert_eq!(config.bind_address(), "127.0.0.1:8000");
    assert_eq!(config.selected_backend(), "cpu");
    let mut accelerated = valid_config();
    accelerated.accelerators.metal = true;
    assert_eq!(accelerated.selected_backend(), "metal");
}

#[test]
fn every_single_invalid_field_is_rejected() {
    type Mutation = Box<dyn Fn(&mut Config)>;
    let mutations: Vec<Mutation> = vec![
        Box::new(|c| c.host.clear()),
        Box::new(|c| c.max_body_bytes = 0),
        Box::new(|c| c.max_batch_size = 0),
        Box::new(|c| c.max_queue_depth = 0),
        Box::new(|c| c.inference_permits = 0),
        Box::new(|c| c.inference_permits = 1_025),
        Box::new(|c| c.inference_queue_wait_ms = 10_001),
        Box::new(|c| c.inference_prepare_slots = c.inference_permits * 4 + 1),
        Box::new(|c| c.inference_batch_max = 0), // F2
        Box::new(|c| c.inference_batch_max = 65),
        Box::new(|c| c.inference_batch_wait_us = 50_001),
        Box::new(|c| c.inference_batch_queue = 0),
        Box::new(|c| c.inference_batch_max = 2), // batching needs prepare slots
        Box::new(|c| c.inference_intra_threads = 1_025),
        Box::new(|c| c.inference_adaptive_threads = true), // needs a positive thread budget
        Box::new(|c| c.timeout_ms = 0),
        Box::new(|c| c.retention_max_age_days = 0),
        Box::new(|c| c.model_registry.clear()),
        Box::new(|c| c.database_url = "postgres://db".to_owned()),
        Box::new(|c| c.model_root.clear()),
        Box::new(|c| c.max_model_bytes = 0),
        Box::new(|c| c.download_concurrency = 0),
        Box::new(|c| c.download_timeout_ms = 0),
        Box::new(|c| c.model_source_allowlist.clear()),
        Box::new(|c| c.model_source_allowlist = vec![String::new()]),
        Box::new(|c| c.model_source_allowlist = vec!["host/path".to_owned()]),
        Box::new(|c| c.max_frame_bytes = 0),
        Box::new(|c| c.shutdown_timeout_ms = 0),
        Box::new(|c| c.max_size_bytes = 0),
        Box::new(|c| c.rate_limit_per_minute = 0),
        Box::new(|c| c.decompression_max_expansion_bytes = 0),
        Box::new(|c| c.tls_min_version = "1.2".to_owned()),
        Box::new(|c| c.cors_allowed_origin.clear()),
        Box::new(|c| c.accelerator_fallback = "vulkan".to_owned()),
        Box::new(|c| c.access_control.public_routes = vec!["health".to_owned()]),
        Box::new(|c| c.access_control.private_routes = vec!["private".to_owned()]),
    ];
    for mutate in mutations {
        let mut config = valid_config();
        mutate(&mut config);
        assert!(config.validate().is_err());
    }
}

#[test]
fn prepare_slots_are_accepted_up_to_four_per_permit() {
    let mut config = valid_config();
    config.inference_prepare_slots = config.inference_permits * 4;
    config.validate().expect("at the cap");
}

#[test]
fn batching_is_accepted_with_prepare_slots_and_refused_without() {
    let mut config = valid_config();
    config.inference_prepare_slots = 1;
    config.inference_batch_max = 64;
    config.inference_batch_wait_us = 50_000;
    config.validate().expect("at the caps");
    config.inference_prepare_slots = 0;
    assert!(config.validate().is_err());
}

#[test]
fn oidc_and_local_modes_enforce_their_boundaries() {
    let mut config = valid_config();
    config.auth_mode = AuthMode::Oidc;
    assert!(config.validate().is_err());

    config.oidc_issuer = "https://issuer.example".to_owned();
    config.oidc_audience = "engine".to_owned();
    config.oidc_jwks_url = "https://issuer.example/jwks".to_owned();
    config.validate().expect("oidc valid");
    config.oidc_clock_skew_seconds = 301;
    assert!(config.validate().is_err());
    config.oidc_clock_skew_seconds = 300;
    config.validate().expect("max skew");

    let mut local = valid_config();
    local.oidc_issuer = "https://issuer.example".to_owned();
    assert!(local.validate().is_err());
    local.oidc_issuer.clear();
    local.oidc_audience = "engine".to_owned();
    assert!(local.validate().is_err());
    local.oidc_audience.clear();
    local.oidc_jwks_url = "https://issuer.example/jwks".to_owned();
    assert!(local.validate().is_err());
    local.oidc_jwks_url.clear();
    local.host = "0.0.0.0".to_owned();
    assert!(local.validate().is_err());
    local.host = "localhost".to_owned();
    local.validate().expect("loopback name");
    local.host = "::1".to_owned();
    local.validate().expect("ipv6 loopback");
    local.host = "[::1]".to_owned();
    local.validate().expect("bracketed loopback");
}

#[test]
fn unsupported_accelerators_fail_only_when_enabled() {
    let mut config = valid_config();
    config.accelerators.cuda = true;
    assert!(matches!(
        config.validate(),
        Err(super::AppError::BackendUnavailable)
    ));
    // No provider exists for these, so the fallback policy cannot rescue them.
    config.accelerator_fallback = "cpu".to_owned();
    for enable in [
        |c: &mut Config| c.accelerators.rocm = true,
        |c: &mut Config| c.accelerators.directml = true,
    ] {
        let mut other = valid_config();
        enable(&mut other);
        assert!(matches!(
            other.validate(),
            Err(super::AppError::BackendUnavailable)
        ));
    }
}

/// The planner and the config agree (ticket 0003): validation no longer
/// rejects Metal or Vulkan requests this build cannot drive. The planner owns
/// that decision, so `cpu` falls back with a reason and `fail` refuses with
/// `accelerator_refused` (see `tests/unit/device_policy.rs` and
/// `tests/integration/test_accelerator_startup.rs`).
#[test]
fn metal_and_vulkan_requests_are_left_to_the_planner() {
    for policy in ["cpu", "fail"] {
        let mut config = valid_config();
        config.accelerator_fallback = policy.to_owned();
        config.accelerators.metal = true;
        config.accelerators.vulkan = true;
        config.validate().expect(policy);
    }
}

#[test]
fn fallback_policy_accepts_cpu_and_fail_only() {
    for accepted in ["cpu", "fail"] {
        let mut config = valid_config();
        config.accelerator_fallback = accepted.to_owned();
        config.validate().expect(accepted);
    }
    for rejected in ["warn", "", "CPU", "metal", "vulkan"] {
        let mut config = valid_config();
        config.accelerator_fallback = rejected.to_owned();
        assert!(
            matches!(config.validate(), Err(super::AppError::InvalidInput)),
            "{rejected}"
        );
    }
    let mut bad = valid_config();
    bad.accelerator_fallback = "warn".to_owned();
    assert_eq!(
        bad.fallback_policy(),
        crate::runtime::device::FallbackPolicy::Fail,
        "an unvalidated bad value must fail closed"
    );
}

#[test]
fn secure_urls_reject_spoofing_and_insecure_schemes() {
    for valid in [
        "https://issuer.example",
        "https://issuer.example/path",
        "http://127.0.0.1:8080/jwks",
        "http://localhost/jwks",
        "http://[::1]/jwks",
    ] {
        assert!(secure_url(valid), "{valid}");
    }
    for invalid in [
        "https://user:pass@issuer.example",
        "https://issuer.example/#fragment",
        "mailto:issuer@example",
        "http://issuer.example/jwks",
        "https://",
        "not a url",
    ] {
        assert!(!secure_url(invalid), "{invalid}");
    }
    for loopback in ["localhost", "127.0.0.1", "::1", "[::1]"] {
        assert!(is_loopback_host(loopback));
    }
    assert!(!is_loopback_host("0.0.0.0"));
}

#[test]
fn assembly_defaults_and_disabled_auth_are_checked() {
    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert_eq!(config.host, "127.0.0.1");
    assert_eq!(config.port, 8000);
    assert_eq!(config.max_body_bytes, 1_048_576);
    assert_eq!(config.max_batch_size, 8);
    assert_eq!(config.max_queue_depth, 32);
    assert_eq!(
        config.inference_permits,
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    );
    assert_eq!(
        config.inference_queue_wait_ms, 0,
        "the wait is off unless asked for"
    );
    assert_eq!(
        config.inference_prepare_slots, 0,
        "the prepare stage is off unless asked for"
    );
    assert_eq!(
        (config.inference_batch_max, config.inference_batch_wait_us),
        (1, 0),
        "batching is off unless asked for"
    );
    assert_eq!(
        config.inference_batch_queue, config.inference_permits,
        "the queue defaults to batch_max x permits"
    );
    assert_eq!(config.inference_intra_threads, 0);
    assert!(
        !config.inference_adaptive_threads,
        "adaptive threads are off unless asked for"
    );
    assert_eq!(config.timeout_ms, 30_000);
    assert_eq!(config.retention_max_age_days, 7);
    assert_eq!(
        config.model_registry,
        "torviello-engine/config/model-registry.toml"
    );
    assert_eq!(config.database_url, "sqlite://data/engine.db");
    assert_eq!(config.model_root, "torviello-engine/models");
    assert_eq!(config.max_model_bytes, 1_073_741_824);
    assert_eq!(config.max_loaded_models, 2);
    assert_eq!(config.download_concurrency, 2);
    assert_eq!(config.download_timeout_ms, 300_000);
    assert_eq!(config.model_source_allowlist.len(), 4);
    assert_eq!(config.max_frame_bytes, 262_144);
    assert_eq!(config.shutdown_timeout_ms, 15_000);
    assert_eq!(config.max_size_bytes, 104_857_600);
    assert_eq!(config.rate_limit_per_minute, 120);
    assert_eq!(config.decompression_max_expansion_bytes, 4_194_304);
    assert_eq!(config.tls_min_version, "1.3");
    assert_eq!(
        config.cors_allowed_origin,
        "https://console.torviello.local"
    );
    assert_eq!(config.accelerator_fallback, "cpu");
    config.validate().expect("defaults valid");

    assert!(
        Config::assemble(FileConfig {
            require_auth: Some(false),
            ..FileConfig::default()
        })
        .is_err()
    );
    assert!(
        Config::assemble(FileConfig {
            auth_enabled: Some(false),
            ..FileConfig::default()
        })
        .is_err()
    );
}

#[test]
fn reload_watch_and_sighup_paths_are_callable() {
    let _ = super::reload_config();
    let _ = super::watch_config();
    super::install_sighup_handler().expect("handler");
}

#[test]
fn environment_helpers_reject_invalid_absent_values() {
    assert_eq!(env_bool("TORVIELLO_TEST_ABSENT").expect("absent"), None);
    assert_eq!(
        env_parse::<u16>("TORVIELLO_TEST_ABSENT").expect("absent"),
        None
    );
    assert_eq!(
        env_allowlist("TORVIELLO_TEST_ABSENT").expect("absent"),
        None
    );
}

#[test]
fn environment_value_parsers_accept_and_reject_present_values() {
    // The parsers are split from the env readers so present-value behavior is
    // testable without mutating process state: set_var is not callable from
    // safe code in edition 2024 and the workspace forbids unsafety.
    assert_eq!(
        super::envvars::parse_bool("true").expect("true"),
        Some(true)
    );
    assert_eq!(
        super::envvars::parse_bool("false").expect("false"),
        Some(false)
    );
    assert!(super::envvars::parse_bool("yes").is_err());

    assert_eq!(
        super::envvars::parse_value::<u16>("8443").expect("port"),
        8443
    );
    assert!(super::envvars::parse_value::<u16>("not-a-port").is_err());

    assert_eq!(
        super::envvars::parse_allowlist("a.example, b.example ,,c.example").expect("allowlist"),
        Some(vec![
            "a.example".to_owned(),
            "b.example".to_owned(),
            "c.example".to_owned()
        ])
    );
    assert!(super::envvars::parse_allowlist(" , ").is_err());
}

#[test]
fn model_variant_and_input_layout_default_off() {
    use crate::asset::variant::ModelVariant;
    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert_eq!(config.model_variant, ModelVariant::Plain);
    assert_eq!(config.inference_input_layout, InputLayout::Nchw);
}

#[test]
fn freeze_at_load_defaults_off_and_needs_the_shim_feature() {
    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert!(!config.freeze_at_load);
    let mut asked = config;
    asked.freeze_at_load = true;
    assert_eq!(asked.validate().is_ok(), cfg!(feature = "freeze-shim"));
}

#[test]
fn scaled_jpeg_defaults_off_and_needs_its_feature() {
    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert!(!config.inference_scaled_jpeg);
    let mut asked = config;
    asked.inference_scaled_jpeg = true;
    assert_eq!(asked.validate().is_ok(), cfg!(feature = "turbojpeg"));
}

#[test]
fn digest_cache_defaults_on_and_the_file_can_turn_it_off() {
    // T-DCACHE-05 (FR-4): `TORCH_DIGEST_CACHE` / `digest_cache` = false re-hashes every load.
    assert!(
        Config::assemble(FileConfig::default())
            .expect("defaults")
            .digest_cache
    );
    let file = FileConfig {
        digest_cache: Some(false),
        ..FileConfig::default()
    };
    assert!(!Config::assemble(file).expect("off").digest_cache);
}

#[test]
fn model_variant_parses_its_four_names_only() {
    use crate::asset::variant::ModelVariant;
    for (name, variant) in [
        ("plain", ModelVariant::Plain),
        ("frozen", ModelVariant::Frozen),
        ("channels_last", ModelVariant::ChannelsLast),
        ("fused", ModelVariant::Fused),
    ] {
        assert_eq!(name.parse(), Ok(variant));
        assert_eq!(variant.as_str(), name);
    }
    for bad in ["", "Plain", "turbo", "frozen ", "channels-last"] {
        assert!(bad.parse::<ModelVariant>().is_err(), "{bad:?}");
    }
    assert!(
        env_parse::<ModelVariant>("TORCH_NO_SUCH_VARIABLE")
            .expect("absent")
            .is_none()
    );
}

#[test]
fn input_layout_parses_its_two_names_only() {
    assert_eq!("nchw".parse(), Ok(InputLayout::Nchw));
    assert_eq!("channels_last".parse(), Ok(InputLayout::ChannelsLast));
    for bad in ["", "nhwc", "NCHW", "channels-last"] {
        assert!(bad.parse::<InputLayout>().is_err(), "{bad:?}");
    }
}
