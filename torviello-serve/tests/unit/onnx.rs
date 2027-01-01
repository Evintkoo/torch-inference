// Copyright (c) 2026 Torviello.

use std::io::Cursor;

use torviello_serve::domain::onnx::{Output, answers, outputs};

const CONV: &[u8] =
    include_bytes!("../../../torviello-engine/services/engine/tests/fixtures/tiny-conv-a.onnx");
const DETR: &[u8] =
    include_bytes!("../../../torviello-engine/services/engine/tests/fixtures/tiny-detr.onnx");

#[test]
fn the_number_of_answers_is_read_from_the_file() {
    let conv = outputs(Cursor::new(CONV));
    assert_eq!(answers(&conv, false, false), Some(3), "{conv:?}");
    let detr = outputs(Cursor::new(DETR));
    assert_eq!(answers(&detr, true, true), Some(2), "{detr:?}");
    let rows = [Output {
        name: "out".to_owned(),
        shape: vec![Some(1), None, Some(85)],
    }];
    assert_eq!(answers(&rows, true, false), Some(80));
    assert_eq!(answers(&rows, false, false), None);
}

#[test]
fn a_file_that_is_not_a_model_says_nothing() {
    for length in 0..CONV.len() {
        let _ = outputs(Cursor::new(&CONV[..length]));
    }
    // A part far longer than the file, endless numbers, and noise.
    let long = [0x3a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01];
    for bytes in [&long[..], &[0xff; 64], b"hello", &[0; 4096]] {
        assert_eq!(outputs(Cursor::new(bytes)), []);
    }
}
