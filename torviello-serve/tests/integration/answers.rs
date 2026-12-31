// Copyright (c) 2026 Torviello.
//! What the real server answers, held against a recording of it. The page's
//! tests read the recording and hold it against the contract and against what
//! the page accepts (`web/tests/unit/recorded.test.ts`), so a field that starts
//! to be `null`, or appears, cannot pass both unnoticed.
//! `TORVIELLO_RECORD_ANSWERS=1` writes the recording anew.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::support::{
    FORM, Serve, add_tiny_model, call, classify_body, command, folder, free_port, png,
};

const RECORDED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/answers.json");
/// `null` or not by the computer the test runs on.
const BY_MACHINE: [&str; 10] = [
    "status.engine.device",
    "status.engine.memory_bytes",
    "models.disk_free_bytes",
    "models.computer_memory_bytes",
    "models.available_memory_bytes",
    "activity.points[].memory_bytes",
    "activity.points[].queue",
    "logs.lines[].event",
    "settings.settings.neural_engine",
    "settings.active.neural_engine",
];

type Answers = BTreeMap<String, Vec<Value>>;

/// The fields of every object, and every place that holds `null`.
#[derive(Default)]
struct Seen {
    fields: BTreeMap<String, BTreeSet<String>>,
    nulls: BTreeSet<String>,
}

impl Seen {
    fn walk(&mut self, at: &str, value: &Value) {
        match value {
            Value::Null => {
                self.nulls.insert(at.to_owned());
            }
            Value::Array(all) => {
                for one in all {
                    self.walk(&format!("{at}[]"), one);
                }
            }
            Value::Object(fields) => {
                let names = fields.keys().cloned().collect::<BTreeSet<_>>();
                self.fields.entry(at.to_owned()).or_default().extend(names);
                for (name, value) in fields {
                    self.walk(&format!("{at}.{name}"), value);
                }
            }
            _ => {}
        }
    }

    fn of(answers: &Answers) -> Self {
        let mut seen = Self::default();
        for (name, all) in answers {
            for one in all {
                seen.walk(name, one);
            }
        }
        seen
    }
}

/// One element of each kind is enough, and nothing of this computer is kept.
fn kept(value: &Value) -> Value {
    match value {
        Value::Array(all) => {
            let mut kinds = BTreeSet::new();
            let new = all.iter().filter(|one| {
                let mut seen = Seen::default();
                seen.walk("", one);
                let words = ["level", "task", "state", "source"].map(|name| one[name].clone());
                kinds.insert(format!("{:?}{words:?}", seen.nulls))
            });
            Value::Array(new.map(kept).collect())
        }
        Value::Object(fields) => {
            let fields = fields.iter().map(|(name, value)| {
                let value = match (name.as_str(), value) {
                    ("model_dir", _) => json!("/models"),
                    ("text", Value::String(_)) => json!("a line of the engine"),
                    _ => kept(value),
                };
                (name.clone(), value)
            });
            Value::Object(fields.collect::<Map<_, _>>())
        }
        other => other.clone(),
    }
}

fn add(answers: &mut Answers, serve: &Serve, name: &str, path: &str) {
    let answer = serve.fetch(path);
    answers.entry(name.to_owned()).or_default().push(answer);
}

fn all_of_them(answers: &mut Answers, serve: &Serve) {
    for (name, path) in [
        ("status", "/api/status"),
        ("models", "/api/models"),
        ("requests", "/api/requests"),
        ("activity", "/api/activity?minutes=60"),
        ("logs", "/api/logs?level=debug"),
        ("settings", "/api/settings"),
    ] {
        add(answers, serve, name, path);
    }
}

/// A server with a loaded model, one that cannot be loaded, an answered
/// request and refused ones; and one without an engine.
fn answers() -> Answers {
    let mut answers = Answers::new();
    let (_root, data) = folder();
    add_tiny_model(&data);
    let serve = Serve::with_engine(&data);
    serve.wait_for("running");
    serve.load_tiny();
    assert_eq!(serve.classify_tiny().status, 200);
    let unnamed = classify_body("", &png(16, 0));
    assert!(serve.submit("/engine/classify", FORM, &unnamed).status >= 400);
    // No form at all: refused without a model being named.
    assert!(serve.submit("/engine/classify", "text/plain", b"x").status >= 400);
    // Over the limit: Serve refuses it itself, so it has no id either.
    let large = vec![0; 33 << 20];
    assert_eq!(serve.submit("/engine/classify", FORM, &large).status, 413);
    all_of_them(&mut answers, &serve);
    drop(serve);

    let (_root, data) = folder();
    add_tiny_model(&data);
    std::fs::write(data.join("models/tiny/asset.bin"), b"changed").unwrap();
    let serve = Serve::with_engine(&data);
    serve.wait_for("running");
    let load = call(serve.port, "POST", "/engine/models/tiny/load", &[], b"");
    assert!(load.status >= 400, "{}", load.body);
    add(&mut answers, &serve, "models", "/api/models");
    drop(serve);

    let (_root, data) = folder();
    let mut start = command(&data, free_port());
    start.arg("--engine").arg(data.join("no-engine-here"));
    let serve = Serve::spawn(start);
    serve.wait_for("stopped");
    all_of_them(&mut answers, &serve);
    answers
}

#[test]
fn the_recorded_answers_are_what_the_server_answers() {
    let live = answers();
    if std::env::var_os("TORVIELLO_RECORD_ANSWERS").is_some() {
        let recorded: Answers = live
            .iter()
            .map(|(name, all)| {
                let all = kept(&Value::Array(all.clone()));
                (name.clone(), all.as_array().unwrap().clone())
            })
            .collect();
        let text = serde_json::to_string_pretty(&recorded).unwrap();
        std::fs::write(RECORDED, text + "\n").unwrap();
    }
    let recorded = std::fs::read_to_string(RECORDED).unwrap();
    let recorded = Seen::of(&serde_json::from_str(&recorded).unwrap());
    let live = Seen::of(&live);
    for (at, fields) in &live.fields {
        assert_eq!(recorded.fields.get(at), Some(fields), "the fields of {at}");
    }
    for at in &live.nulls {
        assert!(
            recorded.nulls.contains(at) || BY_MACHINE.contains(&at.as_str()),
            "{at} is null, which the recording never shows: record it anew"
        );
    }
}
