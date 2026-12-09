// Copyright (c) 2026 Torviello.
//! `torviello.v1` message codec: pure functions, no sockets, no models.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::error::AppError;

pub const SUBPROTOCOL: &str = "torviello.v1";
pub const VERSION: u64 = 1;
const MAX_ID_BYTES: usize = 64;

/// Close codes from the contract.
pub mod close {
    pub const NORMAL: u16 = 1000;
    pub const GOING_AWAY: u16 = 1001;
    pub const UNSUPPORTED: u16 = 1003;
    pub const TOO_BIG: u16 = 1009;
    pub const INTERNAL: u16 = 1011;
    pub const PROTOCOL: u16 = 4400;
}

/// Which socket a session serves; decides the accepted media message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Classify,
    Detect,
}

impl Kind {
    fn media_type(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Classify | Self::Detect => "image",
        }
    }
}

/// Optional per-message inference options.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    pub top_k: Option<u32>,
    pub confidence: Option<f32>,
    pub iou: Option<f32>,
    pub max_detections: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Client {
    Config {
        id: Option<String>,
        model_id: String,
    },
    Media {
        id: Option<String>,
        data: Vec<u8>,
        options: Options,
    },
    Ping {
        id: Option<String>,
    },
    Close,
}

/// A parse failure. `fatal` violations close the session with 4400; the rest
/// are answered with an error message and the session continues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub fatal: bool,
    pub id: Option<String>,
    pub error: &'static str,
}

fn fatal(error: &'static str) -> Rejection {
    Rejection {
        fatal: true,
        id: None,
        error,
    }
}

fn recoverable(id: Option<String>) -> Rejection {
    Rejection {
        fatal: false,
        id,
        error: "invalid_input",
    }
}

fn read_id(object: &serde_json::Map<String, Value>) -> Result<Option<String>, Rejection> {
    match object.get("id") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(id))
            if !id.is_empty()
                && id.len() <= MAX_ID_BYTES
                && id.bytes().all(|byte| byte.is_ascii_graphic()) =>
        {
            Ok(Some(id.clone()))
        }
        Some(_) => Err(fatal("invalid_input")),
    }
}

fn unit(object: &serde_json::Map<String, Value>, key: &str) -> Result<Option<f32>, ()> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let number = value.as_f64().ok_or(())?;
            if (0.0..=1.0).contains(&number) {
                #[allow(clippy::cast_possible_truncation)]
                Ok(Some(number as f32))
            } else {
                Err(())
            }
        }
    }
}

fn bounded(object: &serde_json::Map<String, Value>, key: &str) -> Result<Option<u32>, ()> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let number = value.as_u64().ok_or(())?;
            if (1..=1_000).contains(&number) {
                Ok(Some(u32::try_from(number).map_err(|_| ())?))
            } else {
                Err(())
            }
        }
    }
}

/// Parse one text frame for a session of `kind`.
pub fn parse(text: &str, kind: Kind) -> Result<Client, Rejection> {
    let value: Value = serde_json::from_str(text).map_err(|_| fatal("invalid_input"))?;
    let Value::Object(object) = value else {
        return Err(fatal("invalid_input"));
    };
    if object.get("v").and_then(Value::as_u64) != Some(VERSION) {
        return Err(fatal("invalid_input"));
    }
    let id = read_id(&object)?;
    let message_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| fatal("invalid_input"))?;
    match message_type {
        "config" => {
            let model_id = object
                .get("model_id")
                .and_then(Value::as_str)
                .ok_or_else(|| recoverable(id.clone()))?;
            crate::model::validate_model_id(model_id).map_err(|_| recoverable(id.clone()))?;
            Ok(Client::Config {
                id,
                model_id: model_id.to_owned(),
            })
        }
        "ping" => Ok(Client::Ping { id }),
        "close" => Ok(Client::Close),
        media if media == kind.media_type() => {
            let encoded = object
                .get("data")
                .and_then(Value::as_str)
                .ok_or_else(|| recoverable(id.clone()))?;
            let data = STANDARD
                .decode(encoded)
                .ok()
                .filter(|bytes| !bytes.is_empty())
                .ok_or_else(|| recoverable(id.clone()))?;
            let options = Options {
                top_k: bounded(&object, "top_k").map_err(|()| recoverable(id.clone()))?,
                confidence: unit(&object, "confidence_threshold")
                    .map_err(|()| recoverable(id.clone()))?,
                iou: unit(&object, "iou_threshold").map_err(|()| recoverable(id.clone()))?,
                max_detections: bounded(&object, "max_detections")
                    .map_err(|()| recoverable(id.clone()))?,
            };
            Ok(Client::Media { id, data, options })
        }
        _ => Err(fatal("invalid_input")),
    }
}

