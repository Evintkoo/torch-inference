// Copyright (c) 2026 Torviello.
//! Only the command is checked: a test never opens a browser.

use torviello_serve::infrastructure::browser::command;

#[test]
fn each_system_uses_its_own_command() {
    let url = "http://127.0.0.1:8421/";
    assert_eq!(command("macos", url), ("open", vec![url.to_string()]));
    assert_eq!(command("linux", url), ("xdg-open", vec![url.to_string()]));
    // `start` takes its first quoted argument as a window title, hence the empty one.
    let windows = ["/c", "start", "", url].map(String::from).to_vec();
    assert_eq!(command("windows", url), ("cmd", windows));
}
