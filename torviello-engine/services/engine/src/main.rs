// Copyright (c) 2026 Torviello.
//! Process entry point for ENG-003 and ENG-021.
use std::process::ExitCode;

use torviello_engine::entry::{run, shutdown_signal};
use torviello_engine::observability::init_logging;

/// Optional allocator experiment (ticket 0065, L5): off by default, local only.
/// The static is a dependency's type, so this crate needs no keyword exception.
#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> ExitCode {
    run(init_logging, shutdown_signal()).await
}
