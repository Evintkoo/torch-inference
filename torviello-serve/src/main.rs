// Copyright (c) 2026 Torviello.
//! `torviello-serve`: starts Serve, or shows the one that already runs.

use std::env;
use std::ffi::OsString;
use std::future::IntoFuture;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use torviello_serve::application::engine_process::{EngineProcess, Settings};
use torviello_serve::domain::catalog::Catalog;
use torviello_serve::domain::health::HealthRule;
use torviello_serve::domain::history::History;
use torviello_serve::domain::import::MODEL_BYTES;
use torviello_serve::domain::settings::browser_opens;
use torviello_serve::infrastructure::http::{App, listen, router, stop_asked};
use torviello_serve::infrastructure::import::{IDLE, Imports};
use torviello_serve::infrastructure::instance::{self, Instance};
use torviello_serve::infrastructure::inventory::Inventory;
use torviello_serve::infrastructure::log::{FILE_LIMIT, Log, now_ms};
use torviello_serve::infrastructure::settings::{Problem, Store};
use torviello_serve::infrastructure::{browser, leftovers, paths, proxy, web};

const PORT: u16 = 8421;
const USAGE: &str = "usage: torviello-serve [--no-open] [--data-dir <folder>] [--port <first port>] [--engine <program>]";

struct Options {
    open: bool,
    data: Option<PathBuf>,
    /// In place of the saved port.
    port: Option<u16>,
    engine: Option<PathBuf>,
    /// A smaller limit for a model file, for the tests; debug builds only.
    model_bytes: u64,
    /// A shorter wait for a stalled upload, for the tests; debug builds only.
    upload_idle: Duration,
    /// Another catalog file, for the tests and for `catalog/check.py`. A
    /// release build takes none, so it downloads only what was built in.
    catalog: Option<PathBuf>,
}

fn options(mut arguments: impl Iterator<Item = OsString>) -> Option<Options> {
    let mut options = Options {
        open: true,
        data: None,
        port: None,
        engine: None,
        model_bytes: MODEL_BYTES,
        upload_idle: IDLE,
        catalog: None,
    };
    while let Some(argument) = arguments.next() {
        match argument.to_str()? {
            "--no-open" => options.open = false,
            "--data-dir" => options.data = Some(arguments.next()?.into()),
            "--engine" => options.engine = Some(arguments.next()?.into()),
            "--catalog" if cfg!(debug_assertions) => {
                options.catalog = Some(arguments.next()?.into());
            }
            "--max-model-bytes" if cfg!(debug_assertions) => {
                options.model_bytes = arguments.next()?.to_str()?.parse().ok()?;
            }
            "--upload-idle-ms" if cfg!(debug_assertions) => {
                let millis = arguments.next()?.to_str()?.parse().ok()?;
                options.upload_idle = Duration::from_millis(millis);
            }
            "--port" => {
                let port = arguments
                    .next()?
                    .to_str()?
                    .parse()
                    .ok()
                    // Browsers leave port 80 out of `Host`; ports below 1024
                    // may need rights.
                    .filter(|port| *port >= 1024)?;
                options.port = Some(port);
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

/// The built-in catalog, or the file a debug build was given.
fn catalog(file: Option<&Path>) -> Result<Catalog, String> {
    let Some(file) = file else {
        return Catalog::load();
    };
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    Catalog::parse(&text).map(Catalog::offered)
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
    let kept = settings(&data, options.port, &log);
    let first = options.port.unwrap_or_else(|| kept.saved().port);
    let listener = listen(first).await.map_err(|error| {
        log.serve_start_failed("no_free_port");
        format!("no free port from {first} on ({error})")
    })?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    kept.listening(port);
    // `--port` says which was meant; a saved one that was taken is told apart.
    let port_taken = (options.port.is_none() && port != first).then_some(first);
    leftovers::clear(&data, &kept.models()).await;

    let data_dir_ok = instance::write_record(&data, port).is_ok() && log_ok;
    log.step("port_bound");
    log.serve_started(port, data_dir_ok);

    let history = Arc::new(History::default());
    let program = match options.engine {
        Some(program) => program,
        None => beside_serve()
            .map_err(|error| format!("the engine's place cannot be found ({error})"))?,
    };
    let catalog = catalog(options.catalog.as_deref()).map_err(|error| {
        log.serve_start_failed("catalog");
        format!("the catalog of models cannot be read ({error})")
    })?;
    let engine = EngineProcess::start(Settings {
        program,
        data: data.clone(),
        kept: Arc::clone(&kept),
        debug,
        start_limit: Duration::from_mins(1),
        health: HealthRule::default(),
        registry: catalog.engine_registry(),
        log: Arc::clone(&log),
        history: Arc::clone(&history),
    })
    .map_err(|error| {
        log.serve_start_failed("engine_files");
        format!("the engine's files cannot be written ({error})")
    })?;
    let app = App {
        port,
        port_given: options.port.is_some(),
        port_taken,
        page: web::EMBEDDED,
        started_at: now_ms(),
        log,
        engine,
        history,
        client: proxy::client(),
        catalog,
        inventory: Inventory::new(Arc::clone(&kept)),
        kept,
        imports: Imports::new(data, options.model_bytes, options.upload_idle),
    };
    let open = options.open;
    // Opening waits for the system's command, so it must not hold up answers.
    std::thread::spawn(move || show(port, open));
    let app = Arc::new(app);
    tokio::select! {
        served = axum::serve(listener, router(Arc::clone(&app))).into_future() => {
            served.map_err(|error| error.to_string())
        }
        () = stop_asked() => {
            app.engine.stop().await;
            Ok(())
        }
    }
}

/// The saved settings; `port` stands where none was saved.
fn settings(data: &Path, port: Option<u16>, log: &Log) -> Arc<Store> {
    // Asked for on the command line, a port no browser opens is only where the
    // search for a free one starts.
    let port = port.filter(|port| browser_opens(*port)).unwrap_or(PORT);
    let (kept, problem) = Store::open(data, port);
    match problem {
        Some(Problem::Unreadable) => log.settings_unreadable(),
        Some(Problem::Partly { refused, unknown }) => log.settings_partly_used(&refused, unknown),
        None => {}
    }
    Arc::new(kept)
}

/// The engine that is packaged with Serve.
fn beside_serve() -> io::Result<PathBuf> {
    let name = format!("torviello-engine{}", env::consts::EXE_SUFFIX);
    Ok(env::current_exe()?.with_file_name(name))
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
