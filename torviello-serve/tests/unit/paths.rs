// Copyright (c) 2026 Torviello.

use std::ffi::OsString;
use std::path::PathBuf;

use torviello_serve::infrastructure::paths::{create_private, data_folder};

fn with<'a>(set: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    |name| {
        set.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.into())
    }
}

#[test]
fn each_system_has_its_usual_data_folder() {
    let home = [("HOME", "/h")];
    let mac: PathBuf = "/h/Library/Application Support/Torviello Serve".into();
    assert_eq!(data_folder("macos", with(&home)), Some(mac));
    let local = [("LOCALAPPDATA", "/local")];
    assert_eq!(
        data_folder("windows", with(&local)),
        Some("/local/Torviello Serve".into())
    );
    let linux: PathBuf = "/h/.local/share/Torviello Serve".into();
    assert_eq!(data_folder("linux", with(&home)), Some(linux.clone()));
    // Absolute on the system the test runs on, as the real value is.
    let root = if cfg!(windows) { "C:/x" } else { "/x" };
    let xdg = [("HOME", "/h"), ("XDG_DATA_HOME", root)];
    let set = PathBuf::from(root).join("Torviello Serve");
    assert_eq!(data_folder("linux", with(&xdg)), Some(set));
    // The XDG rules say a relative value is ignored; an empty one too.
    for value in ["relative", ""] {
        let bad = [("HOME", "/h"), ("XDG_DATA_HOME", value)];
        assert_eq!(
            data_folder("linux", with(&bad)),
            Some(linux.clone()),
            "{value:?}"
        );
    }
}

#[test]
fn no_home_means_no_folder() {
    for os in ["macos", "windows", "linux"] {
        assert_eq!(data_folder(os, with(&[])), None, "{os}");
        assert_eq!(
            data_folder(os, with(&[("HOME", ""), ("LOCALAPPDATA", "")])),
            None,
            "{os}"
        );
    }
}

#[test]
fn the_data_folder_is_created_for_its_user_only() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("a b é").join("Torviello Serve");
    create_private(&folder).unwrap();
    create_private(&folder).unwrap();
    assert!(folder.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = folder.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
