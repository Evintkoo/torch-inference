// Copyright (c) 2026 Torviello.
//! Which requests are Serve's own (FR-2). A browser sends `Host` for the name it
//! was asked to reach, so a foreign name that resolves to this computer is seen,
//! and `Origin` for the page that asks.

/// Why a request is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Host,
    Origin,
}

/// `Host` must name Serve's address. `Origin`, which only some requests carry,
/// must be Serve's own page. Both are compared byte for byte: a browser writes
/// them in one way only.
pub fn allowed(host: Option<&str>, origin: Option<&str>, port: u16) -> Result<(), Refused> {
    let own = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    let is_own = |name: &str| own.iter().any(|one| one == name);
    if !host.is_some_and(is_own) {
        return Err(Refused::Host);
    }
    match origin {
        Some(origin) if !origin.strip_prefix("http://").is_some_and(is_own) => Err(Refused::Origin),
        _ => Ok(()),
    }
}
