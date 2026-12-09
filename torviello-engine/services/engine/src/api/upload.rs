// Copyright (c) 2026 Torviello.
//! Multipart file parts read with at most one copy (ticket 0060, PERF-02.05).
//!
//! `Field::bytes` appends every chunk to a growing buffer, so a large upload is
//! copied and re-allocated several times on the request thread. Here a part
//! that arrives as one chunk is kept as that chunk (no copy: it shares the
//! multipart reader's buffer), and a part in several chunks is copied once
//! into a buffer of exactly its size.
use axum::body::Bytes;
use axum::extract::multipart::Field;

use crate::error::{AppError, AppResult};

/// Read a whole multipart part.
///
/// # Errors
/// `InvalidInput` when the multipart stream is malformed or cut short.
pub async fn read_part(mut field: Field<'_>) -> AppResult<Bytes> {
    let mut chunks: Vec<Bytes> = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(|_| AppError::InvalidInput)? {
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
    }
    if chunks.len() <= 1 {
        return Ok(chunks.pop().unwrap_or_default());
    }
    let mut whole = Vec::with_capacity(chunks.iter().map(Bytes::len).sum());
    for chunk in &chunks {
        whole.extend_from_slice(chunk);
    }
    // `Bytes::from(Vec)` takes the buffer over without copying it.
    Ok(Bytes::from(whole))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::extract::{FromRequest, Multipart};
    use axum::http::Request;

    use super::*;

    const BOUNDARY: &str = "upload-test";

    /// A request whose body is `payload` in one part, streamed in `frame` byte frames.
    fn request(payload: &[u8], frame: usize) -> Request<Body> {
        let mut body = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"f\"\r\n\r\n"
        )
        .into_bytes();
        body.extend_from_slice(payload);
        body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
        let frames: Vec<Bytes> = body.chunks(frame).map(Bytes::copy_from_slice).collect();
        // Yield between frames, as a socket does: the parser then hands the
        // part back piece by piece instead of in one buffer.
        let stream = futures_util::stream::unfold(frames.into_iter(), |mut rest| async move {
            tokio::task::yield_now().await;
            rest.next()
                .map(|piece| (Ok::<_, std::convert::Infallible>(piece), rest))
        });
        Request::builder()
            .header(
                "content-type",
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .body(Body::from_stream(stream))
            .expect("request")
    }

    async fn read(payload: &[u8], frame: usize) -> Bytes {
        let mut multipart = Multipart::from_request(request(payload, frame), &())
            .await
            .expect("multipart");
        let field = multipart.next_field().await.expect("field").expect("part");
        read_part(field).await.expect("read")
    }

    #[tokio::test]
    async fn parts_in_one_or_many_chunks_read_back_exactly() {
        let payload: Vec<u8> = (0..200_000_u32).map(|index| (index % 251) as u8).collect();
        for frame in [usize::MAX, 65_536, 4_096, 7] {
            assert_eq!(read(&payload, frame).await, payload, "frame {frame}");
        }
        assert!(read(b"", usize::MAX).await.is_empty());
    }

    #[tokio::test]
    async fn a_truncated_stream_is_invalid_input() {
        let body = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nno closing boundary"
        );
        let request = Request::builder()
            .header(
                "content-type",
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .body(Body::from(body))
            .expect("request");
        let mut multipart = Multipart::from_request(request, &())
            .await
            .expect("multipart");
        let field = multipart.next_field().await.expect("field").expect("part");
        assert!(matches!(
            read_part(field).await,
            Err(AppError::InvalidInput)
        ));
    }
}
