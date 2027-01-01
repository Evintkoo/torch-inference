// Copyright (c) 2026 Torviello.

use std::collections::{BTreeMap, BTreeSet};

use torviello_serve::domain::import::{Request, free_id, made_id};
use torviello_serve::infrastructure::sink::{Sink, fits};

fn taken(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn an_id_is_made_from_the_name_and_takes_no_other() {
    assert_eq!(free_id("My Cats é v1.5", &taken(&[])), "my-cats-v1-5");
    assert_eq!(free_id("Ünï ...", &taken(&[])), "n");
    assert_eq!(free_id("猫", &taken(&[])), "model");
    assert_eq!(free_id("Import", &taken(&[])), "import-2");
    assert_eq!(free_id("tiny", &taken(&["Tiny", "tiny-2"])), "tiny-3");
    assert_eq!(free_id(&"a".repeat(100), &taken(&[])), "a".repeat(64));
    assert!(made_id("tiny-3"));
    for id in ["", "..", "a/b", ".staging", "-a", "a.b"] {
        assert!(!made_id(id), "{id}");
    }
}

#[test]
fn missing_names_are_counted_only_up_to_the_engines_most() {
    let fields: BTreeMap<String, String> = [
        ("name", "m"),
        ("task", "classification"),
        ("size", "16"),
        ("preparation", r#"{"resize_shorter":0,"resize_filter":"triangle","image_mean":[],"image_std":[],"detector_output":null}"#),
        ("labels", ""),
    ]
    .iter()
    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
    .collect();
    let mut request = Request::read(&fields).unwrap();
    assert!(request.name_answers(Some(u64::MAX)).is_err());
    assert!(request.name_answers(None).is_err());
    assert_eq!(request.labels, Vec::<String>::new());
    request.name_answers(Some(2)).unwrap();
    assert_eq!(request.labels, ["Class 1", "Class 2"]);
}

#[tokio::test]
async fn an_upload_stops_at_the_limit() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("upload");
    let mut sink = Sink::create(&file, 8).await.unwrap();
    sink.push(b"12345678").await.unwrap();
    let refused = sink.push(b"9").await.unwrap_err();
    assert!(refused.detail().contains("larger than"), "{refused:?}");
    let mut sink = Sink::create(&file, 8).await.unwrap();
    sink.push(b"abc").await.unwrap();
    let (sha256, length) = sink.finish().await.unwrap();
    assert_eq!(length, 3);
    assert_eq!(
        sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[tokio::test]
async fn an_upload_that_would_fill_the_disk_does_not_fit() {
    let folder = tempfile::tempdir().unwrap();
    assert!(fits(folder.path(), 1).await);
    assert!(cfg!(windows) || !fits(folder.path(), u64::MAX / 2).await);
}

/// Windows gives these names to devices: no folder can have one.
#[test]
fn a_device_name_is_not_made_into_an_id() {
    use torviello_serve::domain::import::free_id;
    let none = std::collections::BTreeSet::new();
    for name in [
        "con", "CON", "prn", "aux", "nul", "com1", "com9", "lpt1", "lpt9",
    ] {
        let id = free_id(name, &none);
        assert_eq!(id, format!("{}-2", name.to_ascii_lowercase()), "{name}");
    }
    for name in ["console", "com10", "lpt0x", "my-con"] {
        assert_eq!(free_id(name, &none), name);
    }
}
