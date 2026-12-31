// Copyright (c) 2026 Torviello.
//! T-CAT-2 and T-CAT-3: what every catalog entry must carry.

use std::collections::BTreeSet;

use serde_json::Value;
use torviello_serve::domain::catalog::Catalog;

/// The engine's own list of the hosts it downloads from.
const ENGINE_HOSTS: &str =
    include_str!("../../../torviello-engine/services/engine/src/config/envvars.rs");

fn hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[test]
fn every_entry_is_whole_and_pinned() {
    let catalog = Catalog::load().unwrap();
    let ids: BTreeSet<&str> = catalog.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids.len(), catalog.models.len());
    for task in ["classification", "detection"] {
        assert!(
            catalog
                .models
                .iter()
                .any(|m| m.task == task && m.recommended),
            "no recommended {task}"
        );
    }
    for model in &catalog.models {
        let id = &model.id;
        assert!(
            !model.name.is_empty() && !model.description.is_empty(),
            "{id}"
        );
        assert!(!model.licence.name.is_empty(), "{id}");
        assert!(model.licence.url.starts_with("https://"), "{id}");
        assert!(hex(&model.revision, 40), "{id}: {}", model.revision);
        assert_eq!(model.files.len(), 1, "{id}: the engine takes one file");
        for file in &model.files {
            assert!(hex(&file.sha256, 64) && file.size_bytes > 0, "{id}");
        }
        assert!(model.memory_bytes.is_some_and(|bytes| bytes > 0), "{id}");
        assert!(model.measured_on.is_some(), "{id}");
    }
}

#[test]
fn imagenet_entries_name_a_thousand_different_things() {
    let catalog = Catalog::load().unwrap();
    let registry: toml::Table = toml::from_str(&catalog.engine_registry()).unwrap();
    let mut counted = [0, 0];
    for model in registry["models"].as_array().unwrap() {
        let labels: Vec<&str> = model["labels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|label| label.as_str().unwrap())
            .collect();
        let different: BTreeSet<&str> = labels.iter().copied().collect();
        assert_eq!(different.len(), labels.len());
        if model["task"].as_str() == Some("classification") {
            assert_eq!(labels.len(), 1000);
            assert!(different.contains("crane (bird)") && different.contains("crane (machine)"));
            counted[0] += 1;
        } else {
            assert_eq!(labels.len(), 80);
            assert_eq!(labels[0], "person");
            counted[1] += 1;
        }
    }
    assert!(counted[0] > 0 && counted[1] > 0, "{counted:?}");
}

#[test]
fn the_engine_may_fetch_every_address() {
    let catalog = Catalog::load().unwrap();
    // The hosts Hugging Face sends a download on to are under `hf.co`.
    for host in ["huggingface.co", "*.hf.co"] {
        assert!(ENGINE_HOSTS.contains(&format!("\"{host}\"")), "{host}");
    }
    for model in &catalog.models {
        let request: Value = serde_json::from_str(&catalog.download(&model.id).unwrap()).unwrap();
        let url = request["source"]["url"].as_str().unwrap();
        assert_eq!(request["source"]["scheme"], "https");
        let pinned = format!("/resolve/{}/", model.revision);
        assert!(
            url.starts_with("https://huggingface.co/") && url.contains(&pinned),
            "{url}"
        );
        assert_eq!(request["expected_digest"]["algorithm"], "sha256");
        assert_eq!(
            request["expected_digest"]["value"],
            model.files[0].sha256.as_str()
        );
    }
    assert_eq!(catalog.download("tiny"), None);
}
