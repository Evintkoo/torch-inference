// Copyright (c) 2026 Torviello.
//! F2: the shipped binary refuses a pool that admits nothing (ENG-022,
//! PERF-02.01) and logs `pool_config` when it starts.
#[path = "../support/process.rs"]
mod process;
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

fn engine(permits: &str, dir: &std::path::Path) -> Command {
    let config = fs::canonicalize("../../config/default.toml").expect("config");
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
        .env("TORCH_INFERENCE_PERMITS", permits)
        .env("TORCH_AUTH_JWT_SECRET", "0123456789abcdef0123456789abcdef")
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    command
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("torviello-pool-{tag}-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

#[test]
fn f2_zero_permits_exits_2_with_a_config_rejection() {
    let dir = scratch("f2");
    let output = engine("0", &dir).output().expect("engine runs");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"event\":\"config_rejected\""), "{stdout}");
}

#[test]
fn startup_logs_the_pool_configuration_at_info() {
    let dir = scratch("cfg");
    let mut child = engine("3", &dir).spawn().expect("engine starts");
    let stdout = child.stdout.take().expect("stdout");
    let mut found = None;
    for line in BufReader::new(stdout).lines() {
        let line = line.expect("line");
        if line.contains("\"event\":\"pool_config\"") {
            found = Some(line);
            break;
        }
    }
    process::stop(&mut child);
    let _ = fs::remove_dir_all(&dir);
    let record: serde_json::Value =
        serde_json::from_str(&found.expect("pool_config was logged")).expect("json");
    assert_eq!(record["level"], "INFO");
    assert_eq!(record["fields"]["permits"], 3);
    assert_eq!(record["fields"]["intra_threads"], 0);
    assert_eq!(record["fields"]["blocking_max"], 512);
}
