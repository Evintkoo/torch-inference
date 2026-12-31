// Copyright (c) 2026 Torviello.
//! What the program offers has passed its check (FR-8). Needs no network and no
//! model: the newest `results.json` is held against the catalog as it is now.
//! The digests are those of `catalog/rules.py`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use torviello_serve::domain::catalog::Catalog;

const CATALOG: &str = include_str!("../../catalog/catalog.toml");
const PHOTOS: &str = include_str!("../../catalog/photos.txt");
const IMAGENET: &str = include_str!("../../catalog/labels/imagenet-1k.txt");
const COCO: &str = include_str!("../../catalog/labels/coco-80.txt");
const PHOTOS_NEEDED: usize = 20;
/// As `catalog/rules.py`: a run that allowed more proves nothing.
const T_SCORE: f64 = 0.02;
/// A classifier with the Neural Engine on, which computes in fp16.
const T_SCORE_NE: f64 = 0.03;

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut text, byte| {
            write!(text, "{byte:02x}").unwrap();
            text
        })
}

fn entry_digest(block: &str, labels: &str) -> String {
    let measured = ["memory_bytes", "speed_ms", "measured_on", "passed"];
    let kept: Vec<&str> = block
        .lines()
        .filter(|line| {
            !measured.iter().any(|name| {
                line.strip_prefix(name)
                    .is_some_and(|rest| rest.trim_start().starts_with('='))
            })
        })
        .collect();
    hex(format!("{}\n{labels}", kept.join("\n").trim_end()).as_bytes())
}

fn photos_digest(photos: &str) -> String {
    let listed: Vec<&str> = photos
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    hex(listed.join("\n").as_bytes())
}

/// Whether the run with the Neural Engine on counts: it answered, and passed.
fn neural(results: &Value, result: &Value) -> bool {
    let run = &result["neural_engine"];
    run["passed"] == true
        && run["backend"] == "coreml"
        && run["photos"]
            .as_array()
            .is_some_and(|photos| photos.len() >= PHOTOS_NEEDED)
        && results["t_score_ne"] == json!(T_SCORE_NE)
}

/// What keeps each entry the program offers from being offered.
fn gaps(catalog: &str, results: &Value, photos: &str) -> Vec<String> {
    let blocks: BTreeMap<&str, &str> = catalog
        .split("[[model]]\n")
        .skip(1)
        .filter_map(|block| {
            let id = block
                .lines()
                .find_map(|line| line.strip_prefix("id = \""))?;
            Some((id.strip_suffix('"')?, block))
        })
        .collect();
    let mut found = Vec::new();
    for entry in Catalog::parse(catalog).unwrap().offered().models {
        let id = entry.id.as_str();
        let block = blocks[id];
        let labels = if block.contains("labels = \"coco-80\"") {
            COCO
        } else {
            IMAGENET
        };
        let mut missing = Vec::new();
        if !entry.licence.url.starts_with("https://") {
            missing.push("licence link");
        }
        if !entry.files.iter().all(|file| file.sha256.len() == 64) {
            missing.push("sha256");
        }
        if entry.memory_bytes.is_none() || entry.measured_on.is_none() {
            missing.push("memory");
        }
        if entry.speed_ms.is_none() {
            missing.push("speed");
        }
        let result = results["results"]
            .as_array()
            .and_then(|all| all.iter().find(|result| result["id"] == id));
        if result.is_some_and(|result| {
            result["memory_bytes"] != json!(entry.memory_bytes)
                || result["speed_ms"] != json!(entry.speed_ms)
        }) {
            missing.push("measures as the run wrote them");
        }
        let checked = results["results"].as_array().is_some_and(|all| {
            all.iter().any(|result| {
                result["id"] == id
                    && result["passed"] == true
                    && result["entry_sha256"] == entry_digest(block, labels)
                    && result["photos"]
                        .as_array()
                        .is_some_and(|photos| photos.len() >= PHOTOS_NEEDED)
            })
        });
        if !checked
            || results["photos_sha256"] != photos_digest(photos)
            || results["t_score"] != json!(T_SCORE)
        {
            missing.push("passed check of this entry and these photos");
        }
        if entry.task == "classification" && !result.is_some_and(|result| neural(results, result)) {
            missing.push("passed check with the Neural Engine on");
        }
        if !missing.is_empty() {
            found.push(format!("{id}: {}", missing.join(", ")));
        }
    }
    found
}

