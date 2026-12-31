// Copyright (c) 2026 Torviello.
//! A person's own ONNX file, added through the page's call to the real engine
//! (T-IMP-1 to 3).

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[cfg(unix)]
use crate::fixtures::lagging_engine;
use crate::support::{
    FORM, PATIENCE, Serve, TINY, TINY_SHA256, add_tiny_model, classify_body, command,
    engine_program, folder, free_port, png,
};
use crate::uploads::{
    DETR, Form, answer, files, finish, give_up, listed_on_disk, nothing_stayed, own, plain,
};

fn labels(serve: &Serve, id: &str) -> Vec<String> {
    let load = serve.submit(&format!("/engine/models/{id}/load"), "text/plain", b"");
    assert!(load.status < 300, "{}", load.body);
    let picture = png(16, 0);
    let answer = serve.submit("/engine/classify", FORM, &classify_body(id, &picture));
    assert_eq!(answer.status, 200, "{}", answer.body);
    let answer = answer.json();
    let found = answer["data"][0]["predictions"].as_array().unwrap();
    let mut labels: Vec<String> = found
        .iter()
        .map(|one| one["label"].as_str().unwrap().to_owned())
        .collect();
    labels.sort();
    labels
}

#[test]
fn a_valid_file_is_added_and_runs() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let added = Form::tiny("My Cats é").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    let added = added.json();
    assert_eq!(added["id"], "my-cats", "{added}");
    assert_eq!(added["name"], "My Cats é");
    assert_eq!(added["source"], "user");
    assert_eq!(added["task"], "classification");
    assert_eq!(added["state"], "ready", "{added}");
    assert_eq!(added["size_bytes"], TINY.len());
    let models = data.join("models");
    assert_eq!(
        files(&models),
        ["my-cats/asset.bin", "my-cats/manifest.json"]
    );
    assert_eq!(
        std::fs::read(models.join("my-cats/asset.bin")).unwrap(),
        TINY
    );
    assert!(!data.join("import-pending.json").exists());
    assert_eq!(labels(&serve, "my-cats"), ["cat", "dog", "fox"]);
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains("\"model_imported\""), "{log}");
    // Only fixed words and numbers: not the name somebody gave.
    assert!(!log.contains("My Cats"), "{log}");
}

#[test]
fn a_detector_is_added_and_runs() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let mut preparation = plain();
    preparation["detector_output"] = json!("detr");
    let mut form = Form::tiny("boxes")
        .set("task", "detection")
        .set("size", "32")
        .set("labels", "cup\r\nbook\r\n")
        .set("preparation", &preparation.to_string());
    form.file = DETR.to_vec();
    let added = form.send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    assert_eq!(added.json()["task"], "detection");
}

#[test]
fn missing_names_are_numbered_from_the_answers_the_model_gives() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let added = Form::tiny("unnamed").set("labels", "").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    assert_eq!(labels(&serve, "unnamed"), ["Class 1", "Class 2", "Class 3"]);
}

#[test]
fn an_id_that_is_taken_is_not_overwritten() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    let models = data.join("models");
    let first = std::fs::read(models.join("user-models.toml")).unwrap();
    for id in ["tiny-2", "tiny-3"] {
        let added = Form::tiny("Tiny").send(&serve);
        assert_eq!(added.status, 201, "{}", added.body);
        assert_eq!(added.json()["id"], id);
    }
    assert_eq!(listed_on_disk(&models), ["tiny", "tiny-2", "tiny-3"]);
    let now = std::fs::read(models.join("user-models.toml")).unwrap();
    assert!(now.len() > first.len());
    let listed = serve.fetch("/api/models");
    let own = listed["models"].as_array().unwrap();
    assert!(
        own.iter()
            .any(|model| model["id"] == "tiny" && model["name"] == "tiny")
    );
    // The names of the first are still its own.
    assert_eq!(labels(&serve, "tiny"), ["one", "three", "two"]);
}

