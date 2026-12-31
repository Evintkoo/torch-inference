// Copyright (c) 2026 Torviello.
//! The program itself, started as a person starts it, but never with a browser.

mod away;
mod catalog;
#[cfg(unix)]
mod engine_gone;
mod engine_process;
mod engine_rules;
#[cfg(unix)]
mod engine_start;
mod fixtures;
mod import;
mod settings;
mod start;
#[path = "../support/mod.rs"]
mod support;
mod uploads;
