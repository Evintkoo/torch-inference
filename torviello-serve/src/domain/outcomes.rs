// Copyright (c) 2026 Torviello.
//! What became of downloads and loads, which the engine's list does not say
//! once the engine that saw them is gone, or does not say at all.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub struct Outcomes {
    /// Downloads under way, and the model folder each writes to.
    running: BTreeMap<String, PathBuf>,
    interrupted: BTreeSet<String>,
    load_errors: BTreeMap<String, String>,
}

impl Outcomes {
    /// `false` when this download was already known.
    pub fn download_started(&mut self, id: &str, folder: &Path) -> bool {
        self.interrupted.remove(id);
        let known = self.running.insert(id.to_owned(), folder.to_path_buf());
        known.is_none()
    }

    /// Cancelled, refused, failed with the engine's own word, or the model
    /// deleted.
    pub fn download_over(&mut self, id: &str) {
        self.running.remove(id);
        self.interrupted.remove(id);
    }

    pub fn load_failed(&mut self, id: &str, code: &str) {
        self.load_errors.insert(id.to_owned(), code.to_owned());
    }

    /// The engine is gone, and with it every download that had not ended: those
    /// that `installed` does not find on disk, to be said so.
    pub fn engine_gone(&mut self, installed: impl Fn(&Path, &str) -> bool) -> Vec<String> {
        self.load_errors.clear();
        let lost: Vec<String> = std::mem::take(&mut self.running)
            .into_iter()
            .filter(|(id, folder)| !installed(folder, id))
            .map(|(id, _)| id)
            .collect();
        self.interrupted.extend(lost.iter().cloned());
        lost
    }

    #[must_use]
    pub fn interrupted(&self, id: &str) -> bool {
        self.interrupted.contains(id)
    }

    #[must_use]
    pub fn load_error(&self, id: &str) -> Option<&str> {
        self.load_errors.get(id).map(String::as_str)
    }
}
