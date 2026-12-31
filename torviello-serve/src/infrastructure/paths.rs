// Copyright (c) 2026 Torviello.
//! Where Serve keeps its files.

use std::ffi::OsString;
use std::fs::DirBuilder;
use std::io;
use std::path::{Path, PathBuf};

const NAME: &str = "Torviello Serve";

/// The system's usual place; `var` reads the environment. `os` is a value of
/// [`std::env::consts::OS`].
pub fn data_folder(os: &str, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let path = |name| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let base = match os {
        "macos" => path("HOME")?.join("Library/Application Support"),
        "windows" => path("LOCALAPPDATA")?,
        _ => match path("XDG_DATA_HOME").filter(|folder| folder.is_absolute()) {
            Some(folder) => folder,
            None => path("HOME")?.join(".local/share"),
        },
    };
    Some(base.join(NAME))
}

/// Creates the folder for its user alone. A folder that exists is left as it is.
/// On Windows the profile folder's own rights already do this.
pub fn create_private(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}
