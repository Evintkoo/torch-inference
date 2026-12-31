// Copyright (c) 2026 Torviello.

use torviello_serve::infrastructure::inventory::installed;

#[test]
fn a_model_is_on_disk_when_its_file_is_there_and_whole() {
    let data = tempfile::tempdir().unwrap();
    let models = data.path().join("models");
    let model = models.join("m");
    std::fs::create_dir_all(&model).unwrap();
    assert!(!installed(&models, "m", None));
    std::fs::write(model.join("manifest.json"), r#"{"size_bytes":3}"#).unwrap();
    assert!(!installed(&models, "m", None), "no file");
    std::fs::write(model.join("asset.bin"), "ab").unwrap();
    assert!(!installed(&models, "m", None), "cut");
    std::fs::write(model.join("asset.bin"), "abc").unwrap();
    assert!(installed(&models, "m", None));
    assert!(installed(&models, "m", Some(3)));
    assert!(!installed(&models, "m", Some(4)), "not the catalog's size");
}
