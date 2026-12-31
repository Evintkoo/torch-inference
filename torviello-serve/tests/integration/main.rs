// Copyright (c) 2026 Torviello.
//! The program itself, started as a person starts it, but never with a browser.

mod answers;
mod away;
mod catalog;
#[cfg(unix)]
mod engine_gone;
mod engine_process;
mod engine_rules;
#[cfg(unix)]
mod engine_start;
mod fixtures;
mod history;
mod import;
#[cfg(unix)]
mod import_restart;
mod offline;
mod settings;
mod start;
#[path = "../support/mod.rs"]
mod support;
mod uploads;
