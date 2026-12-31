// Copyright (c) 2026 Torviello.
//! Settings: kept in the data folder, in use after a restart (T-SET-1).

use std::path::Path;

use serde_json::{Value, json};

use crate::support::{
    Answer, FORM, Serve, add_tiny_model, call, engine_program, folder, free_port,
};
use crate::uploads::{Form, files};

fn put(serve: &Serve, settings: &Value) -> Answer {
    let kind = "content-type: application/json";
    let body = settings.to_string();
    call(serve.port, "PUT", "/api/settings", &[kind], body.as_bytes())
}

/// The settings in use, with `change` made to them.
fn changed(serve: &Serve, change: &Value) -> Value {
    let mut settings = serve.fetch("/api/settings")["settings"].clone();
    for (name, value) in change.as_object().unwrap() {
        settings[name] = value.clone();
    }
    settings
}

fn save(serve: &Serve, change: &Value) -> Value {
    let answer = put(serve, &changed(serve, change));
    assert_eq!(answer.status, 200, "{change}: {}", answer.body);
    answer.json()
}

fn restart(serve: &Serve) {
    let before = serve.fetch("/api/status")["engine"]["started_at"].clone();
    let answer = call(serve.port, "POST", "/api/engine/restart", &[], b"");
    assert_eq!(answer.status, 202);
    loop {
        serve.wait_for("running");
        if serve.fetch("/api/status")["engine"]["started_at"] != before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The status of a request of `bytes` bytes for the engine.
fn posted(serve: &Serve, bytes: usize) -> u16 {
    serve
        .submit("/engine/classify", FORM, &vec![b'x'; bytes])
        .status
}

fn file(data: &Path) -> Option<Value> {
    let text = std::fs::read(data.join("settings.json")).ok()?;
    Some(serde_json::from_slice(&text).unwrap())
}

#[test]
fn the_first_settings_are_the_ones_in_use() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let answer = serve.fetch("/api/settings");
    let apple = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    let neural = if apple { json!(false) } else { Value::Null };
    let expected = json!({
        "model_dir": data.join("models"), "port": serve.port, "neural_engine": neural,
        "sessions": 0, "threads": 0, "max_upload_mb": 32, "max_loaded_models": 2,
    });
    assert_eq!(answer["active"], expected);
    assert_eq!(answer["limits"]["port"], json!({"min": 1024, "max": 65535}));
    assert_eq!(answer["limits"]["sessions"], json!({"min": 0, "max": 16}));
    assert_eq!(
        file(&data),
        None,
        "nothing is written until something is saved"
    );
}

#[test]
fn saved_settings_are_in_use_after_an_engine_restart() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let saved = save(&serve, &json!({"max_upload_mb": 1}));
    assert_eq!(saved["settings"]["max_upload_mb"], 1);
    assert_eq!(saved["active"]["max_upload_mb"], 32);
    assert_eq!(file(&data).unwrap()["max_upload_mb"], 1);
    assert_ne!(posted(&serve, 2 << 20), 413, "not in use yet");
    restart(&serve);
    assert_eq!(serve.fetch("/api/settings")["active"]["max_upload_mb"], 1);
    assert_eq!(posted(&serve, 2 << 20), 413);
    save(&serve, &json!({"max_upload_mb": 40}));
    restart(&serve);
    // Serve's own limit and the engine's are raised together.
    let answer = posted(&serve, 35 << 20);
    assert!(answer != 413 && answer < 500, "{answer}");
}

#[test]
fn the_engine_takes_the_largest_settings_offered() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    let apple = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    let neural = if apple { json!(true) } else { Value::Null };
    save(
        &serve,
        &json!({"sessions": 16, "threads": 1024, "max_loaded_models": 64,
            "max_upload_mb": 512, "neural_engine": neural}),
    );
    restart(&serve);
    serve.load_tiny();
    assert_eq!(serve.classify_tiny().status, 200);
    let lines = serve.fetch("/api/logs?level=debug")["lines"].to_string();
    assert_eq!(lines.contains("coreml_session"), apple, "{lines}");
}

