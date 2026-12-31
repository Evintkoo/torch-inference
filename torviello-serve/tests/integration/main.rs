// Copyright (c) 2026 Torviello.
//! The program itself, started as a person starts it, but never with a browser.

mod away;
mod catalog;
#[cfg(unix)]
mod engine_gone;
mod engine_process;
#[cfg(unix)]
mod engine_start;
mod start;
#[path = "../support/mod.rs"]
mod support;