#[test]
fn a_bad_file_or_field_leaves_nothing() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let with = |key: &str, value: Value| {
        let mut preparation = plain();
        preparation[key] = value;
        Form::tiny("bad").set("preparation", &preparation.to_string())
    };
    let file = |bytes: &[u8]| {
        let mut form = Form::tiny("bad");
        form.file = bytes.to_vec();
        form
    };
    let mut without_size = Form::tiny("bad");
    without_size.fields.retain(|(name, _)| *name != "size");
    let mut twice = Form::tiny("bad");
    twice.fields.push(("task", "detection".to_owned()));
    let cases = [
        ("not a model", file(b"hello")),
        ("an empty file", file(b"")),
        ("a cut file", file(&TINY[..TINY.len() / 2])),
        (
            "more names than answers",
            Form::tiny("bad").set("labels", "a\nb\nc\nd\ne"),
        ),
        ("a name twice", Form::tiny("bad").set("labels", "a\na\nb")),
        ("an empty name", Form::tiny("bad").set("labels", "a\n\nb")),
        ("another side", Form::tiny("bad").set("size", "32")),
        ("no side", Form::tiny("bad").set("size", "0")),
        (
            "a side that is no number",
            Form::tiny("bad").set("size", "-1"),
        ),
        (
            "a detector's task",
            Form::tiny("bad").set("task", "detection"),
        ),
        ("another task", Form::tiny("bad").set("task", "tts")),
        ("an unknown filter", with("resize_filter", json!("nearest"))),
        ("a resample", with("resample", json!("pillow"))),
        ("one mean", with("image_mean", json!([0.5]))),
        ("no preparation", Form::tiny("bad").set("preparation", "{}")),
        (
            "a huge field",
            Form::tiny("bad").set("labels", &"a".repeat(2_000_000)),
        ),
        ("an unknown field", Form::tiny("bad").set("url", "http://x")),
        ("a missing field", without_size),
        ("a field twice", twice),
    ];
    for (what, form) in cases {
        let answer = form.send(&serve);
        assert_eq!(answer.status, 422, "{what}: {}", answer.body);
        let detail = answer.json()["detail"].as_str().unwrap().to_owned();
        assert!(detail.len() > 10, "{what}: {detail}");
        nothing_stayed(&serve, &data);
    }
    let numbers = Form::tiny("bad").set("labels", "a\nb").send(&serve).json();
    assert_eq!(
        numbers["detail"],
        "The model gives 3 kinds of answer, but 2 names were given."
    );
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    // What the engine answered, which the person is not told, is on record.
    let failed = log
        .lines()
        .filter(|line| line.contains("model_import_failed"));
    let failed: Vec<Value> = failed
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        failed.iter().any(|line| line["step"] == "load"
            && line["status"] == 503
            && line["code"] == "model.backend_unavailable"),
        "{failed:?}"
    );
    // And why the engine could not, which its own log keeps only in memory.
    let why = log
        .lines()
        .filter(|line| line.contains("engine_load_failed"));
    let why: Vec<Value> = why
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        why.iter()
            .any(|line| line["source"] == "onnx_session_failed"
                && line["stage"] == "commit"
                && line["ort_code"] == "InvalidProtobuf"),
        "{why:?}"
    );
    assert!(
        why.iter().any(|line| line["source"] == "model_load_failed"
            && line["stage"] == "open"
            && line["error_code"] == "model.backend_unavailable"),
        "{why:?}"
    );
    assert!(
        why.iter().all(|line| line.get("model_id").is_none()),
        "{why:?}"
    );
    drop(serve);
    nothing_stayed(&Serve::with_engine(&data), &data);
}

#[test]
fn a_name_that_leads_elsewhere_is_refused() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let too_long = "n".repeat(101);
    for name in [
        "../up", "a/b", "a\\b", "..", "", "   ", "a\u{7}b", &too_long,
    ] {
        let answer = Form::tiny(name).send(&serve);
        assert_eq!(answer.status, 422, "{name:?}: {}", answer.body);
        nothing_stayed(&serve, &data);
    }
    let log = std::fs::read_to_string(data.join("serve.log")).unwrap();
    assert!(log.contains("\"model_import_refused\""), "{log}");
}

