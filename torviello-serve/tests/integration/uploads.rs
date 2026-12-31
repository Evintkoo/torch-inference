// Copyright (c) 2026 Torviello.
//! An "Add model" form as the page sends it, and what is left on disk.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::support::{Answer, FORM, PATIENCE, Serve, TINY};

/// The engine's `tiny-detr` test model: 2 kinds of object, 32 by 32 pixels.
pub const DETR: &[u8] =
    include_bytes!("../../../torviello-engine/services/engine/tests/fixtures/tiny-detr.onnx");

/// The preparation of a picture that is only stretched to the model's side.
pub fn plain() -> Value {
    json!({"resize_shorter": 0, "resize_filter": "triangle", "image_mean": [],
        "image_std": [], "detector_output": null})
}

#[derive(Clone)]
pub struct Form {
    pub file: Vec<u8>,
    pub fields: Vec<(&'static str, String)>,
}

impl Form {
    /// The tiny classifier, filled in as the page would.
    pub fn tiny(name: &str) -> Self {
        Self {
            file: TINY.to_vec(),
            fields: vec![
                ("name", name.to_owned()),
                ("task", "classification".to_owned()),
                ("size", "16".to_owned()),
                ("preparation", plain().to_string()),
                ("labels", "cat\ndog\nfox".to_owned()),
            ],
        }
    }

    pub fn set(mut self, name: &'static str, value: &str) -> Self {
        self.fields.retain(|(field, _)| *field != name);
        self.fields.push((name, value.to_owned()));
        self
    }

    pub fn body(&self) -> Vec<u8> {
        let mut body = b"--next-part\r\ncontent-disposition: form-data; name=\"file\"; \
            filename=\"../../evil.onnx\"\r\n\r\n"
            .to_vec();
        body.extend(&self.file);
        for (name, value) in &self.fields {
            let part = format!(
                "\r\n--next-part\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{value}"
            );
            body.extend(part.into_bytes());
        }
        body.extend(b"\r\n--next-part--\r\n");
        body
    }

    pub fn send(&self, serve: &Serve) -> Answer {
        serve.submit("/api/models/import", FORM, &self.body())
    }

    /// Sends the first `bytes` of the form and keeps the connection open.
    pub fn begin(&self, serve: &Serve, bytes: usize) -> TcpStream {
        let port = serve.port;
        let body = self.body();
        let head = format!(
            "POST /api/models/import HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\n\
             content-type: {FORM}\r\ncontent-length: {}\r\n\r\n",
            body.len()
        );
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body[..bytes]).unwrap();
        stream
    }
}

/// Sends the rest of a form begun with `sent` bytes, and reads the answer.
pub fn finish(mut stream: TcpStream, form: &Form, sent: usize) -> String {
    let _ = stream.write_all(&form.body()[sent..]);
    answer(stream)
}

/// What comes back on a connection, which may be nothing.
pub fn answer(mut stream: TcpStream) -> String {
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    String::from_utf8_lossy(&answer).into_owned()
}

/// Stops sending and reads what comes back, which may be nothing.
pub fn give_up(stream: TcpStream) -> String {
    stream.shutdown(Shutdown::Write).unwrap();
    answer(stream)
}

fn walk(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            walk(&entry.path(), found);
        } else {
            found.push(entry.path());
        }
    }
}

/// Every file in a model folder but the two locks, the engine's and Serve's,
/// and the engine's list of the person's models.
pub fn files(models: &Path) -> Vec<String> {
    let mut found = Vec::new();
    walk(models, &mut found);
    let mut names: Vec<String> = found
        .iter()
        // Joined with "/" on every system, as the tests write them.
        .map(|path| {
            let parts = path.strip_prefix(models).unwrap().iter();
            let parts: Vec<_> = parts.map(|part| part.to_string_lossy()).collect();
            parts.join("/")
        })
        .filter(|name| {
            ![".staging/.owners", ".serve-models.lock", "user-models.toml"].contains(&name.as_str())
        })
        .collect();
    names.sort();
    names
}

/// The ids in the engine's list of the person's models.
pub fn listed_on_disk(models: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(models.join("user-models.toml")).unwrap_or_default();
    let ids = text.lines().filter_map(|line| line.strip_prefix("id = "));
    ids.map(|id| id.trim_matches('"').to_owned()).collect()
}

/// Nothing of a refused or broken import is left anywhere.
pub fn nothing_stayed(serve: &Serve, data: &Path) {
    let models = data.join("models");
    assert_eq!(files(&models), Vec::<String>::new());
    assert_eq!(listed_on_disk(&models), Vec::<String>::new());
    assert!(!data.join("import-pending.json").exists());
    assert_eq!(own(serve), Vec::<Value>::new());
}

/// The person's own models in the list; the catalog's are there besides.
pub fn own(serve: &Serve) -> Vec<Value> {
    let listed = serve.fetch("/api/models");
    let models = listed["models"].as_array().unwrap().iter();
    let own = models.filter(|model| model["source"] == "user");
    own.cloned().collect()
}
