// Copyright (c) 2026 Torviello.
//! Settings: kept in the data folder, in use after a restart (T-SET-1).

use std::path::Path;

use serde_json::{Value, json};

#[cfg(unix)]
use crate::support::program;
use crate::support::{
    Answer, FORM, Serve, add_tiny_model, call, command, engine_program, folder, free_port,
};
use crate::uploads::{Form, files, finish, listed_on_disk, own};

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
        "sessions": 0, "threads": 0, "max_upload_mb": 32, "max_loaded_models": 4,
    });
    assert_eq!(answer["active"], expected);
    assert_eq!(answer["limits"]["port"], json!({"min": 1024, "max": 65535}));
    assert_eq!(answer["limits"]["sessions"], json!({"min": 0, "max": 16}));
    // The tests start Serve with `--port`.
    assert_eq!(answer["port_given"], true);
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
    let loaded = call(serve.port, "POST", "/engine/models/tiny/load", &[], b"");
    let device = if apple { "coreml" } else { "cpu" };
    assert_eq!(loaded.json()["data"]["backend"], device, "{}", loaded.body);
    assert_eq!(serve.classify_tiny().status, 200);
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
    // Neither is an object; an object is read setting by setting.
    for broken in ["{\"threads\":", "[1]", "7"] {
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
    let answer = serve.fetch("/api/settings");
    assert_eq!(answer["active"]["port"], port);
    assert_eq!(answer["port_given"], false);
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
    let listed = own(&serve);
    assert_eq!(listed[0]["id"], "there", "{listed:?}");
    assert_eq!(listed[0]["state"], "ready", "{listed:?}");
}

/// A link named like a file Serve tries the folder with leads to a file of the
/// person's, which stays as it was; a file a crash left does not block.
#[cfg(unix)]
#[test]
fn trying_a_folder_touches_nothing_that_is_in_it() {
    let (root, data) = folder();
    let serve = Serve::with_engine(&data);
    let chosen = root.path().join("shared");
    std::fs::create_dir_all(&chosen).unwrap();
    let theirs = root.path().join("theirs");
    std::fs::write(&theirs, "keep me").unwrap();
    std::os::unix::fs::symlink(&theirs, chosen.join(".serve-probe")).unwrap();
    save(&serve, &json!({"model_dir": chosen}));
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "keep me");
    assert!(chosen.join(".serve-probe").is_symlink());
    std::fs::remove_file(chosen.join(".serve-probe")).unwrap();
    std::fs::write(chosen.join(".serve-probe"), "left").unwrap();
    save(&serve, &json!({"model_dir": chosen}));
    assert_eq!(std::fs::read_dir(&chosen).unwrap().count(), 1);
}

#[test]
fn a_port_browsers_do_not_open_is_refused() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    for port in [1719, 2049, 5060, 6000, 6667, 10080] {
        let answer = put(&serve, &changed(&serve, &json!({"port": port})));
        assert_eq!(answer.status, 422, "{port}: {}", answer.body);
        let why = answer.json()["errors"]["port"].as_str().unwrap().to_owned();
        assert!(why.contains("Browsers"), "{why}");
    }
    assert_eq!(file(&data), None);
}

#[test]
fn serve_does_not_listen_on_a_port_browsers_do_not_open() {
    let (_root, data) = folder();
    let mut command = command(&data, 6665);
    command.arg("--engine").arg(engine_program());
    let serve = Serve::spawn(command);
    assert!(serve.port >= 6670 && serve.port != 6679, "{}", serve.port);
}

