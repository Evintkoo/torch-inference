// Copyright (c) 2026 Torviello.
//! What the tests of the catalog share.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[cfg(unix)]
use crate::support::{engine_program, program};

/// The catalog with every entry marked as passed, as a file for `--catalog`.
pub fn passed_catalog(folder: &Path) -> (PathBuf, String) {
    let text = include_str!("../../catalog/catalog.toml")
        .replace("passed = true\n", "")
        .replace("[[model]]\n", "[[model]]\npassed = true\n");
    std::fs::create_dir_all(folder).unwrap();
    let path = folder.join("catalog.toml");
    std::fs::write(&path, &text).unwrap();
    (path, text)
}

/// Stands as the engine's way out: it notes what is asked for and lets nothing
/// through.
pub fn dead_end() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&heard);
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let text = String::from_utf8_lossy(&request[..read]);
            kept.lock()
                .unwrap()
                .push(text.lines().next().unwrap_or("").to_owned());
            let _ = stream.write_all(b"HTTP/1.1 502 Bad Gateway\r\ncontent-length: 0\r\n\r\n");
        }
    });
    (port, heard)
}

/// The real engine behind `lagging_engine.py`, as a program in `folder`.
#[cfg(unix)]
pub fn lagging_engine(folder: &Path, what: &str, marker: &Path) -> PathBuf {
    let door = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/lagging_engine.py");
    let script = format!(
        "exec python3 '{}' '{}' {what} '{}'",
        door.display(),
        engine_program().display(),
        marker.display()
    );
    program(folder, &script)
}
