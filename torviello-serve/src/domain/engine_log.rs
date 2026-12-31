// Copyright (c) 2026 Torviello.
//! What the engine wrote, the newest lines of it, in memory.

use std::collections::VecDeque;

use serde_json::Value;

const KEPT: usize = 5_000;
const TEXT_LIMIT: usize = 4 * 1024;
const ANSWERED: usize = 1_000;

/// The worst first, so that "this level and worse" is "not greater".
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    /// From any letter case; `trace` counts as debug.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "error" => Some(Self::Error),
            "warn" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" | "trace" => Some(Self::Debug),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub seq: u64,
    pub at: u64,
    pub level: Level,
    pub event: Option<String>,
    pub model: Option<String>,
    pub text: String,
}

/// The port of the engine's `listening` line.
#[must_use]
pub fn listening_port(line: &str) -> Option<u16> {
    let line: Value = serde_json::from_str(line).ok()?;
    let fields = &line["fields"];
    let port = u16::try_from(fields["port"].as_u64()?).ok()?;
    (fields["event"] == "listening" && port != 0).then_some(port)
}

#[derive(Default)]
pub struct EngineLog {
    lines: VecDeque<Line>,
    seq: u64,
}

impl EngineLog {
    /// One line as the engine wrote it, received at `at`.
    pub fn push(&mut self, at: u64, raw: &str) {
        let parsed = serde_json::from_str::<Value>(raw).ok();
        let fields = parsed.as_ref().and_then(|line| line["fields"].as_object());
        let word = |name| Some(fields?.get(name)?.as_str()?.to_owned());
        let level = parsed
            .as_ref()
            .and_then(|line| Level::named(line["level"].as_str()?));
        let (event, model) = (word("event"), word("model_id"));
        let mut text = match fields {
            Some(fields) => {
                let mut parts: Vec<String> = word("message").into_iter().collect();
                for (name, value) in fields {
                    if !["message", "event", "model_id"].contains(&name.as_str()) {
                        let value = value
                            .as_str()
                            .map_or_else(|| value.to_string(), str::to_owned);
                        parts.push(format!("{name}={value}"));
                    }
                }
                if parts.is_empty() {
                    parts.extend(event.clone());
                }
                parts.join(" ")
            }
            None => raw.to_owned(),
        };
        text.truncate(text.floor_char_boundary(TEXT_LIMIT));
        if self.lines.len() >= KEPT {
            self.lines.pop_front();
        }
        self.seq += 1;
        self.lines.push_back(Line {
            seq: self.seq,
            at,
            level: level.unwrap_or(Level::Info),
            event,
            model,
            text,
        });
    }

    /// The first thousand lines after `after` that are asked for, and the number
    /// to ask with next.
    #[must_use]
    pub fn query(&self, after: u64, level: Level, model: Option<&str>) -> (Vec<Line>, u64) {
        // A number this log never gave is from before Serve started again.
        let after = if after > self.seq { 0 } else { after };
        let skip = self.lines.partition_point(|line| line.seq <= after);
        let found: Vec<Line> = self
            .lines
            .iter()
            .skip(skip)
            .filter(|line| line.level <= level)
            .filter(|line| model.is_none_or(|model| line.model.as_deref() == Some(model)))
            .take(ANSWERED)
            .cloned()
            .collect();
        let next = match found.last() {
            Some(last) if found.len() == ANSWERED => last.seq,
            _ => self.seq,
        };
        (found, next)
    }
}
