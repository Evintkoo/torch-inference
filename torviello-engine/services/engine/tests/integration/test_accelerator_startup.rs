// Copyright (c) 2026 Torviello.
//! F1/F2/H2/H3: the shipped binary honours `accelerator_fallback` at startup
//! (ticket 0003, FR1, PERF-04.04). It runs the real process; the "absent
//! device" is a real one: Vulkan is not compiled into the default build, and a
//! Vulkan build cannot execute on the libtorch tch downloads.

#[path = "../support/process.rs"]
mod process;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("torviello-accel-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Config that requests Vulkan with the given fallback policy.
fn config_requesting_vulkan(dir: &Path, policy: &str) -> PathBuf {
    let base = fs::read_to_string("../../config/default.toml").expect("default config");
    let schema = format!("{}/api/contracts/schema.json", env!("CARGO_MANIFEST_DIR"));
    let body = base
        .replace("vulkan = false", "vulkan = true")
        .replace(
            "schema = \"torviello-engine/services/engine/api/contracts/schema.json\"",
            &format!("schema = \"{schema}\""),
        )
        .replace(
            "accelerator_fallback = \"cpu\"",
            &format!("accelerator_fallback = \"{policy}\""),
        );
    assert!(body.contains(&schema), "the schema reference was rewritten");
    let path = dir.join("accel.toml");
    fs::write(&path, body).expect("write config");
    path
}

fn engine(config: &Path, dir: &Path) -> Command {
    let registry = fs::canonicalize("../../config/model-registry.toml").expect("registry");
    let mut command = Command::new(env!("CARGO_BIN_EXE_torviello-engine"));
    command
        .env("TORCH_CONFIG", config)
        .env("TORCH_MODEL_REGISTRY", registry)
        .env("TORCH_MODEL_ROOT", dir)
        .env(
            "TORCH_DATABASE_URL",
            format!("sqlite://{}/engine.db", dir.display()),
        )
        .env("TORCH_HOST", "127.0.0.1")
        .env("TORCH_PORT", "0")
        .env("TORCH_AUTH_JWT_SECRET", "0123456789abcdef0123456789abcdef")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

fn events(lines: &[String]) -> Vec<serde_json::Value> {
    lines
        .iter()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .collect()
}

#[cfg(not(feature = "vulkan"))]
#[test]
fn f1_fail_policy_with_an_uncompiled_accelerator_exits_2_without_serving() {
    let dir = scratch("f1");
    let config = config_requesting_vulkan(&dir, "fail");
    let output = engine(&config, &dir).output().expect("engine runs");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(
        output.status.code(),
        Some(2),
        "config-phase refusal exits 2"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    let records = events(&lines);
    assert!(
        records
            .iter()
            .all(|record| record["fields"]["event"] != "startup"),
        "the engine must not start serving"
    );
    let refused = records
        .iter()
        .find(|record| record["fields"]["event"] == "accelerator_refused")
        .unwrap_or_else(|| panic!("accelerator_refused is logged: {stdout}"));
    assert_eq!(refused["level"], "ERROR");
    assert_eq!(refused["fields"]["reason_code"], "not_compiled");
    assert_eq!(refused["fields"]["requested"], "vulkan");
}

/// H2 on a host where the device exists but the planner finds it unusable:
/// the Vulkan build cannot execute on the downloaded libtorch.
#[cfg(feature = "vulkan")]
#[test]
fn h2_fail_policy_with_an_unexecutable_device_logs_accelerator_refused_and_exits_2() {
    let dir = scratch("h2");
    let config = config_requesting_vulkan(&dir, "fail");
    let output = engine(&config, &dir).output().expect("engine runs");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    let refused = events(&lines)
        .into_iter()
        .find(|record| record["fields"]["event"] == "accelerator_refused")
        .expect("accelerator_refused is logged");
    assert_eq!(refused["fields"]["reason_code"], "device_unavailable");
    assert_eq!(refused["fields"]["requested"], "vulkan");
}

#[test]
fn f2_cpu_policy_with_an_unusable_accelerator_starts_and_logs_the_reason_code() {
    let dir = scratch("f2");
    let config = config_requesting_vulkan(&dir, "cpu");
    let mut child = engine(&config, &dir).spawn().expect("engine starts");
    let stdout = child.stdout.take().expect("stdout piped");
    let mut lines = Vec::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.expect("log line");
        let done = line.contains("\"event\":\"startup\"");
        lines.push(line);
        if done {
            break;
        }
    }
    process::stop(&mut child);
    let _ = fs::remove_dir_all(&dir);
    let records = events(&lines);
    let fallback = records
        .iter()
        .find(|record| record["fields"]["event"] == "accelerator_fallback")
        .expect("accelerator_fallback is logged before startup");
    assert_eq!(fallback["level"], "WARN");
    assert_eq!(fallback["fields"]["requested"], "vulkan");
    assert_eq!(fallback["fields"]["selected"], "cpu");
    let code = fallback["fields"]["reason_code"].as_str().expect("reason");
    assert!(matches!(code, "not_compiled" | "device_unavailable"));
    let selected = records
        .iter()
        .find(|record| record["fields"]["event"] == "accelerator_selected")
        .expect("accelerator_selected is logged once");
    assert_eq!(selected["level"], "INFO");
    assert_eq!(selected["fields"]["selected"], "cpu");
    assert_eq!(
        records
            .iter()
            .filter(|record| record["fields"]["event"] == "accelerator_selected")
            .count(),
        1
    );
    for record in &records {
        assert!(record.to_string().len() <= 1024, "log line cap is 1 KiB");
    }
}
