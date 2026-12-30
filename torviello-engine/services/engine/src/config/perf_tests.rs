// Copyright (c) 2026 Torviello.
//! Characterization of the performance keys: names, file parsing and defaults.
use crate::config::envvars::default_permits;
use crate::config::{Config, FileConfig};

#[test]
fn perf_keys_parse_exactly_as_before() {
    let file: FileConfig = toml::from_str(
        "inference_permits = 3\n\
         inference_queue_wait_ms = 40\n\
         inference_prepare_slots = 5\n\
         inference_batch_max = 6\n\
         inference_batch_wait_us = 700\n\
         inference_batch_queue = 80\n\
         inference_intra_threads = 9\n\
         inference_adaptive_threads = true\n\
         inference_onnx_sessions = 3\n",
    )
    .expect("every performance key is a known file key");
    let config = Config::assemble(file).expect("file values");
    assert_eq!(config.inference_permits, 3);
    assert_eq!(config.inference_queue_wait_ms, 40);
    assert_eq!(config.inference_prepare_slots, 5);
    assert_eq!(config.inference_batch_max, 6);
    assert_eq!(config.inference_batch_wait_us, 700);
    assert_eq!(config.inference_batch_queue, 80);
    assert_eq!(config.inference_intra_threads, 9);
    assert!(config.inference_adaptive_threads);
    assert_eq!(config.inference_onnx_sessions, 3);

    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert_eq!(config.inference_permits, default_permits());
    assert_eq!(config.inference_queue_wait_ms, 0);
    assert_eq!(config.inference_prepare_slots, 0);
    assert_eq!(config.inference_batch_max, 1);
    assert_eq!(config.inference_batch_wait_us, 0);
    assert_eq!(
        config.inference_batch_queue,
        config.inference_batch_max * config.inference_permits
    );
    assert_eq!(config.inference_intra_threads, 0);
    assert!(!config.inference_adaptive_threads);
    assert_eq!(config.inference_onnx_sessions, 0);

    let file: FileConfig =
        toml::from_str("inference_permits = 2\ninference_batch_max = 8\n").expect("two keys");
    let config = Config::assemble(file).expect("derived queue");
    assert_eq!(config.inference_batch_queue, 16, "max * permits");
}

#[test]
fn scaled_jpeg_defaults_off_and_needs_its_feature() {
    let config = Config::assemble(FileConfig::default()).expect("defaults");
    assert!(!config.inference_scaled_jpeg);
    let mut asked = config;
    asked.inference_scaled_jpeg = true;
    assert_eq!(asked.validate().is_ok(), cfg!(feature = "turbojpeg"));
}

/// T-SES-5 and T-SES-6.
#[test]
fn onnx_sessions_follow_the_backend_and_the_permits() {
    let mut config = Config::assemble(FileConfig::default()).expect("defaults");
    let mut count = |asked, permits| {
        (config.inference_onnx_sessions, config.inference_permits) = (asked, permits);
        config.inference_batch_queue = 1;
        config.validate().expect("valid");
        let sessions = config.onnx_sessions();
        (sessions.cpu, sessions.coreml)
    };
    assert_eq!(count(0, 8), (1, 2));
    assert_eq!(count(0, 1), (1, 1));
    assert_eq!(count(1, 8), (1, 1));
    assert_eq!(count(16, 32), (16, 16));
    assert_eq!(count(16, 3), (3, 3));
    config.inference_onnx_sessions = 17;
    assert!(config.validate().is_err());
}

#[test]
fn prepare_slots_are_accepted_up_to_four_per_permit() {
    let mut config = Config::assemble(FileConfig::default()).expect("defaults");
    config.inference_prepare_slots = config.inference_permits * 4;
    config.validate().expect("at the cap");
}

#[test]
fn batching_is_accepted_with_prepare_slots_and_refused_without() {
    let mut config = Config::assemble(FileConfig::default()).expect("defaults");
    config.inference_prepare_slots = 1;
    config.inference_batch_max = 64;
    config.inference_batch_wait_us = 50_000;
    config.validate().expect("at the caps");
    config.inference_prepare_slots = 0;
    assert!(config.validate().is_err());
}
