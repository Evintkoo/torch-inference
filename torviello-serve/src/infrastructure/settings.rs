// Copyright (c) 2026 Torviello.
//! The settings in the data folder, and which of them are in use. The file is
//! written whole or not at all.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value};

use super::paths;
use crate::domain::settings::{Values, Wrong, check};

const FILE: &str = "settings.json";
const NEW: &str = "settings.json.new";
const BROKEN: &str = "settings.json.broken";

struct Held {
    saved: Values,
    /// What the engine that is starting was given.
    starting: Values,
    active: Values,
}

/// What was wrong with the settings file when it was opened.
pub enum Problem {
    /// Not an object of settings: set aside, and the first values are used.
    Unreadable,
    /// The settings named were refused, and `unknown` more have no such name;
    /// the others are used.
    Partly {
        refused: Vec<String>,
        unknown: usize,
    },
}

pub struct Store {
    data: PathBuf,
    held: Mutex<Held>,
    /// One save at a time: they share the file written aside.
    writing: Mutex<()>,
}

/// Why nothing was saved.
pub enum Unsaved {
    Refused(Wrong),
    NotWritten,
}

/// What the file holds, over the first values: a setting it lacks, or holds a
/// value it cannot take, keeps its first value. `None` when the file is not an
/// object.
fn read(text: &[u8], first: &Values) -> Option<(Values, Option<Problem>)> {
    let given: Map<String, Value> = serde_json::from_slice(text).ok()?;
    let mut whole = serde_json::to_value(first).ok()?.as_object()?.clone();
    let mut refused = Vec::new();
    let mut unknown = 0;
    for (name, value) in given {
        let Some(before) = whole.get(&name).cloned() else {
            unknown += 1;
            continue;
        };
        whole.insert(name.clone(), value);
        // One setting at a time, so that what is wrong is this one's.
        if check(&whole).is_err_and(|wrong| wrong.contains_key(&name)) {
            whole.insert(name.clone(), before);
            refused.push(name);
        }
    }
    let values = serde_json::from_value(Value::Object(whole)).ok()?;
    let problem = (!refused.is_empty() || unknown > 0).then(|| {
        refused.sort();
        Problem::Partly { refused, unknown }
    });
    Some((values, problem))
}

/// The folder is there, or is made now, and takes a file. The file tried with
/// is a new one: what is in the folder, a link included, is not touched.
pub(super) fn usable(folder: &Path) -> io::Result<()> {
    paths::create_private(folder)?;
    let mut bytes = [0_u8; 8];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let name = format!(".serve-probe-{:016x}", u64::from_le_bytes(bytes));
    let probe = folder.join(name);
    File::create_new(&probe)?;
    fs::remove_file(probe)
}

fn write(data: &Path, values: &Values) -> io::Result<()> {
    let text = serde_json::to_vec(values)?;
    let new = data.join(NEW);
    let mut file = File::create(&new)?;
    file.write_all(&text)?;
    file.sync_all()?;
    fs::rename(new, data.join(FILE))
}

impl Store {
    /// The settings of `data`, with `port` where none was saved, and what was
    /// wrong with the file.
    #[must_use]
    pub fn open(data: &Path, port: u16) -> (Self, Option<Problem>) {
        let data = std::path::absolute(data).unwrap_or_else(|_| data.to_path_buf());
        let models = data.join("models").to_string_lossy().into_owned();
        let first = Values::first(models, port);
        let path = data.join(FILE);
        let (values, problem) = match fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => (first, None),
            found => {
                if let Some(read) = found.ok().and_then(|text| read(&text, &first)) {
                    read
                } else {
                    // Kept for the person; the next save writes a new one.
                    let _ = fs::rename(&path, data.join(BROKEN));
                    (first, Some(Problem::Unreadable))
                }
            }
        };
        let held = Held {
            saved: values.clone(),
            starting: values.clone(),
            active: values,
        };
        let store = Self {
            data,
            held: Mutex::new(held),
            writing: Mutex::default(),
        };
        (store, problem)
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn saved(&self) -> Values {
        self.held().saved.clone()
    }

    #[must_use]
    pub fn active(&self) -> Values {
        self.held().active.clone()
    }

    /// The model folder in use.
    #[must_use]
    pub fn models(&self) -> PathBuf {
        PathBuf::from(&self.held().active.model_dir)
    }

    /// The port Serve listens on, which is in use until it ends.
    pub fn listening(&self, port: u16) {
        self.held().active.port = port;
    }

    /// The saved values, for an engine that starts now.
    pub fn take_up(&self) -> Values {
        let mut held = self.held();
        held.starting = Values {
            port: held.active.port,
            ..held.saved.clone()
        };
        held.starting.clone()
    }

    /// The engine that started last is ready: what it was given is in use.
    pub fn in_use(&self) {
        let mut held = self.held();
        held.active = held.starting.clone();
    }

    /// Saves all of `given`, or nothing.
    ///
    /// # Errors
    /// What is wrong with each field, or that the file could not be written.
    pub fn save(&self, given: &Map<String, Value>) -> Result<(), Unsaved> {
        let values = check(given).map_err(Unsaved::Refused)?;
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        // Only a new folder is tried: one that cannot be reached for now does
        // not hold back the other settings.
        if values.model_dir != self.held().saved.model_dir {
            usable(Path::new(&values.model_dir)).map_err(|_| {
                let why = "This folder cannot be made or written to.".to_owned();
                Unsaved::Refused(Wrong::from([("model_dir".to_owned(), why)]))
            })?;
        }
        write(&self.data, &values).map_err(|_| Unsaved::NotWritten)?;
        self.held().saved = values;
        Ok(())
    }
}