#[test]
fn a_bad_value_costs_only_that_setting() {
    let (root, data) = folder();
    std::fs::create_dir_all(&data).unwrap();
    let chosen = root.path().join("my models");
    let held = json!({"model_dir": chosen, "sessions": 2, "threads": 4096, "port": 6000,
        "colour of my cat": "red"});
    std::fs::write(data.join("settings.json"), held.to_string()).unwrap();
    let serve = Serve::with_engine(&data);
    let settings = serve.fetch("/api/settings")["settings"].clone();
    assert_eq!(settings["model_dir"], json!(chosen), "{settings}");
    assert_eq!(settings["sessions"], 2);
    assert_eq!(settings["threads"], 0);
    assert_eq!(settings["port"], serve.port);
    assert!(!data.join("settings.json.broken").exists());
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    let line = log
        .lines()
        .find(|line| line.contains("settings_partly_used"));
    let line: Value = serde_json::from_str(line.expect("no line")).unwrap();
    assert_eq!(line["refused"], json!(["port", "threads"]));
    assert_eq!(line["unknown"], 1);
    assert!(!log.contains("cat"), "{log}");
}

#[cfg(unix)]
#[test]
fn a_setting_is_in_use_only_once_an_engine_is_ready_with_it() {
    let (root, data) = folder();
    let marker = root.path().join("hold");
    let script = format!(
        "if [ -e '{}' ]; then exec cat > /dev/null; fi\nexec '{}' \"$@\"",
        marker.display(),
        engine_program().display()
    );
    let mut command = command(&data, free_port());
    command.arg("--engine").arg(program(root.path(), &script));
    let serve = Serve::spawn(command);
    serve.wait_for("running");
    save(&serve, &json!({"max_upload_mb": 1}));
    std::fs::write(&marker, "").unwrap();
    assert_eq!(
        call(serve.port, "POST", "/api/engine/restart", &[], b"").status,
        202
    );
    serve.wait_for("restarting");
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(serve.fetch("/api/settings")["active"]["max_upload_mb"], 32);
    std::fs::remove_file(&marker).unwrap();
    restart(&serve);
    assert_eq!(serve.fetch("/api/settings")["active"]["max_upload_mb"], 1);
}

#[test]
fn no_more_models_load_than_the_setting_allows() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    let added = Form::tiny("second").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    save(&serve, &json!({"max_loaded_models": 1}));
    restart(&serve);
    serve.load_tiny();
    let second = call(serve.port, "POST", "/engine/models/second/load", &[], b"");
    assert_eq!(second.status, 409, "{}", second.body);
    assert_eq!(second.json()["code"], "model.capacity_exceeded");
}

#[test]
fn a_restart_into_another_folder_during_an_upload_is_said_in_words() {
    let (root, data) = folder();
    let serve = Serve::with_engine(&data);
    let form = Form::tiny("moved");
    let open = form.begin(&serve, 400);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let chosen = root.path().join("elsewhere");
    save(&serve, &json!({"model_dir": chosen}));
    restart(&serve);
    let told = finish(open, &form, 400);
    assert!(told.starts_with("HTTP/1.1 422"), "{told}");
    assert!(told.contains("The engine restarted"), "{told}");
    assert!(told.contains("Add the model again"), "{told}");
    assert_eq!(files(&data.join("models")), Vec::<String>::new());
    assert_eq!(files(&chosen), Vec::<String>::new());
    assert!(!data.join("import-pending.json").exists());
}

/// Serve without `--port`, so that the saved settings decide.
fn as_saved(data: &Path, settings: &Value) -> Serve {
    std::fs::create_dir_all(data).unwrap();
    std::fs::write(data.join("settings.json"), settings.to_string()).unwrap();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_torviello-serve"));
    command.arg("--no-open").arg("--data-dir").arg(data);
    command.arg("--engine").arg(engine_program());
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());
    Serve::spawn(command)
}

#[test]
fn a_port_that_is_taken_is_said_until_another_is_saved() {
    let (_root, data) = folder();
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = other.local_addr().unwrap().port();
    let serve = as_saved(&data, &json!({"port": taken}));
    serve.wait_for("running");
    assert_ne!(serve.port, taken);
    let answer = serve.fetch("/api/settings");
    assert_eq!(answer["port_taken"], taken);
    assert_eq!(answer["active"]["port"], serve.port);
    // Another setting is saved: the port is still only the one that was taken.
    assert_eq!(save(&serve, &json!({"threads": 2}))["port_taken"], taken);
    let chosen = save(&serve, &json!({"port": free_port()}));
    assert_eq!(chosen["port_taken"], Value::Null);
}

