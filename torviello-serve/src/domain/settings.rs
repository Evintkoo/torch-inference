// Copyright (c) 2026 Torviello.
//! What a person may set, and the values it may take.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Values {
    /// Where models are kept; an absolute path.
    pub model_dir: String,
    pub port: u16,
    /// `None` where the computer has none.
    pub neural_engine: Option<bool>,
    /// 0 lets the engine choose, here and for `threads`.
    pub sessions: u32,
    pub threads: u32,
    pub max_upload_mb: u64,
    /// 0 means no limit.
    pub max_loaded_models: u32,
}

/// The ranges offered. The engine refuses more than 16 sessions and 1,024
/// threads, and does not start with such a value; it has no ceiling of its own
/// for the others.
pub const LIMITS: [(&str, u64, u64); 5] = [
    ("port", 1024, 65_535),
    ("sessions", 0, 16),
    ("threads", 0, 1024),
    ("max_upload_mb", 1, 512),
    ("max_loaded_models", 0, 64),
];

const PATH_LIMIT: usize = 4096;

/// The ports from 1024 up that browsers refuse to open
/// (<https://fetch.spec.whatwg.org/#port-blocking>): a page saved there could
/// not be reached to undo it.
const BLOCKED_PORTS: [u16; 19] = [
    1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669,
    6679, 6697, 10080,
];

#[must_use]
pub fn browser_opens(port: u16) -> bool {
    !BLOCKED_PORTS.contains(&port)
}

/// What is wrong with each setting, by its name.
pub type Wrong = BTreeMap<String, String>;

#[must_use]
pub fn has_neural_engine() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
}

impl Values {
    /// What is used until something else is saved.
    #[must_use]
    pub fn first(model_dir: String, port: u16) -> Self {
        Self {
            model_dir,
            port,
            neural_engine: has_neural_engine().then_some(false),
            sessions: 0,
            threads: 0,
            max_upload_mb: 32,
            // Three models are in the catalog; the engine's own 2 stops at the third.
            max_loaded_models: 4,
        }
    }
}

#[must_use]
pub fn limits() -> Value {
    let named = LIMITS
        .iter()
        .map(|(name, min, max)| ((*name).to_owned(), json!({"min": min, "max": max})));
    Value::Object(named.collect())
}

fn folder(value: &Value) -> Result<(), &'static str> {
    match value.as_str() {
        Some(path) if path.len() <= PATH_LIMIT && !path.contains('\0') => {
            if Path::new(path).is_absolute() {
                Ok(())
            } else {
                Err("Enter the whole path of a folder.")
            }
        }
        _ => Err("Enter the whole path of a folder."),
    }
}

/// The settings `given` holds, when it has every one of them and nothing else,
/// each in its range. Whether the folder can be used is not asked here.
///
/// # Errors
/// What is wrong with each field.
pub fn check(given: &Map<String, Value>) -> Result<Values, Wrong> {
    let mut wrong = Wrong::new();
    let mut say = |name: &str, why: String| {
        wrong.insert(name.to_owned(), why);
    };
    let null = Value::Null;
    let value = |name: &str| given.get(name).unwrap_or(&null);
    for (name, min, max) in LIMITS {
        let fits = value(name)
            .as_u64()
            .is_some_and(|number| (min..=max).contains(&number));
        if !fits {
            say(name, format!("Enter a whole number from {min} to {max}."));
        }
    }
    let port = value("port")
        .as_u64()
        .and_then(|port| u16::try_from(port).ok());
    if port.is_some_and(|port| !browser_opens(port)) {
        say(
            "port",
            "Browsers do not open this port. Choose another one.".to_owned(),
        );
    }
    if let Err(why) = folder(value("model_dir")) {
        say("model_dir", why.to_owned());
    }
    let neural = value("neural_engine");
    if has_neural_engine() && !neural.is_boolean() {
        say("neural_engine", "Choose on or off.".to_owned());
    } else if !has_neural_engine() && !neural.is_null() {
        say("neural_engine", "This computer has none.".to_owned());
    }
    let known = serde_json::to_value(Values::first(String::new(), 0)).unwrap_or_default();
    for name in given.keys() {
        if known.get(name).is_none() {
            say(name, "Serve has no setting of this name.".to_owned());
        }
    }
    if !wrong.is_empty() {
        return Err(wrong);
    }
    serde_json::from_value(Value::Object(given.clone())).map_err(|_| {
        // Every field was looked at above.
        Wrong::from([("model_dir".to_owned(), "Unreadable settings.".to_owned())])
    })
}