#[test]
fn a_file_over_the_limit_is_refused() {
    let (_root, data) = folder();
    let mut command = command(&data, free_port());
    command.arg("--engine").arg(engine_program());
    command.args(["--max-model-bytes", "500"]);
    let serve = Serve::spawn(command);
    serve.wait_for("running");
    let answer = Form::tiny("big").send(&serve);
    assert_eq!(answer.status, 422, "{}", answer.body);
    let detail = answer.json()["detail"].as_str().unwrap().to_owned();
    assert!(detail.contains("larger than"), "{detail}");
    nothing_stayed(&serve, &data);
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let asked = Instant::now();
    while !done() {
        assert!(asked.elapsed() < PATIENCE, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn uploading(data: &Path) -> bool {
    !files(&data.join("models")).is_empty()
}

#[test]
fn a_cut_off_upload_leaves_nothing_and_only_one_runs_at_a_time() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let form = Form::tiny("half");
    let first = form.begin(&serve, 400);
    wait_until("no upload on disk", || uploading(&data));
    let second = Form::tiny("other").send(&serve);
    assert_eq!(second.status, 409, "{}", second.body);
    let detail = second.json()["detail"].as_str().unwrap().to_owned();
    assert!(detail.contains("Another model"), "{detail}");
    let _ = give_up(first);
    wait_until("the upload stayed", || !uploading(&data));
    nothing_stayed(&serve, &data);
    let added = Form::tiny("after").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
}

#[test]
fn serve_killed_during_an_upload_leaves_nothing_after_the_next_start() {
    let (_root, data) = folder();
    let serve = Serve::with_engine(&data);
    let open = Form::tiny("half").begin(&serve, 400);
    wait_until("no upload on disk", || uploading(&data));
    drop(serve);
    drop(open);
    assert!(uploading(&data));
    let serve = Serve::with_engine(&data);
    nothing_stayed(&serve, &data);
}

/// What a Serve that ended between the engine's import and the trial run
/// leaves: the model installed and listed, and the note that it is unproven.
#[test]
fn an_import_serve_did_not_finish_is_removed_at_the_next_start() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    let models = data.join("models");
    let kept = std::fs::read_to_string(models.join("user-models.toml")).unwrap();
    let unproven = kept.replace("id = \"tiny\"", "id = \"half\"");
    std::fs::write(
        models.join("user-models.toml"),
        format!("{kept}\n{unproven}"),
    )
    .unwrap();
    std::fs::create_dir_all(models.join("half")).unwrap();
    std::fs::write(models.join("half/asset.bin"), TINY).unwrap();
    let digest = format!("sha256:{TINY_SHA256}");
    let manifest =
        json!({"model_id": "half", "digest": digest, "size_bytes": TINY.len(), "activated_at": 0});
    std::fs::write(models.join("half/manifest.json"), manifest.to_string()).unwrap();
    for part in [
        "import/serve-import-1.onnx",
        ".serve-upload/1.onnx",
        ".staging/import-2~serve-import-1.onnx.part",
    ] {
        let part = models.join(part);
        std::fs::create_dir_all(part.parent().unwrap()).unwrap();
        std::fs::write(part, TINY).unwrap();
    }
    // The list is written aside first, never through a link found there.
    let theirs = data.join("theirs");
    std::fs::write(&theirs, "keep me").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&theirs, models.join("user-models.toml.tmp")).unwrap();
    // A file the person put there for the engine is theirs.
    std::fs::write(models.join("import/mine.onnx"), TINY).unwrap();
    let note = json!({"model_dir": models, "id": "half"});
    std::fs::write(data.join("import-pending.json"), note.to_string()).unwrap();
    let serve = Serve::with_engine(&data);
    assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "keep me");
    assert_eq!(listed_on_disk(&models), ["tiny"]);
    assert_eq!(
        files(&models),
        ["import/mine.onnx", "tiny/asset.bin", "tiny/manifest.json"]
    );
    assert!(!data.join("import-pending.json").exists());
    let listed = own(&serve);
    assert_eq!(listed.len(), 1, "{listed:?}");
}

#[test]
fn an_upload_that_stalls_is_ended_and_the_next_one_runs() {
    let (_root, data) = folder();
    let mut command = command(&data, free_port());
    command.arg("--engine").arg(engine_program());
    command.args(["--upload-idle-ms", "500"]);
    let serve = Serve::spawn(command);
    serve.wait_for("running");
    let form = Form::tiny("slow");
    // Within the file and then within a field.
    for sent in [400, form.body().len() - 20] {
        let open = form.begin(&serve, sent);
        let told = answer(open);
        assert!(told.starts_with("HTTP/1.1 422"), "{told}");
        assert!(told.contains("The upload stopped"), "{told}");
        nothing_stayed(&serve, &data);
    }
    let added = Form::tiny("after").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
}

/// The engine is asked for its list after the model is proven; an answer that
/// does not come must not turn a kept model into a failure.
#[cfg(unix)]
#[test]
fn a_model_that_is_kept_is_answered_for_though_the_list_does_not_come() {
    let (root, data) = folder();
    let engine = lagging_engine(root.path(), "list", &root.path().join("done"));
    let mut command = command(&data, free_port());
    command.arg("--engine").arg(engine);
    let serve = Serve::spawn(command);
    serve.wait_for("running");
    serve.fetch("/api/models");
    let added = Form::tiny("Kept one").send(&serve);
    assert_eq!(added.status, 201, "{}", added.body);
    let added = added.json();
    assert_eq!(added["id"], "kept-one", "{added}");
    assert_eq!(added["name"], "Kept one");
    assert_eq!(added["state"], "ready");
    assert_eq!(added["source"], "user");
    assert_eq!(added["size_bytes"], TINY.len());
    assert_eq!(listed_on_disk(&data.join("models")), ["kept-one"]);
}

#[test]
fn with_no_place_to_load_the_file_is_not_taken() {
    let (_root, data) = folder();
    add_tiny_model(&data);
    std::fs::write(data.join("settings.json"), r#"{"max_loaded_models": 1}"#).unwrap();
    let serve = Serve::with_engine(&data);
    serve.load_tiny();
    let form = Form::tiny("more");
    let open = form.begin(&serve, 400);
    std::thread::sleep(Duration::from_millis(500));
    let models = data.join("models");
    assert_eq!(files(&models), ["tiny/asset.bin", "tiny/manifest.json"]);
    let told = finish(open, &form, 400);
    assert!(told.starts_with("HTTP/1.1 422"), "{told}");
    assert!(told.contains("Unload one"), "{told}");
    assert_eq!(listed_on_disk(&models), ["tiny"]);
}
