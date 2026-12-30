// Copyright (c) 2026 Torviello.
//! `torviello-serve`: starts Serve, or shows the one that already runs.

use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use torviello_serve::infrastructure::http::{App, listen, router};
use torviello_serve::infrastructure::instance::{self, Instance};
use torviello_serve::infrastructure::log::{FILE_LIMIT, Log, now_ms};
use torviello_serve::infrastructure::{browser, paths, web};

const PORT: u16 = 8421;
const USAGE: &str =
    "usage: torviello-serve [--no-open] [--data-dir <folder>] [--port <first port>]";

struct Options {
    open: bool,
    data: Option<PathBuf>,
    port: u16,
}

fn options(mut arguments: impl Iterator<Item = OsString>) -> Option<Options> {
    let mut options = Options {
        open: true,
        data: None,
        port: PORT,
    };
    while let Some(argument) = arguments.next() {
        match argument.to_str()? {
            "--no-open" => options.open = false,
            "--data-dir" => options.data = Some(arguments.next()?.into()),
            "--port" => {
                options.port = arguments
                    .next()?
                    .to_str()?
                    .parse()
                    .ok()
                    // Browsers leave port 80 out of `Host`; ports below 1024
                    // may need rights.
                    .filter(|port| *port >= 1024)?;
            }
            _ => return None,
        }
    }
    Some(options)
}

#[tokio::main]
async fn main() -> ExitCode {
    let Some(options) = options(env::args_os().skip(1)) else {
        say(io::stderr(), USAGE);
        return ExitCode::from(2);
    };
    match run(options).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            say(
                io::stderr(),
                &format!("Torviello Serve cannot start: {reason}"),
            );
            ExitCode::FAILURE
        }
    }
}

async fn run(options: Options) -> Result<(), String> {
    let data = options
        .data
        .or_else(|| paths::data_folder(env::consts::OS, |name| env::var_os(name)))
        .ok_or("no home folder is set; name a data folder with --data-dir")?;
    let failed = |error: io::Error| format!("the data folder cannot be used ({error})");
    paths::create_private(&data).map_err(failed)?;
    let debug = env::var("RUST_LOG").is_ok_and(|level| level.contains("debug"));
    let claimed = claim_or_find(&data).await.map_err(|error| {
        // The one that holds the folder writes the log; this line joins it.
        if error.kind() == io::ErrorKind::TimedOut
            && let Ok(log) = Log::open(&data, FILE_LIMIT, debug)
        {
            log.serve_start_failed("other_serve_silent");
        }
        failed(error)
    })?;
    let _instance = match claimed {
        Ok(instance) => instance,
        Err(port) => {
            show(port, options.open);
            return Ok(());
        }
    };
    let opened = Log::open(&data, FILE_LIMIT, debug);
    let log_ok = opened.is_ok();
    let log = Arc::new(opened.unwrap_or_else(|_| Log::stderr_only(debug)));
    let listener = listen(options.port).await.map_err(|error| {
        log.serve_start_failed("no_free_port");
        format!("no free port from {} on ({error})", options.port)
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();

    let data_dir_ok = instance::write_record(&data, port).is_ok() && log_ok;
    log.step("port_bound");
    log.serve_started(port, data_dir_ok);

    let app = App {
        port,
        page: web::EMBEDDED,
        started_at: now_ms(),
        log,
    };
    let open = options.open;
    // Opening waits for the system's command, so it must not hold up answers.
    std::thread::spawn(move || show(port, open));
    axum::serve(listener, router(app))
        .await
        .map_err(|error| error.to_string())
}

/// Claims the data folder, or gives the port of the Serve that holds it. One
/// that just started is waited for.
async fn claim_or_find(data: &Path) -> io::Result<Result<Instance, u16>> {
    for _ in 0..50 {
        if let Some(instance) = instance::claim(data)? {
            return Ok(Ok(instance));
        }
        if let Some(port) = instance::running_port(data).await {
            return Ok(Err(port));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "another Serve holds it and does not answer",
    ))
}

/// Prints the address and, if wanted, opens it.
fn show(port: u16, open: bool) {
    let address = format!("http://127.0.0.1:{port}/");
    say(io::stdout(), &format!("Torviello Serve is at {address}"));
    if open && !browser::open(&address) {
        say(io::stdout(), &format!("Open {address} in your browser."));
    }
}

/// Writes a line for the person at the terminal. Whoever started Serve may have
/// closed its output; that is no reason to stop.
fn say(mut to: impl Write, line: &str) {
    let _ = writeln!(to, "{line}");
}
