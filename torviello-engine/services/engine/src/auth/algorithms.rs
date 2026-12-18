// Copyright (c) 2026 Torviello.
//! OIDC algorithm mapping, claim sanity and JWKS cache races (ticket 0065).
//! The tokens were signed once offline with throwaway keys that were then
//! discarded; only the public JWK halves are here.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;

use super::*;

const JWKS: &str = include_str!("../../tests/fixtures/oidc_jwks.json");
const VALID: &str = include_str!("../../tests/fixtures/oidc_valid.jwt");

const EC_JWK: &str = r#"{"kty":"EC","use":"sig","alg":"ES256","kid":"ec-1","crv":"P-256","x":"KN19GeKhyUdOzBp5j_guyD_rRhLIxAKu4ScJeBuxp68","y":"fIg0e40e4ndNiVlR1x2PISFNsEoTBCbzYsYEjqTlkHg"}"#;
const RSA_PS_JWK: &str = r#"{"kty":"RSA","use":"sig","alg":"PS256","kid":"rsa-1","e":"AQAB","n":"wNVLF03ME4grSffA56RChknmObnuPTN59rsnPgzhusvbleUWDAjQbJJcmUUbh4zA0sguSe9x_ja0ObW4k6jmLAeQjyS6JM35EoZc9Fukp9hx_tMTbCLcx7xaTDC77j1UBaK3FshgtbMr3tltKZdvvHe_eFH0sd4DlAeYourpOp0ud3jxujtGanKD9ylBAuouC745eFlihpJbOq1pX8XRtsHQfqNsdBkdMCL9O6vyp6NrApQL1MdPJED3v9XnhLBlnKt_acWggD6omkXQi7KqQGgd1D2XurjZ_t12GiGnEGvtGvo1QOySVVQ7symOpNVb7eLwgs2c_SuyqDO9vCa6Hw"}"#;
const ES_VALID: &str = "eyJhbGciOiJFUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImVjLTEifQ.eyJpc3MiOiJodHRwczovL2lzc3Vlci5leGFtcGxlIiwiYXVkIjoidG9ydmllbGxvLWVuZ2luZSIsInN1YiI6ImVjLXVzZXIiLCJleHAiOjQxMDI0NDQ4MDAsIm5iZiI6MTcwMDAwMDAwMCwicm9sZXMiOlsiaW5mZXJlbmNlIl0sInNjb3BlIjoicmVhZCB3cml0ZSJ9.LvkAdAHaMaYymclmXlEQSaKytQDPriJAcFf_ZYXN8kzo76JTiLlapRdBJ1qoakBEtSxyb8sMha2SNOQ0PQOLhw";
const ES_EMPTY_SUB: &str = "eyJhbGciOiJFUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImVjLTEifQ.eyJpc3MiOiJodHRwczovL2lzc3Vlci5leGFtcGxlIiwiYXVkIjoidG9ydmllbGxvLWVuZ2luZSIsInN1YiI6IiIsImV4cCI6NDEwMjQ0NDgwMCwibmJmIjoxNzAwMDAwMDAwLCJyb2xlcyI6WyJpbmZlcmVuY2UiXSwic2NvcGUiOiJyZWFkIHdyaXRlIn0.48Z_-oSYFFLHsV2ux7dxoq_VjZlBocpMsKY0wI0DLGk_rhtTMj12CAJvfQFUNqU0Z512Xsn8yU-C_wN5jUjuTw";
const PS_VALID: &str = "eyJhbGciOiJQUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6InJzYS0xIn0.eyJpc3MiOiJodHRwczovL2lzc3Vlci5leGFtcGxlIiwiYXVkIjoidG9ydmllbGxvLWVuZ2luZSIsInN1YiI6InBzLXVzZXIiLCJleHAiOjQxMDI0NDQ4MDAsIm5iZiI6MTcwMDAwMDAwMCwicm9sZXMiOlsiaW5mZXJlbmNlIl0sInNjb3BlIjoicmVhZCB3cml0ZSJ9.m3ASo9L8QKz4KEkaf2L8Xf-B62yxMKfgWcrqrygI6zzzKUNXW7UbPyExi4bZzZT5XNzcSqQjuqfoI3w7RRaLGv5wsh4f7Mk7CGsCCiSMJngdOkxAp9I1ge3-Bsl--AQimRiJYM6bP84zJnbdoSafKPnLlUrRy3PneVvm7sUQPIlbT4fIapAZ24otZfxsJaLarVYNTZdCcL3xb0Ztp9FrDSdPzpeGOISYrkqact4VbGHX4ciaeOBz_3pgiFRaGuN9doPUaWDI6067JPoftwcYkfc1nifUlG-g3xsEYCVVi65WxdDmqlKQiLIq3-MrbaTwPmBtuNbB3-Iu489DwFyjDg";

