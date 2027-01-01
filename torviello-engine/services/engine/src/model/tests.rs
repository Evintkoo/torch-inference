// Copyright (c) 2026 Torviello.
use super::{
    ModelRecord, ModelRegistry, Origin, activation_requires_checksum, download_url,
    image_prep_refusal, refusal, sha256_hex, valid_model_id, valid_sha256, validate_model_id,
    verify_integrity,
};
use crate::api::classify::prep::Resample;
use crate::api::classify::prep::ResizeFilter;
use crate::auth::Principal;
use crate::error::AppError;
use crate::runtime::DetectorOutput;
use crate::runtime::test_support::capture;
use std::path::Path;

fn principal() -> Principal {
    Principal {
        subject: "subject".to_owned(),
        roles: vec!["admin".to_owned()],
        scopes: Vec::new(),
        actor: "operator".to_owned(),
        org_id: None,
        jti: None,
    }
}

fn record(id: &str) -> ModelRecord {
    ModelRecord {
        id: id.to_owned(),
        version: "1.0.0".to_owned(),
        content_hash: format!("sha256:{}", "a".repeat(64)),
        source_url: "https://models.example/model.pt".to_owned(),
        display_name: None,
        task: "classification".to_owned(),
        format: "torchscript".to_owned(),
        size_bytes: 1,
        description: None,
        license: None,
        backend_requirements: Vec::new(),
        labels: vec!["demo".to_owned()],
        input_channels: 3,
        input_height: 224,
        input_width: 224,
        sample_rate: 16_000,
        language: None,
        resize_shorter: 0,
        resize_filter: ResizeFilter::Triangle,
        resample: None,
        image_mean: Vec::new(),
        image_std: Vec::new(),
        detector_output: None,
    }
}

#[test]
fn rejects_traversal_and_short_digests() {
    assert!(!valid_model_id("../model"));
    assert!(!valid_model_id("model/name"));
    assert!(valid_model_id("engine-demo-classifier"));
    assert!(!valid_sha256("sha256:abc"));
    assert!(valid_sha256(&format!("sha256:{}", "a".repeat(64))));
}

#[test]
fn empty_registry_has_no_models() {
    assert!(ModelRegistry::default().is_empty());
}

#[test]
fn registry_crud_emits_audit_events() {
    let mut registry = ModelRegistry::default();
    let created = registry
        .register(&principal(), record("demo"))
        .expect("register");
    assert_eq!(created.action, "register");
    assert_eq!(created.actor, "operator");
    assert_eq!(registry.all().len(), 1);
    assert_eq!(registry.find("demo").expect("found").version, "1.0.0");

    let mut updated = record("demo");
    updated.version = "2.0.0".to_owned();
    let event = registry.update(&principal(), updated).expect("update");
    assert_eq!(event.action, "update");
    assert_eq!(registry.find("demo").expect("found").version, "2.0.0");

    let event = registry.delete(&principal(), "demo").expect("delete");
    assert_eq!(event.action, "delete");
    assert!(registry.is_empty());
}

#[test]
fn registry_rejects_duplicates_and_missing_records() {
    let mut registry = ModelRegistry::default();
    registry
        .register(&principal(), record("demo"))
        .expect("register");
    assert!(matches!(
        registry.register(&principal(), record("demo")),
        Err(AppError::InvalidInput)
    ));
    assert!(matches!(
        registry.update(&principal(), record("missing")),
        Err(AppError::NotFound)
    ));
    assert!(matches!(
        registry.delete(&principal(), "missing"),
        Err(AppError::NotFound)
    ));
}

#[test]
fn registry_validation_covers_bounds_and_duplicates() {
    let mut registry = ModelRegistry::default();

    let mut invalid = record("demo");
    invalid.content_hash = "sha256:short".to_owned();
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.input_channels = 0;
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.input_height = 0;
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.input_width = 4097;
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.labels = vec!["demo".to_owned(), "demo".to_owned()];
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.labels = vec![String::new()];
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.labels = (0..1025).map(|index| format!("l{index}")).collect();
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));

    let mut invalid = record("demo");
    invalid.source_url = "http://models.example/model.pt".to_owned();
    assert!(matches!(
        registry.register(&principal(), invalid),
        Err(AppError::InvalidInput)
    ));
}

