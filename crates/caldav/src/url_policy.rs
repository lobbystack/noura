//! URL normalization, transport security, and redirect credential policies.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::Url;

use crate::CalDavError;

/// Normalize a user-entered CalDAV server URL.
///
/// - Defaults to `https://` when no scheme is provided.
/// - Permits `http://` only when the user explicitly entered `http://` for a
///   loopback or private LAN host (e.g. `localhost`, `127.0.0.1`, `192.168.x.x`,
///   `*.local`).
/// - Rejects embedded credentials (`user:pass@host`), fragments, and other schemes.
pub fn normalize_server_url(raw: &str) -> Result<Url, CalDavError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CalDavError::InvalidUrl(
            "Enter a CalDAV server address.".to_owned(),
        ));
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let mut url = Url::parse(&with_scheme)
        .map_err(|_| CalDavError::InvalidUrl("The server address isn't a valid URL.".to_owned()))?;

    if !url.username().is_empty() || url.password().is_some() {
        return Err(CalDavError::InvalidUrl(
            "Enter your username and password in their fields, not in the URL.".to_owned(),
        ));
    }
    url.set_fragment(None);

    match url.scheme() {
        "https" => {}
        "http" => {
            if !is_local_or_lan_host(&url) {
                return Err(CalDavError::InsecureUrl);
            }
        }
        _ => {
            return Err(CalDavError::InvalidUrl(
                "Use an https:// CalDAV server address.".to_owned(),
            ));
        }
    }

    if url.host_str().is_none() {
        return Err(CalDavError::InvalidUrl(
            "The server address is missing a host name.".to_owned(),
        ));
    }

    Ok(url)
}

/// Whether `url` points to loopback or a private local network host.
pub fn is_local_or_lan_host(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host_lower = host.trim_end_matches('.').to_ascii_lowercase();
    if host_lower == "localhost"
        || host_lower.ends_with(".localhost")
        || host_lower.ends_with(".local")
    {
        return true;
    }
    let unbracketed = host_lower
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&host_lower);
    match unbracketed.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => is_private_v4(v4),
        Ok(IpAddr::V6(v6)) => is_private_v6(v6),
        Err(_) => false,
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() {
        return true;
    }
    let segments = ip.segments();
    // Unique local (fc00::/7) or link-local (fe80::/10).
    (segments[0] & 0xfe00) == 0xfc00 || (segments[0] & 0xffc0) == 0xfe80
}

/// Check whether two URLs share the exact same scheme, host, and effective port.
pub fn is_same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str().map(str::to_ascii_lowercase) == b.host_str().map(str::to_ascii_lowercase)
        && a.port_or_known_default() == b.port_or_known_default()
}

/// Whether `url` is a verified HTTPS iCloud endpoint (`*.icloud.com` on port 443).
pub fn is_icloud_https(url: &Url) -> bool {
    if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    lower == "icloud.com" || lower.ends_with(".icloud.com")
}

/// Decide whether `Authorization` may be forwarded when following a redirect
/// from `from` to `to`.
///
/// Never allows an HTTPS -> HTTP downgrade (callers must reject the redirect).
pub fn check_redirect(from: &Url, to: &Url) -> Result<bool, CalDavError> {
    if !matches!(to.scheme(), "https" | "http") {
        return Err(CalDavError::InvalidUrl(
            "The server redirected to an unsupported address.".to_owned(),
        ));
    }
    if from.scheme() == "https" && to.scheme() == "http" {
        return Err(CalDavError::InsecureRedirect);
    }
    let keep_auth = is_same_origin(from, to) || (is_icloud_https(from) && is_icloud_https(to));
    Ok(keep_auth)
}

/// Resolve a server-returned `href` against `base`, refusing scheme downgrades.
pub fn resolve_href(base: &Url, href: &str) -> Result<Url, CalDavError> {
    let trimmed = href.trim();
    if trimmed.is_empty() {
        return Err(CalDavError::MalformedResponse);
    }
    let resolved = base
        .join(trimmed)
        .map_err(|_| CalDavError::MalformedResponse)?;
    if !matches!(resolved.scheme(), "https" | "http") {
        return Err(CalDavError::MalformedResponse);
    }
    if base.scheme() == "https" && resolved.scheme() == "http" {
        return Err(CalDavError::InsecureRedirect);
    }
    Ok(resolved)
}

/// Well-known discovery URL (`<origin>/.well-known/caldav`) for `server_url`.
pub fn well_known_url(server_url: &Url) -> Option<Url> {
    server_url.join("/.well-known/caldav").ok()
}
