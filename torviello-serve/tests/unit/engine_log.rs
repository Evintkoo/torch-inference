// Copyright (c) 2026 Torviello.

use torviello_serve::domain::engine_log::{EngineLog, Level};

#[test]
fn a_json_line_gives_level_event_model_and_text() {
    let mut log = EngineLog::default();
    log.push(5, r#"{"timestamp":"t","level":"WARN","fields":{"message":"slow load","event":"model_slow","model_id":"a","took":3},"target":"x"}"#);
    log.push(6, "thread panicked <b>here</b>");
    log.push(7, r#"{"level":"DEBUG","fields":{"event":"step"}}"#);
    let (lines, next) = log.query(0, Level::Debug, None);
    assert_eq!(next, 3);
    let first = &lines[0];
    assert_eq!((first.seq, first.at, first.level), (1, 5, Level::Warn));
    assert_eq!(first.event.as_deref(), Some("model_slow"));
    assert_eq!(first.model.as_deref(), Some("a"));
    assert_eq!(first.text, "slow load took=3");
    let second = &lines[1];
    assert_eq!(
        (
            second.level,
            second.event.as_deref(),
            second.model.as_deref()
        ),
        (Level::Info, None, None)
    );
    assert_eq!(second.text, "thread panicked <b>here</b>");
    assert_eq!(lines[2].text, "step");
}

#[test]
fn level_means_this_one_and_worse_and_model_narrows() {
    let mut log = EngineLog::default();
    for (level, model) in [("ERROR", "a"), ("WARN", "b"), ("INFO", "a"), ("DEBUG", "a")] {
        log.push(
            0,
            &format!(r#"{{"level":"{level}","fields":{{"model_id":"{model}"}}}}"#),
        );
    }
    let seqs = |level, model| -> Vec<u64> {
        log.query(0, level, model)
            .0
            .iter()
            .map(|line| line.seq)
            .collect()
    };
    assert_eq!(seqs(Level::Error, None), [1]);
    assert_eq!(seqs(Level::Warn, None), [1, 2]);
    assert_eq!(seqs(Level::Info, None), [1, 2, 3]);
    assert_eq!(seqs(Level::Debug, Some("a")), [1, 3, 4]);
    // What was left out is not asked about again.
    assert_eq!(log.query(1, Level::Error, None), (Vec::new(), 4));
}

#[test]
fn a_text_is_cut_at_four_kilobytes_and_the_newest_lines_are_kept() {
    let mut log = EngineLog::default();
    log.push(0, &"é".repeat(3_000));
    let cut = log.query(0, Level::Info, None).0[0].text.clone();
    assert_eq!(cut.len(), 4_096);
    for _ in 0..6_000 {
        log.push(0, "x");
    }
    let (lines, next) = log.query(0, Level::Info, None);
    // One answer holds the oldest thousand after `after`, of the 5,000 kept.
    assert_eq!((lines.len(), lines[0].seq, next), (1_000, 1_002, 2_001));
    let (newest, next) = log.query(5_001, Level::Info, None);
    assert_eq!((newest.len(), next), (1_000, 6_001));
}