#[test]
fn registry_file_loads_defaults_and_rejects_duplicates() {
    let root = std::env::temp_dir().join(format!("torviello-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let path = root.join("registry.toml");
    std::fs::write(
        &path,
        format!(
            r#"
[[models]]
id = "demo"
version = "1.0.0"
content_hash = "sha256:{}"
source_url = "https://models.example/model.pt"
"#,
            "a".repeat(64)
        ),
    )
    .expect("write");
    let registry = ModelRegistry::from_path(&path).expect("load");
    let model = registry.find("demo").expect("model");
    assert_eq!(model.task, "classification");
    assert_eq!(model.format, "torchscript");
    assert_eq!(model.input_channels, 3);
    assert_eq!(model.input_height, 32);
    assert_eq!(model.input_width, 32);

    std::fs::write(
        &path,
        format!(
            r#"
[[models]]
id = "demo"
version = "1.0.0"
content_hash = "sha256:{digest}"
source_url = "https://models.example/model.pt"

[[models]]
id = "demo"
version = "2.0.0"
content_hash = "sha256:{digest}"
source_url = "https://models.example/model.pt"
"#,
            digest = "a".repeat(64)
        ),
    )
    .expect("write");
    assert!(matches!(
        ModelRegistry::from_path(&path),
        Err(AppError::InvalidInput)
    ));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn registry_missing_or_malformed_files_fail() {
    assert!(matches!(
        ModelRegistry::from_path(Path::new("/does/not/exist.toml")),
        Err(AppError::InvalidInput)
    ));
    let root = std::env::temp_dir().join(format!("torviello-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let path = root.join("registry.toml");
    std::fs::write(&path, "not = [valid").expect("write");
    assert!(matches!(
        ModelRegistry::from_path(&path),
        Err(AppError::InvalidInput)
    ));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn model_ids_uuids_and_integrity_are_bounded() {
    assert!(validate_model_id("demo-1").is_ok());
    assert!(matches!(
        validate_model_id(""),
        Err(AppError::InvalidModelName)
    ));
    assert!(matches!(
        validate_model_id(&"a".repeat(129)),
        Err(AppError::InvalidModelName)
    ));
    assert!(matches!(
        validate_model_id("-demo"),
        Err(AppError::InvalidModelName)
    ));
    assert!(download_url("https://models.example/a.pt").is_ok());
    assert!(matches!(
        download_url("http://models.example/a.pt"),
        Err(AppError::InvalidInput)
    ));
    let digest = sha256_hex(b"model");
    verify_integrity(&digest, b"model").expect("match");
    assert!(matches!(
        verify_integrity(&digest, b"other"),
        Err(AppError::Forbidden)
    ));
    assert!(activation_requires_checksum(&record("demo")));
    let mut unsigned = record("demo");
    unsigned.content_hash = "sumhash:abc".to_owned();
    assert!(!activation_requires_checksum(&unsigned));
}

/// One registry file with one model; `keys` are added to the entry.
fn load_sized(height: u32, width: u32, keys: &str) -> Result<ModelRegistry, AppError> {
    let root = std::env::temp_dir().join(format!("torviello-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let path = root.join("registry.toml");
    let entry = format!(
        "[[models]]\nid = \"demo\"\nversion = \"1.0.0\"\ncontent_hash = \"sha256:{}\"\n\
         source_url = \"https://models.example/m.onnx\"\ninput_height = {height}\n\
         input_width = {width}\n{keys}\n",
        "a".repeat(64)
    );
    std::fs::write(&path, entry).expect("write");
    let loaded = ModelRegistry::from_path(&path);
    std::fs::remove_dir_all(root).expect("cleanup");
    loaded
}

fn load_entry(keys: &str) -> Result<ModelRegistry, AppError> {
    load_sized(224, 224, keys)
}

/// The entry is refused and the one event says which model and why.
fn assert_refused(height: u32, width: u32, keys: &str, reason: &str) {
    let (loaded, events) = capture(|| load_sized(height, width, keys));
    assert!(matches!(loaded, Err(AppError::InvalidInput)), "{keys}");
    assert_eq!(events.len(), 1, "{keys}: {events:?}");
    assert_eq!(events[0]["level"], "ERROR");
    assert_eq!(events[0]["fields"]["event"], "registry_entry_refused");
    assert_eq!(events[0]["fields"]["model_id"], "demo");
    assert_eq!(events[0]["fields"]["reason"], reason, "{keys}");
}

#[test]
fn the_image_preparation_keys_are_read_from_the_registry() {
    let plain = load_entry("").expect("plain");
    let model = plain.find("demo").expect("model");
    assert_eq!(
        (model.resize_shorter, model.resize_filter),
        (0, ResizeFilter::Triangle)
    );
    assert!(model.image_mean.is_empty() && model.image_std.is_empty());

    let keys = "resize_shorter = 256\nresize_filter = \"bicubic\"\n\
                image_mean = [0.485, 0.456, 0.406]\nimage_std = [0.229, 0.224, 0.225]";
    let full = load_entry(keys).expect("full");
    let model = full.find("demo").expect("model");
    assert_eq!(
        (model.resize_shorter, model.resize_filter),
        (256, ResizeFilter::Bicubic)
    );
    assert_eq!(model.image_mean, [0.485, 0.456, 0.406]);
    assert_eq!(model.image_std, [0.229, 0.224, 0.225]);
    assert_eq!(image_prep_refusal(model), None);

    for keys in [
        "resize_shorter = 224",
        "resize_shorter = 4096",
        "task = \"detection\"\nresize_shorter = 0\nresize_filter = \"bicubic\"",
    ] {
        assert!(load_entry(keys).is_ok(), "{keys}");
    }
    for (height, width) in [(224, 300), (300, 224)] {
        assert!(load_sized(height, width, "resize_shorter = 300").is_ok());
    }
}

#[test]
fn an_image_preparation_that_cannot_be_applied_is_refused_with_its_reason() {
    const SIDE: &str = "resize_shorter must be 0, or from the larger input side up to 4096";
    const DETECTION: &str =
        "resize_shorter must be 0 for a detection model: a crop would move its boxes";
    const PAIR: &str = "image_mean and image_std must be given together";
    const MEAN_LENGTH: &str = "image_mean must have one value per input channel";
    const STD_LENGTH: &str = "image_std must have one value per input channel";
    const MEAN: &str = "image_mean must be finite";
    const STD: &str = "image_std must be greater than zero";
    let with = |mean: &str, std: &str| format!("image_mean = {mean}\nimage_std = {std}");
    let good = "[0.5, 0.5, 0.5]";
    for (keys, reason) in [
        ("resize_shorter = 223".to_owned(), SIDE),
        ("resize_shorter = 4097".to_owned(), SIDE),
        (
            "task = \"detection\"\nresize_shorter = 256".to_owned(),
            DETECTION,
        ),
        (format!("image_mean = {good}"), PAIR),
        (format!("image_std = {good}"), PAIR),
        (with("[0.5]", good), MEAN_LENGTH),
        (with(good, "[0.5, 0.5]"), STD_LENGTH),
        (with(good, "[0.5, 0.0, 0.5]"), STD),
        (with(good, "[0.5, -0.5, 0.5]"), STD),
        (with(good, "[0.5, nan, 0.5]"), STD),
        (with(good, "[0.5, inf, 0.5]"), STD),
        (with("[0.5, nan, 0.5]", good), MEAN),
        (with("[0.5, -inf, 0.5]", good), MEAN),
    ] {
        assert_refused(224, 224, &keys, reason);
    }
    // The larger of the two sides decides, whichever it is.
    for (height, width) in [(224, 300), (300, 224)] {
        assert_refused(height, width, "resize_shorter = 256", SIDE);
    }
}

#[test]
fn detector_output_is_read_and_refused_where_it_cannot_apply() {
    const TASK: &str = "detector_output must be left out unless task is \"detection\"";
    const FORMAT: &str = "detector_output = \"detr\" needs format = \"onnx\"";
    const ONNX: &str = "task = \"detection\"\nformat = \"onnx\"\n";
    for (keys, output) in [
        ("task = \"detection\"".to_owned(), None),
        (
            "task = \"detection\"\ndetector_output = \"rows\"".to_owned(),
            Some(DetectorOutput::Rows),
        ),
        (
            format!("{ONNX}detector_output = \"detr\""),
            Some(DetectorOutput::Detr),
        ),
    ] {
        let loaded = load_entry(&keys).expect("loads");
        assert_eq!(loaded.find("demo").expect("model").detector_output, output);
    }
    for (keys, reason) in [
        ("detector_output = \"rows\"", TASK),
        ("format = \"onnx\"\ndetector_output = \"detr\"", TASK),
        ("task = \"detection\"\ndetector_output = \"detr\"", FORMAT),
        (
            "task = \"detection\"\nformat = \"torchscript\"\ndetector_output = \"detr\"",
            FORMAT,
        ),
    ] {
        assert_refused(224, 224, keys, reason);
    }
}

/// A value that does not parse has no entry to name, so the event gives the line.
#[test]
fn a_registry_that_cannot_be_parsed_says_why_and_where() {
    for (keys, reason) in [
        (
            "resize_filter = \"lanczos\"",
            "unknown variant `lanczos`, expected `triangle` or `bicubic`",
        ),
        (
            "resample = \"lanczos\"",
            "unknown variant `lanczos`, expected `pillow`",
        ),
        (
            "detector_output = \"boxes\"",
            "unknown variant `boxes`, expected `rows` or `detr`",
        ),
        (
            "resize_shorter = -1",
            "invalid value: integer `-1`, expected u32",
        ),
    ] {
        let (loaded, events) = capture(|| load_entry(keys));
        assert!(matches!(loaded, Err(AppError::InvalidInput)), "{keys}");
        assert_eq!(events.len(), 1, "{keys}: {events:?}");
        assert_eq!(events[0]["level"], "ERROR");
        assert_eq!(events[0]["fields"]["event"], "registry_unreadable");
        assert_eq!(events[0]["fields"]["reason"], reason, "{keys}");
        assert_eq!(events[0]["fields"]["line"], 8, "{keys}");
        let logged = events[0].to_string();
        assert!(!logged.contains("models.example"), "{logged}");
    }
}

#[test]
fn resample_pillow_is_read_and_only_for_one_or_three_channels() {
    const CHANNELS: &str = "resample = \"pillow\" needs input_channels 1 or 3";
    let model = load_entry("resample = \"pillow\"").expect("loads");
    let model = model.find("demo").expect("entry");
    assert_eq!(model.resample, Some(Resample::Pillow));
    for channels in [2, 4] {
        let keys = format!("resample = \"pillow\"\ninput_channels = {channels}");
        assert_refused(224, 224, &keys, CHANNELS);
    }
}

/// Windows keeps no folder under a device name, with or without an ending, and
/// drops a trailing dot. An added model gets its folder from its id.
#[test]
fn an_added_model_cannot_take_a_name_windows_cannot_keep() {
    let refused = |id: &str, origin| {
        let mut model = record(id);
        if origin == Origin::User {
            model.source_url.clear();
        }
        refusal(&model, origin)
    };
    for id in [
        "con",
        "PRN",
        "Aux",
        "nul.onnx",
        "com0",
        "COM9",
        "lpt1.v2.bin",
        "model.",
    ] {
        let why = refused(id, Origin::User).expect(id);
        assert!(why.contains("Windows"), "{id}: {why}");
        // A shipped entry is the operator's own and is left as it is.
        assert_eq!(refused(id, Origin::Shipped), None, "{id}");
    }
    for id in ["console", "com10", "lpt", "nul-1", "a.con", "m.v2", "null"] {
        assert_eq!(refused(id, Origin::User), None, "{id}");
    }
}

#[test]
fn an_entry_without_a_task_or_a_format_is_refused() {
    for (task, format, why) in [("", "onnx", "task"), ("stt", "", "format")] {
        let mut model = record("demo");
        (model.task, model.format) = (task.to_owned(), format.to_owned());
        let refused = refusal(&model, Origin::Shipped).expect(why);
        assert_eq!(refused, format!("{why} must not be empty"));
    }
}
