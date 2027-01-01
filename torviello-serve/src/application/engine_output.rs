// Copyright (c) 2026 Torviello.
//! Reads what the engine writes, line by line.

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

/// A longer line is cut while it is read.
const LINE_LIMIT: usize = 64 * 1024;

/// Hands every line to `each` until the engine closes the stream.
pub(super) async fn lines(from: impl AsyncRead + Unpin, mut each: impl FnMut(&str)) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    loop {
        let Ok(chunk) = from.fill_buf().await else {
            return;
        };
        let (ended, used) = match chunk.iter().position(|byte| *byte == b'\n') {
            Some(at) => (true, at + 1),
            None => (chunk.is_empty(), chunk.len()),
        };
        let text = &chunk[..used - usize::from(ended && used > 0 && chunk[used - 1] == b'\n')];
        let room = LINE_LIMIT.saturating_sub(line.len()).min(text.len());
        line.extend_from_slice(&text[..room]);
        let closed = chunk.is_empty();
        from.consume(used);
        if ended {
            if !line.is_empty() {
                let text = String::from_utf8_lossy(&line);
                each(text.trim_end_matches('\r'));
                line.clear();
            }
            if closed {
                return;
            }
        }
    }
}
