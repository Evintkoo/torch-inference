// Copyright (c) 2026 Torviello.
//! T-PROF-*: the workspace build profiles (ticket 0060, Task 8; PERF-01.05).
//! Read from the workspace `Cargo.toml`, so a changed profile fails here.
use toml::Value;

fn profiles() -> Value {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../Cargo.toml"))
        .expect("workspace Cargo.toml");
    let manifest: Value = toml::from_str(&text).expect("valid TOML");
    manifest.get("profile").cloned().expect("[profile] tables")
}

/// T-PROF-1: release keeps panic=unwind, stated explicitly. A panicking
/// inference becomes a `JoinError` mapped to 500 and `ModelGuard::drop` runs
/// during unwinding so unload drain terminates; abort would end the process.
#[test]
fn t_prof_1_release_keeps_unwinding_and_its_optimisation() {
    let profiles = profiles();
    let release = &profiles["release"];
    assert_eq!(release.get("panic").and_then(Value::as_str), Some("unwind"));
    assert_eq!(release.get("lto").and_then(Value::as_bool), Some(true));
    assert_eq!(
        release.get("codegen-units").and_then(Value::as_integer),
        Some(1)
    );
    assert_eq!(release.get("strip").and_then(Value::as_bool), Some(true));
}

/// T-PROF-2: `--profile profiling` is release code generation with full debug
/// info and symbols kept, so a profiler can attribute samples to source lines.
#[test]
fn t_prof_2_profiling_is_release_with_debug_info_and_symbols() {
    let profiles = profiles();
    let profiling = profiles.get("profiling").expect("[profile.profiling]");
    assert_eq!(
        profiling.get("inherits").and_then(Value::as_str),
        Some("release")
    );
    assert_eq!(profiling.get("debug").and_then(Value::as_bool), Some(true));
    assert_eq!(profiling.get("strip").and_then(Value::as_bool), Some(false));
    assert!(
        profiling.get("opt-level").is_none(),
        "keep release opt-level"
    );
    assert!(
        profiling.get("panic").is_none(),
        "keep release panic strategy"
    );
}
