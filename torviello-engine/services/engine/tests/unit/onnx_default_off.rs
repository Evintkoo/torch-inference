// Copyright (c) 2026 Torviello.
//! T-ONNX-4: the ONNX Runtime dependency exists only behind the `onnx` feature,
//! so a default build never compiles, downloads or links it (ticket 0065, L2).
use toml::Value;

fn manifest() -> Value {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .expect("engine Cargo.toml");
    toml::from_str(&text).expect("valid TOML")
}

fn names(feature: &Value) -> Vec<&str> {
    feature
        .as_array()
        .expect("feature list")
        .iter()
        .filter_map(Value::as_str)
        .collect()
}

#[test]
fn t_onnx_4_ort_is_optional_and_no_default_feature_enables_it() {
    let manifest = manifest();
    let ort = &manifest["dependencies"]["ort"];
    assert_eq!(
        ort["optional"].as_bool(),
        Some(true),
        "ort must be optional"
    );
    let features = manifest["features"].as_table().expect("[features]");
    let enabling: Vec<&str> = features
        .iter()
        .filter(|(_, list)| names(list).iter().any(|item| item.contains("ort")))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(enabling, ["onnx"], "only the onnx feature may pull ort");
    for reachable in ["default", "full", "engine"] {
        let list = names(&features[reachable]);
        assert!(!list.contains(&"onnx"), "{reachable} must not enable onnx");
    }
}