/// Server message skeleton: version, type, correlation id, optional client id.
#[must_use]
pub fn message(kind: &str, correlation_id: &str, id: Option<&str>, body: Value) -> Value {
    let mut out = json!({"v": VERSION, "type": kind, "correlation_id": correlation_id});
    if let Some(id) = id {
        out["id"] = json!(id);
    }
    if let (Some(target), Value::Object(extra)) = (out.as_object_mut(), body) {
        target.extend(extra);
    }
    out
}

/// Error message carrying only the stable code and a fixed safe sentence.
#[must_use]
pub fn error_message(correlation_id: &str, id: Option<&str>, error: &AppError) -> Value {
    message(
        "error",
        correlation_id,
        id,
        json!({"code": error.code(), "message": error.to_string()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio(extra: &str) -> String {
        format!(r#"{{"v":1,"type":"audio","data":"AAEC"{extra}}}"#)
    }

    #[test]
    fn config_ping_close_and_media_parse() {
        assert_eq!(
            parse(
                r#"{"v":1,"type":"config","id":"c1","model_id":"demo"}"#,
                Kind::Audio
            ),
            Ok(Client::Config {
                id: Some("c1".to_owned()),
                model_id: "demo".to_owned()
            })
        );
        assert_eq!(
            parse(r#"{"v":1,"type":"ping"}"#, Kind::Audio),
            Ok(Client::Ping { id: None })
        );
        assert_eq!(
            parse(r#"{"v":1,"type":"close"}"#, Kind::Detect),
            Ok(Client::Close)
        );
        assert_eq!(
            parse(&audio(""), Kind::Audio),
            Ok(Client::Media {
                id: None,
                data: vec![0, 1, 2],
                options: Options::default()
            })
        );
    }

    #[test]
    fn media_options_are_validated() {
        let image = |extra: &str| {
            parse(
                &format!(r#"{{"v":1,"type":"image","data":"AAEC"{extra}}}"#),
                Kind::Detect,
            )
        };
        assert_eq!(
            image(r#","top_k":3,"confidence_threshold":0.5,"iou_threshold":1,"max_detections":9"#),
            Ok(Client::Media {
                id: None,
                data: vec![0, 1, 2],
                options: Options {
                    top_k: Some(3),
                    confidence: Some(0.5),
                    iou: Some(1.0),
                    max_detections: Some(9)
                }
            })
        );
        for bad in [
            r#","top_k":0"#,
            r#","top_k":1001"#,
            r#","confidence_threshold":2"#,
            r#","max_detections":"x""#,
        ] {
            assert_eq!(image(bad), Err(recoverable(None)), "{bad}");
        }
    }

    #[test]
    fn structural_violations_are_fatal() {
        for bad in [
            "{not json",
            "[]",
            "\"text\"",
            r#"{"type":"ping"}"#,
            r#"{"v":2,"type":"ping"}"#,
            r#"{"v":1}"#,
            r#"{"v":1,"type":"teleport"}"#,
            r#"{"v":1,"type":"ping","id":""}"#,
            r#"{"v":1,"type":"ping","id":7}"#,
        ] {
            assert!(
                matches!(parse(bad, Kind::Audio), Err(Rejection { fatal: true, .. })),
                "{bad}"
            );
        }
        assert!(
            parse(
                &format!(r#"{{"v":1,"type":"ping","id":"{}"}}"#, "x".repeat(65)),
                Kind::Audio
            )
            .is_err()
        );
    }

    #[test]
    fn media_of_the_wrong_kind_is_fatal_and_bad_payloads_are_recoverable() {
        assert!(matches!(
            parse(&audio(""), Kind::Classify),
            Err(Rejection { fatal: true, .. })
        ));
        assert!(matches!(
            parse(r#"{"v":1,"type":"image","data":"AA=="}"#, Kind::Audio),
            Err(Rejection { fatal: true, .. })
        ));
        for bad in [
            r#"{"v":1,"type":"audio","id":"x","data":"***"}"#,
            r#"{"v":1,"type":"audio","id":"x","data":""}"#,
            r#"{"v":1,"type":"audio","id":"x"}"#,
            r#"{"v":1,"type":"config","id":"x","model_id":"../up"}"#,
            r#"{"v":1,"type":"config","id":"x"}"#,
        ] {
            assert_eq!(
                parse(bad, Kind::Audio),
                Err(recoverable(Some("x".to_owned()))),
                "{bad}"
            );
        }
    }

    #[test]
    fn server_messages_carry_version_type_correlation_and_the_client_id() {
        let ready = message("ready", "corr", Some("c1"), json!({"model_id": "demo"}));
        assert_eq!(ready["v"], 1);
        assert_eq!(ready["type"], "ready");
        assert_eq!(ready["correlation_id"], "corr");
        assert_eq!(ready["id"], "c1");
        assert_eq!(ready["model_id"], "demo");
        assert!(message("pong", "corr", None, json!({})).get("id").is_none());
        let error = error_message("corr", Some("a"), &AppError::ModelNotReady);
        assert_eq!(error["code"], "model.not_ready");
        assert_eq!(error["message"], "model asset is not ready");
    }
}