fn newest_results() -> Value {
    let reports = Path::new(env!("CARGO_MANIFEST_DIR")).join("evaluations/reports");
    let mut found: Vec<_> = std::fs::read_dir(reports)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with("-catalog"))
        .map(|path| path.join("results.json"))
        .filter(|path| path.is_file())
        .collect();
    found.sort();
    found.last().map_or(Value::Null, |path| {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    })
}

#[test]
fn every_offered_entry_has_a_licence_digest_measures_and_a_passed_check() {
    assert_eq!(
        gaps(CATALOG, &newest_results(), PHOTOS),
        Vec::<String>::new()
    );
}

#[test]
fn the_digest_is_the_one_check_py_writes() {
    let entry = "id = \"a\"\nmemory_bytes = 1\nspeed_ms = 2.0\nmeasured_on = \"x\"\npassed = true\nname = \"n\"\n\n";
    assert_eq!(
        entry_digest(entry, "alpha\n"),
        "77e749103ae587649efe9b466db9a41c24450bdedd2e18c299fefc1282c9e005"
    );
}

/// A check that cannot fail proves nothing: one entry, whole, then with one
/// thing changed at a time.
#[test]
fn a_change_after_the_check_is_found() {
    let start = CATALOG.find("[[model]]\n").unwrap() + "[[model]]\n".len();
    let block = CATALOG[start..].split("[[model]]\n").next().unwrap();
    let kept: String = block
        .split_inclusive('\n')
        .filter(|line| {
            !["passed", "memory_bytes", "speed_ms", "measured_on"]
                .iter()
                .any(|name| line.starts_with(name))
        })
        .collect();
    let block =
        format!("passed = true\nmemory_bytes = 1\nspeed_ms = 2.0\nmeasured_on = \"here\"\n{kept}");
    let catalog = format!("[[model]]\n{block}");
    let id = Catalog::parse(&catalog).unwrap().models[0].id.clone();
    let photos = "a\tb\tc\td\n";
    let result = json!({
        "id": id, "passed": true, "entry_sha256": entry_digest(&block, IMAGENET),
        "photos": vec![0; PHOTOS_NEEDED], "memory_bytes": 1, "speed_ms": 2.0,
        "neural_engine": {"passed": true, "backend": "coreml", "photos": vec![0; PHOTOS_NEEDED]},
    });
    let results = json!({
        "t_score": T_SCORE, "t_score_ne": T_SCORE_NE,
        "photos_sha256": photos_digest(photos), "results": [result],
    });
    assert_eq!(gaps(&catalog, &results, photos), Vec::<String>::new());
    let other = catalog.replace("size = 224", "size = 225");
    assert_ne!(other, catalog);
    assert_eq!(gaps(&other, &results, photos).len(), 1);
    assert_eq!(gaps(&catalog, &results, "e\tf\tg\th\n").len(), 1);
    assert_eq!(gaps(&catalog, &Value::Null, photos).len(), 1);
    let mut looser = results.clone();
    looser["t_score"] = json!(0.5);
    assert_eq!(gaps(&catalog, &looser, photos).len(), 1);
    // A classifier needs the Neural Engine's answers too, from the Neural Engine.
    for (name, value) in [
        ("passed", json!(false)),
        ("backend", json!("cpu")),
        ("photos", json!([0])),
    ] {
        let mut other = results.clone();
        other["results"][0]["neural_engine"][name] = value;
        assert_eq!(gaps(&catalog, &other, photos).len(), 1, "{name}");
    }
    let mut none = results.clone();
    none["results"][0]["neural_engine"] = Value::Null;
    assert_eq!(gaps(&catalog, &none, photos).len(), 1);
    let mut looser = results.clone();
    looser["t_score_ne"] = json!(0.5);
    assert_eq!(gaps(&catalog, &looser, photos).len(), 1);
    let slow = catalog.replace("speed_ms = 2.0\n", "");
    assert_eq!(gaps(&slow, &results, photos).len(), 1);
    // A measured value that no run wrote.
    for (was, typed) in [
        ("speed_ms = 2.0\n", "speed_ms = 1.0\n"),
        ("memory_bytes = 1\n", "memory_bytes = 2\n"),
    ] {
        let edited = catalog.replace(was, typed);
        assert_ne!(edited, catalog);
        assert_eq!(gaps(&edited, &results, photos).len(), 1, "{typed}");
    }
}