#[test]
fn a_bad_setting_is_refused_and_the_old_ones_stay() {
    let (root, data) = folder();
    let serve = Serve::with_engine(&data);
    save(&serve, &json!({"threads": 2}));
    let before = serve.fetch("/api/settings");
    let written = std::fs::read(data.join("settings.json")).unwrap();
    std::fs::write(root.path().join("a-file"), "").unwrap();
    let under_a_file = root.path().join("a-file/models");
    let made = root.path().join("never made");
    for (name, value) in [
        ("port", json!(80)),
        ("port", json!(70_000)),
        ("sessions", json!(17)),
        ("threads", json!(1025)),
        ("threads", json!(-1)),
        ("threads", json!(1.5)),
        ("max_upload_mb", json!(0)),
        ("max_upload_mb", json!("32")),
        ("max_loaded_models", Value::Null),
        ("neural_engine", json!("yes")),
        ("model_dir", json!("relative/folder")),
        ("model_dir", json!("")),
        ("model_dir", json!(under_a_file)),
        ("colour", json!("red")),
    ] {
        let mut settings = changed(&serve, &json!({"model_dir": made}));
        settings[name] = value.clone();
        let answer = put(&serve, &settings);
        assert_eq!(answer.status, 422, "{name}={value}: {}", answer.body);
        let problem = answer.json();
        assert!(problem["errors"][name].is_string(), "{name}: {problem}");
        assert!(problem["detail"].is_string(), "{problem}");
        assert_eq!(serve.fetch("/api/settings"), before, "{name}={value}");
        assert_eq!(std::fs::read(data.join("settings.json")).unwrap(), written);
        if name != "model_dir" {
            assert!(!made.exists(), "a refused save made the folder");
        }
    }
    let mut short = changed(&serve, &json!({}));
    short.as_object_mut().unwrap().remove("port");
    assert_eq!(put(&serve, &short).status, 422);
    assert_eq!(put(&serve, &json!([1])).status, 422);
    assert_eq!(serve.fetch("/api/settings"), before);
}

#[test]
fn a_file_that_cannot_be_written_whole_leaves_the_old_one() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    save(&serve, &json!({"threads": 2}));
    let written = std::fs::read(data.join("settings.json")).unwrap();
    // What is written aside cannot be written here.
    std::fs::create_dir(data.join("settings.json.new")).unwrap();
    let answer = put(&serve, &changed(&serve, &json!({"threads": 3})));
    assert_eq!(answer.status, 500, "{}", answer.body);
    assert_eq!(std::fs::read(data.join("settings.json")).unwrap(), written);
    assert_eq!(serve.fetch("/api/settings")["settings"]["threads"], 2);
}

#[test]
fn a_broken_file_is_kept_beside_and_the_defaults_are_used() {
    for broken in ["{\"threads\":", "{\"threads\": 4096}", "{\"other\": 1}"] {
        let (_root, data) = folder();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.json"), broken).unwrap();
        let serve = Serve::with_engine(&data);
        assert_eq!(serve.fetch("/api/settings")["settings"]["threads"], 0);
        let kept = std::fs::read_to_string(data.join("settings.json.broken")).unwrap();
        assert_eq!(kept, broken);
        let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
        assert!(log.contains("\"settings_unreadable\""), "{log}");
    }
}

#[test]
fn the_saved_port_is_used_at_the_next_start() {
    let (_root, data) = folder();
    std::fs::create_dir_all(&data).unwrap();
    let port = free_port();
    std::fs::write(
        data.join("settings.json"),
        json!({"port": port}).to_string(),
    )
    .unwrap();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_torviello-serve"));
    command.arg("--no-open").arg("--data-dir").arg(&data);
    command.arg("--engine").arg(engine_program());
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());
    let serve = Serve::spawn(command);
    assert_eq!(serve.port, port);
    assert_eq!(serve.fetch("/api/settings")["active"]["port"], port);
}

#[test]
fn models_are_added_to_the_chosen_folder_after_a_restart() {
    let (root, data) = folder();
    let serve = Serve::with_engine(&data);
    let chosen = root.path().join("other models é");
    save(&serve, &json!({"model_dir": chosen}));
    assert!(chosen.is_dir());
    restart(&serve);
    let added = Form::tiny("there").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    assert_eq!(files(&chosen), ["there/asset.bin", "there/manifest.json"]);
    assert_eq!(files(&data.join("models")), Vec::<String>::new());
    let listed = serve.fetch("/api/models");
    assert_eq!(listed["models"][0]["id"], "there", "{listed}");
    assert_eq!(listed["models"][0]["state"], "ready", "{listed}");
}
