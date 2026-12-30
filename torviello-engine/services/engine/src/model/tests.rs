// Copyright (c) 2026 Torviello.
use super::{
    ModelRecord, ModelRegistry, activation_requires_checksum, download_url, sha256_hex,
    valid_model_id, valid_sha256, validate_model_id, verify_integrity,
};
use crate::api::classify::prep::ResizeFilter;
use crate::auth::Principal;
use crate::error::AppError;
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
        image_mean: Vec::new(),
        image_std: Vec::new(),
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
fn load_entry(keys: &str) -> Result<ModelRegistry, AppError> {
    let root = std::env::temp_dir().join(format!("torviello-model-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp");
    let path = root.join("registry.toml");
    let entry = format!(
        "[[models]]\nid = \"demo\"\nversion = \"1.0.0\"\ncontent_hash = \"sha256:{}\"\n\
         source_url = \"https://models.example/m.onnx\"\ninput_height = 224\ninput_width = 224\n{keys}\n",
        "a".repeat(64)
    );
    std::fs::write(&path, entry).expect("write");
    let loaded = ModelRegistry::from_path(&path);
    std::fs::remove_dir_all(root).expect("cleanup");
    loaded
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

    for keys in [
        "resize_shorter = 224",
        "resize_shorter = 4096",
        "task = \"detection\"\nresize_shorter = 0\nresize_filter = \"bicubic\"",
    ] {
        assert!(load_entry(keys).is_ok(), "{keys}");
    }
}

#[test]
fn an_image_preparation_that_cannot_be_applied_is_refused() {
    let with = |mean: &str, std: &str| format!("image_mean = {mean}\nimage_std = {std}");
    let good = "[0.5, 0.5, 0.5]";
    for keys in [
        "resize_shorter = 223".to_owned(),
        "resize_shorter = 4097".to_owned(),
        "resize_shorter = 256\ninput_width = 300".to_owned(),
        "task = \"detection\"\nresize_shorter = 256".to_owned(),
        "resize_filter = \"lanczos\"".to_owned(),
        format!("image_mean = {good}"),
        format!("image_std = {good}"),
        with("[0.5]", good),
        with(good, "[0.5, 0.5]"),
        with(good, "[0.5, 0.0, 0.5]"),
        with(good, "[0.5, -0.5, 0.5]"),
        with(good, "[0.5, nan, 0.5]"),
        with(good, "[0.5, inf, 0.5]"),
        with("[0.5, nan, 0.5]", good),
        with("[0.5, -inf, 0.5]", good),
    ] {
        assert!(
            matches!(load_entry(&keys), Err(AppError::InvalidInput)),
            "{keys}"
        );
    }
}