#[test]
fn a_model_folder_that_cannot_be_reached_is_named_and_can_be_changed() {
    let (root, data) = folder();
    std::fs::write(root.path().join("a-file"), "").unwrap();
    let gone = root.path().join("a-file").join("models");
    let serve = as_saved(&data, &json!({"model_dir": gone, "port": free_port()}));
    serve.wait_for("stopped");
    let reason = serve.fetch("/api/status")["engine"]["reason"].clone();
    let reason = reason.as_str().unwrap();
    assert!(reason.contains(gone.to_str().unwrap()), "{reason}");
    assert!(reason.contains("cannot be reached"), "{reason}");
    // The folder that cannot be reached does not hold back the other settings.
    save(&serve, &json!({"threads": 2}));
    save(&serve, &json!({"model_dir": data.join("models")}));
    restart(&serve);
}

#[test]
fn a_second_serve_on_the_same_model_folder_says_so() {
    let (_root, data) = folder();
    let first = Serve::with_engine(&data);
    let shared = data.join("models");
    let (_other, second_data) = folder();
    let settings = json!({"model_dir": shared, "port": free_port()});
    let second = as_saved(&second_data, &settings);
    second.wait_for("stopped");
    let reason = second.fetch("/api/status")["engine"]["reason"].clone();
    let reason = reason.as_str().unwrap();
    assert!(reason.contains("Another Torviello Serve"), "{reason}");
    assert!(reason.contains("Model folder"), "{reason}");
    assert_eq!(first.fetch("/api/status")["engine"]["state"], "running");
    // Once the first one is gone, the second may have the folder.
    drop(first);
    restart(&second);
}

/// A note of an unfinished import can point into a folder that another Serve has
/// since taken: what is there now is that one's.
#[test]
fn a_note_that_points_into_a_folder_another_serve_holds_is_left_alone() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let _first = Serve::with_engine(&data);
    let shared = data.join("models");
    let note = json!({"model_dir": shared, "id": "tiny"}).to_string();
    let (_other, second_data) = folder();
    std::fs::create_dir_all(&second_data).unwrap();
    let noted = second_data.join("import-pending.json");
    let untouched = |when: &str| {
        assert!(shared.join("tiny/asset.bin").is_file(), "{when}");
        assert_eq!(listed_on_disk(&shared), ["tiny"], "{when}");
    };

    // Found at the start.
    std::fs::write(&noted, &note).unwrap();
    let own_folder = second_data.join("models");
    let settings = json!({"model_dir": own_folder, "port": free_port()});
    let second = as_saved(&second_data, &settings);
    second.wait_for("running");
    untouched("at the start");
    assert_eq!(std::fs::read_to_string(&noted).unwrap(), note);

    // Found before the next import.
    let added = Form::tiny("own").send(&second);
    assert_eq!(added.status, 201, "{}", added.body);
    untouched("before an import");

    // And a folder that only this Serve holds is cleared as before.
    let mine = json!({"model_dir": own_folder, "id": "own"}).to_string();
    std::fs::write(&noted, mine).unwrap();
    let again = Form::tiny("next").send(&second);
    assert_eq!(again.status, 201, "{}", again.body);
    assert_eq!(listed_on_disk(&own_folder), ["next"]);
}

/// A folder that is there and cannot be written is not a drive to be connected.
#[cfg(unix)]
#[test]
fn a_model_folder_that_cannot_be_written_to_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let (root, data) = folder();
    let shut = root.path().join("shut");
    std::fs::create_dir(&shut).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o500)).unwrap();
    let serve = as_saved(&data, &json!({"model_dir": shut, "port": free_port()}));
    serve.wait_for("stopped");
    let reason = serve.fetch("/api/status")["engine"]["reason"].clone();
    let reason = reason.as_str().unwrap();
    assert!(reason.contains("cannot be written to"), "{reason}");
    assert!(!reason.contains("Connect its drive"), "{reason}");
}
