// Copyright (c) 2026 Torviello.
//! Which requests are Serve's own (FR-2). A browser sends `Host` for the name it
//! was asked to reach, so a foreign name that resolves to this computer is seen,
//! and `Origin` for the page that asks. Not every request of a page carries an
//! `Origin`; `Sec-Fetch-Site` says for all of them where they came from.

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

/// What a browser says of how a request came about; a program says nothing. An
/// empty value stands for a header that was repeated or cannot be read.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fetch<'a> {
    /// `Sec-Fetch-Site`.
    pub site: Option<&'a str>,
    /// `Sec-Fetch-Mode`.
    pub mode: Option<&'a str>,
    /// `Sec-Fetch-Dest`.
    pub dest: Option<&'a str>,
}

/// Serve's own page, an address typed or bookmarked, and programs pass. What
/// another page asks for does not, except a link to Serve's page. Another port
/// of this computer is another page (`same-site`).
pub fn fetched(method: &str, path: &str, fetch: Fetch<'_>) -> Result<(), Refused> {
    let Fetch { site, mode, dest } = fetch;
    if [site, mode, dest].contains(&Some("")) {
        return Err(Refused::Origin);
    }
    if matches!(site, None | Some("same-origin" | "none")) {
        return Ok(());
    }
    let call = ["/api", "/engine"].iter().any(|root| {
        path.strip_prefix(root)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    let followed = mode == Some("navigate") && dest == Some("document");
    if method == "GET" && followed && !call {
        Ok(())
    } else {
        Err(Refused::Origin)
    }
}
