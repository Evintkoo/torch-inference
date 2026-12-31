// Copyright (c) 2026 Torviello.
//! The engine ends during the trial run and the next one has another model
//! folder: nothing of the refused model stays in the first one (FR-7).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::fixtures::lagging_engine;
use crate::support::{PATIENCE, Serve, call, command, folder, free_port};
use crate::uploads::{Form, answer, files, listed_on_disk};

fn serve_with(data: &Path, engine: PathBuf) -> Serve {
    let mut command = command(data, free_port());
    command.arg("--engine").arg(engine);
    let serve = Serve::spawn(command);
    serve.wait_for("running");
    serve
}

fn choose_folder(serve: &Serve, chosen: &Path) {
    let mut settings = serve.fetch("/api/settings")["settings"].clone();
    settings["model_dir"] = json!(chosen);
    let kind = "content-type: application/json";
    let body = settings.to_string();
    let saved = call(serve.port, "PUT", "/api/settings", &[kind], body.as_bytes());
    assert_eq!(saved.status, 200, "{}", saved.body);
}

fn nothing_anywhere(data: &Path, chosen: &Path) {
    for models in [&data.join("models"), chosen] {
        assert_eq!(files(models), Vec::<String>::new(), "{}", models.display());
        assert_eq!(listed_on_disk(models), Vec::<String>::new());
    }
    assert!(!data.join("import-pending.json").exists());
}

#[test]
fn a_restart_into_another_folder_during_the_trial_run_leaves_nothing() {
    let (root, data) = folder();
    let held = root.path().join("held");
    let serve = serve_with(&data, lagging_engine(root.path(), "hold", &held));
    let form = Form::tiny("caught");
    let open = form.begin(&serve, form.body().len());
    let asked = Instant::now();
    while !held.exists() {
        assert!(asked.elapsed() < PATIENCE, "no trial run");
        std::thread::sleep(Duration::from_millis(10));
    }
    let chosen = root.path().join("elsewhere");
    choose_folder(&serve, &chosen);
    assert_eq!(
        call(serve.port, "POST", "/api/engine/restart", &[], b"").status,
        202
    );
    let told = answer(open);
    assert!(told.starts_with("HTTP/1.1 422"), "{told}");
    nothing_anywhere(&data, &chosen);
}

#[test]
fn a_file_that_ends_the_engine_while_another_folder_is_saved_leaves_nothing() {
    let (root, data) = folder();
    let died = root.path().join("died");
    let serve = serve_with(&data, lagging_engine(root.path(), "die", &died));
    let chosen = root.path().join("elsewhere");
    choose_folder(&serve, &chosen);
    let refused = Form::tiny("deadly").send(&serve);
    assert!(died.exists());
    assert_eq!(refused.status, 422, "{}", refused.body);
    serve.wait_for("running");
    assert_eq!(
        serve.fetch("/api/settings")["active"]["model_dir"],
        json!(chosen)
    );
    nothing_anywhere(&data, &chosen);
}

fn wait_for(what: &str, holds: impl Fn() -> bool) {
    let asked = Instant::now();
    while !holds() {
        assert!(asked.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The new folder is used by the next start, which then has to know that an
/// upload was under way in the old one.
#[test]
fn serve_ending_during_an_upload_with_another_folder_saved_leaves_nothing() {
    let (root, data) = folder();
    let serve = Serve::with_engine(&data);
    let open = Form::tiny("half").begin(&serve, 400);
    let old = data.join("models");
    wait_for("no upload on disk", || !files(&old).is_empty());
    let chosen = root.path().join("elsewhere");
    choose_folder(&serve, &chosen);
    drop(serve);
    drop(open);
    assert!(!files(&old).is_empty(), "nothing was left to remove");
    drop(Serve::with_engine(&data));
    let _serve = Serve::with_engine(&data);
    nothing_anywhere(&data, &chosen);
}

#[test]
fn a_restart_while_the_ids_are_asked_says_to_add_the_model_again() {
    let (root, data) = folder();
    let held = root.path().join("held");
    // No limit of loaded models, so that the ids are the first question.
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("settings.json"), r#"{"max_loaded_models": 0}"#).unwrap();
    let serve = serve_with(&data, lagging_engine(root.path(), "ids", &held));
    let form = Form::tiny("early");
    let open = form.begin(&serve, form.body().len());
    wait_for("the ids were not asked", || held.exists());
    assert_eq!(
        call(serve.port, "POST", "/api/engine/restart", &[], b"").status,
        202
    );
    let told = answer(open);
    assert!(told.starts_with("HTTP/1.1 422"), "{told}");
    assert!(told.contains("Add the model again"), "{told}");
    nothing_anywhere(&data, &data.join("models"));
}

/// A second import starts only once a failed one has been removed, or the
/// removal would take the second one's model with it.
#[test]
fn the_next_import_waits_for_the_removal_of_a_failed_one() {
    let (root, data) = folder();
    let held = root.path().join("held");
    let serve = serve_with(&data, lagging_engine(root.path(), "delete", &held));
    // Loads, and fails its trial run.
    let bad = Form::tiny("twin").set("size", "32");
    let open = bad.begin(&serve, bad.body().len());
    wait_for("nothing was removed", || held.exists());
    let second = Form::tiny("twin").send(&serve);
    assert_eq!(second.status, 409, "{}", second.body);
    let told = answer(open);
    assert!(told.starts_with("HTTP/1.1 422"), "{told}");
    let third = Form::tiny("twin").send(&serve);
    assert_eq!(third.status, 201, "{}", third.body);
    let models = data.join("models");
    assert_eq!(files(&models), ["twin/asset.bin", "twin/manifest.json"]);
    assert_eq!(listed_on_disk(&models), ["twin"]);
}

/// The same for what an earlier import left behind, when the page that asked
/// goes away while it is being removed.
#[test]
fn a_page_that_goes_away_does_not_end_the_removal_of_what_was_left() {
    let (root, data) = folder();
    let held = root.path().join("held");
    let serve = serve_with(&data, lagging_engine(root.path(), "delete", &held));
    let left = serde_json::json!({"model_dir": data.join("models"), "id": "left"});
    std::fs::write(data.join("import-pending.json"), left.to_string()).unwrap();
    let form = Form::tiny("twin");
    let open = form.begin(&serve, form.body().len());
    wait_for("nothing was removed", || held.exists());
    drop(open);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let second = Form::tiny("twin").send(&serve);
    assert_eq!(second.status, 409, "{}", second.body);
}
