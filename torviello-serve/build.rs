// Copyright (c) 2026 Torviello.
//! Puts the built page into the program, and the version of the engine that is
//! built from the same source, which is the oldest Serve runs.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

const FOLDER: &str = "TORVIELLO_SERVE_WEB_DIST";

/// `version` of `[workspace.package]` in the engine's manifest.
fn engine_version(unit: &Path) -> io::Result<String> {
    let manifest = unit.join("../torviello-engine/Cargo.toml");
    println!("cargo::rerun-if-changed={}", manifest.display());
    let version = fs::read_to_string(manifest)?
        .lines()
        .skip_while(|line| *line != "[workspace.package]")
        .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
        .map(str::to_owned);
    Ok(version.expect("the engine's manifest states its version"))
}

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-env-changed={FOLDER}");
    let unit = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    println!(
        "cargo::rustc-env=TORVIELLO_ENGINE_VERSION={}",
        engine_version(&unit)?
    );
    let folder = unit.join(env::var_os(FOLDER).map_or_else(|| "web/dist".into(), PathBuf::from));
    println!("cargo::rerun-if-changed={}", folder.display());
    assert!(
        folder.join("index.html").is_file(),
        "Serve's page is not built: {} has no index.html. Build torviello-serve/web first, \
         or set {FOLDER} to a folder that has one.",
        folder.display()
    );
    // A variable left in a shell must not put another page into a release
    // unseen.
    if env::var_os(FOLDER).is_some()
        && env::var("PROFILE").is_ok_and(|profile| profile == "release")
    {
        println!(
            "cargo::warning={FOLDER} is set: this release build carries the page in {}, not web/dist",
            folder.display()
        );
    }
    let mut table = String::from("&[\n");
    for file in files(&folder)? {
        let name: Vec<_> = file
            .strip_prefix(&folder)
            .expect("found inside the folder")
            .iter()
            .map(|part| part.to_string_lossy())
            .collect();
        let name = name.join("/");
        let full = file.to_str().expect("the page folder path is UTF-8");
        writeln!(
            table,
            "Asset {{ path: {name:?}, bytes: include_bytes!({full:?}) }},"
        )
        .expect("writing to a string");
    }
    table.push(']');
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("set by Cargo"));
    fs::write(out.join("page.rs"), table)
}

fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(files(&path)?);
        } else {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}
