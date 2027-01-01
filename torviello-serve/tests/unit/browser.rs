// Copyright (c) 2026 Torviello.
//! Only the command is checked: a test never opens a browser.

use torviello_serve::infrastructure::browser::command;
#[cfg(unix)]
use torviello_serve::infrastructure::browser::run;

#[test]
fn each_system_uses_its_own_command() {
    let url = "http://127.0.0.1:8421/";
    assert_eq!(command("macos", url), ("open", vec![url.to_string()]));
    assert_eq!(command("linux", url), ("xdg-open", vec![url.to_string()]));
    // `start` takes its first quoted argument as a window title, hence the empty one.
    let windows = ["/c", "start", "", url].map(String::from).to_vec();
    assert_eq!(command("windows", url), ("cmd", windows));
}

/// `xdg-open` may run for as long as the browser it starts.
#[cfg(unix)]
#[test]
fn opening_does_not_wait_for_a_command_that_runs_on() {
    let asked = std::time::Instant::now();
    assert!(run("sleep", &["20".into()]));
    assert!(asked.elapsed().as_secs() < 5, "{:?}", asked.elapsed());
    assert!(!run("false", &[]), "a command that failed opened nothing");
    assert!(!run("torviello-no-such-program", &[]));
}

/// A Ctrl-C at the terminal ends Serve, not the browser it opened.
#[cfg(unix)]
#[test]
fn what_opens_the_browser_has_a_process_group_of_its_own() {
    let own = "test \"$(ps -o pgid= -p $$ | tr -d ' ')\" = \"$$\"";
    assert!(run("sh", &["-c".into(), own.into()]));
}