fn settings(jwks_url: &str) -> OidcSettings {
    OidcSettings {
        issuer: "https://issuer.example".to_owned(),
        audience: "torviello-engine".to_owned(),
        jwks_url: jwks_url.to_owned(),
        clock_skew_seconds: 60,
    }
}

fn jwk(json: &str) -> Jwk {
    serde_json::from_str(json).expect("jwk")
}

fn fixture_keys() -> JwkSet {
    serde_json::from_str(JWKS).expect("jwks")
}

fn aged(seconds: u64) -> Instant {
    Instant::now()
        .checked_sub(Duration::from_secs(seconds))
        .expect("monotonic clock is older than the age")
}

#[test]
fn es256_and_ps256_tokens_verify_only_against_a_key_of_the_same_algorithm() {
    let ec = verify_oidc_token(ES_VALID, &jwk(EC_JWK), &settings("")).expect("es256");
    assert_eq!(ec.subject, "ec-user");
    assert_eq!(ec.scopes, ["read", "write"]);
    let ps = verify_oidc_token(PS_VALID, &jwk(RSA_PS_JWK), &settings("")).expect("ps256");
    assert_eq!(ps.subject, "ps-user");
    let rs_key = fixture_keys().find("test-key-1").cloned().expect("key");
    for (token, wrong) in [(ES_VALID, &rs_key), (PS_VALID, &rs_key)] {
        assert!(matches!(
            verify_oidc_token(token, wrong, &settings("")),
            Err(AppError::Unauthorized)
        ));
    }
    assert!(matches!(
        verify_oidc_token(ES_VALID, &jwk(RSA_PS_JWK), &settings("")),
        Err(AppError::Unauthorized)
    ));
}

#[test]
fn a_validly_signed_token_with_an_empty_subject_is_refused() {
    assert!(matches!(
        verify_oidc_token(ES_EMPTY_SUB, &jwk(EC_JWK), &settings("")),
        Err(AppError::Unauthorized)
    ));
}

fn serve_counting(body: &'static str, hits: Arc<AtomicUsize>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut buffer = [0_u8; 4096];
            let _ = stream.read(&mut buffer);
            hits.fetch_add(1, Ordering::SeqCst);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    format!("http://{address}/jwks")
}

#[tokio::test]
async fn a_declared_oversized_jwks_is_refused_before_reading_the_body() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut buffer = [0_u8; 4096];
        let _ = stream.read(&mut buffer);
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            MAX_JWKS_BYTES + 1
        );
    });
    let verifier =
        OidcVerifier::new(settings(&format!("http://{address}/jwks"))).expect("verifier");
    assert!(matches!(
        verifier.verify(VALID.trim()).await,
        Err(AppError::Unavailable)
    ));
}

#[tokio::test]
async fn a_cache_that_lacks_the_kid_past_the_retry_window_is_refetched() {
    let hits = Arc::new(AtomicUsize::new(0));
    let verifier =
        OidcVerifier::new(settings(&serve_counting(JWKS, Arc::clone(&hits)))).expect("verifier");
    *verifier.cache.write().await = Some(CachedJwks {
        keys: JwkSet { keys: Vec::new() },
        fetched_at: aged(JWKS_UNKNOWN_KID_RETRY.as_secs() + 20),
    });
    let principal = verifier.verify(VALID.trim()).await.expect("refetched");
    assert_eq!(principal.subject, "user-1");
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

/// Park a `verify` on the refresh lock after it has passed the first cache
/// check, publish `keys` as another request's fetch result, then let it run.
async fn verify_after_a_concurrent_fetch(keys: JwkSet) -> AppResult<Principal> {
    let verifier =
        Arc::new(OidcVerifier::new(settings("http://127.0.0.1:1/jwks")).expect("verifier"));
    let guard = verifier.refresh.lock().await;
    let waiting = {
        let verifier = Arc::clone(&verifier);
        tokio::spawn(async move { verifier.verify(VALID.trim()).await })
    };
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert!(
        !waiting.is_finished(),
        "verify must be waiting for the lock"
    );
    *verifier.cache.write().await = Some(CachedJwks {
        keys,
        fetched_at: Instant::now(),
    });
    drop(guard);
    waiting.await.expect("task")
}

#[tokio::test]
async fn a_request_that_waited_for_the_refresh_lock_uses_the_key_another_fetched() {
    // The JWKS URL is dead, so success proves the cache was used, not a fetch.
    let principal = verify_after_a_concurrent_fetch(fixture_keys())
        .await
        .expect("served from the cache");
    assert_eq!(principal.subject, "user-1");
}

#[tokio::test]
async fn a_request_that_waited_for_the_refresh_lock_honours_the_unknown_kid_backoff() {
    // Unauthorized (not Unavailable) means no second fetch was attempted.
    assert!(matches!(
        verify_after_a_concurrent_fetch(JwkSet { keys: Vec::new() }).await,
        Err(AppError::Unauthorized)
    ));
}
