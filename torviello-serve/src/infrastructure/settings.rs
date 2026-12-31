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
    active: Values,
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

/// What the file holds, over the first values: a setting it lacks keeps its
/// first value.
fn read(text: &[u8], first: &Values) -> Option<Values> {
    let given: Map<String, Value> = serde_json::from_slice(text).ok()?;
    let mut whole = serde_json::to_value(first).ok()?.as_object()?.clone();
    whole.extend(given);
    check(&whole).ok()
}

/// The folder is there, or is made now, and takes a file.
fn usable(folder: &Path) -> io::Result<()> {
    paths::create_private(folder)?;
    let probe = folder.join(".serve-probe");
    File::create(&probe)?;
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
    /// The settings of `data`, with `port` where none was saved. A file that
    /// cannot be used is set aside, and then `true` comes with the first values.
    #[must_use]
    pub fn open(data: &Path, port: u16) -> (Self, bool) {
        let data = std::path::absolute(data).unwrap_or_else(|_| data.to_path_buf());
        let models = data.join("models").to_string_lossy().into_owned();
        let first = Values::first(models, port);
        let path = data.join(FILE);
        let (values, broken) = match fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => (first, false),
            found => {
                if let Some(saved) = found.ok().and_then(|text| read(&text, &first)) {
                    (saved, false)
                } else {
                    // Kept for the person; the next save writes a new one.
                    let _ = fs::rename(&path, data.join(BROKEN));
                    (first, true)
                }
            }
        };
        let held = Held {
            saved: values.clone(),
            active: values,
        };
        let store = Self {
            data,
            held: Mutex::new(held),
            writing: Mutex::default(),
        };
        (store, broken)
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

    /// The saved values come into use, for an engine that starts now.
    pub fn take_up(&self) -> Values {
        let mut held = self.held();
        held.active = Values {
            port: held.active.port,
            ..held.saved.clone()
        };
        held.active.clone()
    }

    /// Saves all of `given`, or nothing.
    ///
    /// # Errors
    /// What is wrong with each field, or that the file could not be written.
    pub fn save(&self, given: &Map<String, Value>) -> Result<(), Unsaved> {
        let values = check(given).map_err(Unsaved::Refused)?;
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        usable(Path::new(&values.model_dir)).map_err(|_| {
            let why = "This folder cannot be made or written to.".to_owned();
            Unsaved::Refused(Wrong::from([("model_dir".to_owned(), why)]))
        })?;
        write(&self.data, &values).map_err(|_| Unsaved::NotWritten)?;
        self.held().saved = values;
        Ok(())
    }
}
