// Copyright (c) 2026 Torviello.

use torviello_serve::domain::engine_log::{
    EngineLog, Level, download_failure, listening_port, load_failure,
};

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

#[test]
fn a_number_from_before_a_restart_of_serve_skips_no_line() {
    let mut log = EngineLog::default();
    for n in 0..3 {
        log.push(n, "x");
    }
    let (lines, next) = log.query(99, Level::Debug, None);
    assert_eq!((lines.len(), next), (3, 3));
}

#[test]
fn only_the_engines_listening_line_names_a_port() {
    let line = |event: &str, port: &str| {
        format!(r#"{{"level":"INFO","fields":{{"event":"{event}","port":{port}}}}}"#)
    };
    assert_eq!(listening_port(&line("listening", "8000")), Some(8000));
    for other in [
        line("startup", "8000"),
        line("listening", "0"),
        line("listening", "65536"),
        line("listening", r#""8000""#),
        "listening port=8000".to_owned(),
    ] {
        assert_eq!(listening_port(&other), None, "{other}");
    }
}

/// What goes into Serve's own file is the engine's fixed words, nothing else.
#[test]
fn a_load_failure_is_read_without_the_model_or_anything_free_form() {
    let line = r#"{"level":"WARN","fields":{"event":"onnx_session_failed","model_id":"mine","stage":"commit","ort_code":"InvalidProtobuf","error_code":"/a/folder is gone","reason":"a b"}}"#;
    let failure = load_failure(line).unwrap();
    assert_eq!(failure.source, "onnx_session_failed");
    assert_eq!(failure.stage.as_deref(), Some("commit"));
    assert_eq!(failure.ort_code.as_deref(), Some("InvalidProtobuf"));
    assert_eq!(failure.error_code, None);
    let other = r#"{"fields":{"event":"listening","message":"model_load_failed"}}"#;
    assert_eq!(load_failure(other), None);
    assert_eq!(load_failure("model_load_failed"), None);
}

#[test]
fn a_failed_download_is_read_as_the_model_and_a_plain_word() {
    let line = r#"{"level":"WARN","fields":{"event":"download_failed","model_id":"resnet-50","reason":"network"}}"#;
    let found = download_failure(line).unwrap();
    assert_eq!(
        (found.model.as_str(), found.reason.as_str()),
        ("resnet-50", "network")
    );
    let address =
        r#"{"fields":{"event":"download_failed","model_id":"m","reason":"https://h/f?t=1"}}"#;
    assert_eq!(download_failure(address), None);
    let other = r#"{"fields":{"event":"listening","message":"download_failed"}}"#;
    assert_eq!(download_failure(other), None);
}
