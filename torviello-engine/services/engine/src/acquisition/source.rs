// Copyright (c) 2026 Torviello.
//! Source URL rules for acquisition: allowlist matching, bounded redirects, and
//! the one Hugging Face URL shape.
use crate::error::{AppError, AppResult};

/// Exact host match, or `*.suffix` entries matching subdomains only.
pub(super) fn host_allowed(host: &str, allowlist: &[String]) -> bool {
    let host = host.to_ascii_lowercase();
    allowlist.iter().any(|allowed| {
        let allowed = allowed.to_ascii_lowercase();
        match allowed.strip_prefix("*.") {
            Some(suffix) => host
                .strip_suffix(suffix)
                .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.')),
            None => allowed == host,
        }
    })
}

const MAX_REDIRECTS: usize = 4;

/// Same rule as a direct source: https, port 443, no credentials, allowlisted host.
pub(super) fn redirect_target_allowed(url: &reqwest::Url, allowlist: &[String]) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && url
            .host_str()
            .is_some_and(|host| host_allowed(host, allowlist))
}

/// Follow a bounded number of redirects, only to allowlisted targets. With
/// `require_https` false only the host rule applies (loopback tests).
pub(super) fn redirect_policy(
    allowlist: Vec<String>,
    require_https: bool,
) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= MAX_REDIRECTS {
            return attempt.stop();
        }
        let allowed = if require_https {
            redirect_target_allowed(attempt.url(), &allowlist)
        } else {
            attempt
                .url()
                .host_str()
                .is_some_and(|host| host_allowed(host, &allowlist))
        };
        if allowed {
            attempt.follow()
        } else {
            attempt.stop()
        }
    })
}

fn is_segment(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Build the only URL shape a Hugging Face source may take.
pub(super) fn huggingface_url(repository: &str, revision: &str, file: &str) -> AppResult<String> {
    let repository_ok = {
        let parts: Vec<&str> = repository.split('/').collect();
        matches!(parts.len(), 1 | 2) && parts.iter().all(|part| is_segment(part))
    };
    let file_ok = file.split('/').all(is_segment);
    if !repository_ok || !is_segment(revision) || !file_ok {
        return Err(AppError::InvalidSource);
    }
    Ok(format!(
        "https://huggingface.co/{repository}/resolve/{revision}/{file}"
    ))
}
