//! The HTTP/1.1 the proxy speaks: one request head per connection, either
//! `CONNECT host:port` or an absolute-form `http://` request.

use std::net::IpAddr;

use base64::Engine as _;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use url::{Host, Url};

/// The largest request head the proxy reads.
const MAX_HEAD_BYTES: usize = 16 * 1024;
const MAX_HEADERS: usize = 64;

/// A parsed request head.
#[derive(Debug)]
pub(super) struct Head {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, Vec<u8>)>,
}

impl Head {
    fn header(&self, name: &str) -> Option<&[u8]> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_slice())
    }

    /// The token in `Proxy-Authorization: Basic base64(user:token)`. The
    /// user name is ignored.
    pub fn proxy_token(&self) -> Option<String> {
        let value = std::str::from_utf8(self.header("proxy-authorization")?).ok()?;
        let (scheme, encoded) = value.trim().split_once(' ')?;
        if !scheme.eq_ignore_ascii_case("basic") {
            return None;
        }
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .ok()?;
        let decoded = String::from_utf8(decoded).ok()?;
        let (_, token) = decoded.split_once(':')?;
        (!token.is_empty()).then(|| token.to_owned())
    }
}

/// Reads one request head. Returns the head and the bytes the client sent
/// after it, or `None` when the client closed, sent too much or sent
/// something that isn't HTTP.
pub(super) async fn read_head(stream: &mut TcpStream) -> Option<(Head, Vec<u8>)> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    loop {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
        let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
        let mut request = httparse::Request::new(&mut headers);
        match request.parse(&buffer) {
            Ok(httparse::Status::Complete(length)) => {
                let head = Head {
                    method: request.method?.to_owned(),
                    target: request.path?.to_owned(),
                    headers: request
                        .headers
                        .iter()
                        .map(|header| (header.name.to_owned(), header.value.to_vec()))
                        .collect(),
                };
                let rest = buffer[length..].to_vec();
                return Some((head, rest));
            }
            Ok(httparse::Status::Partial) if buffer.len() < MAX_HEAD_BYTES => {}
            _ => return None,
        }
    }
}

/// Where a request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TargetHost {
    Name(String),
    Ip(IpAddr),
}

impl TargetHost {
    /// The host as the proxy reports and matches it: a lowercase name
    /// without a trailing dot, or an address.
    pub fn text(&self) -> String {
        match self {
            Self::Name(name) => name.clone(),
            Self::Ip(address) => address.to_string(),
        }
    }
}

/// What the client asked for.
#[derive(Debug, Clone)]
pub(super) struct Target {
    pub host: TargetHost,
    pub port: u16,
    /// For a plain HTTP request: the path and query to send upstream.
    pub origin_form: Option<String>,
    /// The `host[:port]` for the upstream `Host` header.
    pub authority: String,
}

/// Parses the request's target. `None` for anything but `CONNECT
/// host:port` and an absolute `http://` URL without user info.
pub(super) fn target(head: &Head) -> Option<Target> {
    if head.method.eq_ignore_ascii_case("CONNECT") {
        let url = Url::parse(&format!("http://{}/", head.target)).ok()?;
        // The authority must be all there is: no user info, and a port.
        if !url.username().is_empty() || url.password().is_some() {
            return None;
        }
        let port = explicit_port(&head.target)?;
        let host = target_host(url.host()?)?;
        return Some(Target {
            authority: head.target.clone(),
            host,
            port,
            origin_form: None,
        });
    }
    let url = Url::parse(&head.target).ok()?;
    if url.scheme() != "http"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.cannot_be_a_base()
    {
        return None;
    }
    let port = url.port_or_known_default()?;
    let host = target_host(url.host()?)?;
    let authority = match url.port() {
        Some(port) => format!("{}:{port}", url.host_str()?),
        None => url.host_str()?.to_owned(),
    };
    let mut origin_form = url.path().to_owned();
    if let Some(query) = url.query() {
        origin_form.push('?');
        origin_form.push_str(query);
    }
    Some(Target {
        host,
        port,
        origin_form: Some(origin_form),
        authority,
    })
}

/// The port of a `CONNECT` authority, which must name one.
fn explicit_port(authority: &str) -> Option<u16> {
    let (_, port) = authority.rsplit_once(':')?;
    if port.is_empty() || port.contains(']') {
        return None;
    }
    let port: u16 = port.parse().ok()?;
    (port != 0).then_some(port)
}

fn target_host(host: Host<&str>) -> Option<TargetHost> {
    Some(match host {
        Host::Domain(name) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            if name.is_empty() {
                return None;
            }
            TargetHost::Name(name)
        }
        Host::Ipv4(address) => TargetHost::Ip(IpAddr::V4(address)),
        Host::Ipv6(address) => TargetHost::Ip(IpAddr::V6(address)),
    })
}

/// Headers that describe one hop, which the proxy never forwards.
const HOP_BY_HOP: &[&str] = &[
    "connection",
    "proxy-connection",
    "keep-alive",
    "proxy-authorization",
    "proxy-authenticate",
    "te",
    "trailer",
    "upgrade",
    "host",
];

/// The head the proxy sends upstream for a plain HTTP request: origin
/// form, the target's own `Host`, `Connection: close`, no proxy headers,
/// and `injected` in place of any header of the same name. Returns the
/// head and the body's length, or `None` for a chunked request body,
/// which the proxy doesn't forward.
pub(super) fn upstream_head(
    head: &Head,
    target: &Target,
    injected: &[(String, String)],
) -> Option<(Vec<u8>, u64)> {
    if head.header("transfer-encoding").is_some() {
        return None;
    }
    let body = match head.header("content-length") {
        Some(value) => std::str::from_utf8(value).ok()?.trim().parse().ok()?,
        None => 0,
    };
    let mut out = Vec::with_capacity(1024);
    out.extend_from_slice(head.method.as_bytes());
    out.push(b' ');
    out.extend_from_slice(target.origin_form.as_deref().unwrap_or("/").as_bytes());
    out.extend_from_slice(b" HTTP/1.1\r\nHost: ");
    out.extend_from_slice(target.authority.as_bytes());
    out.extend_from_slice(b"\r\n");
    for (name, value) in &head.headers {
        let lower = name.to_ascii_lowercase();
        if HOP_BY_HOP.contains(&lower.as_str())
            || injected
                .iter()
                .any(|(added, _)| added.eq_ignore_ascii_case(name))
        {
            continue;
        }
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(value);
        out.extend_from_slice(b"\r\n");
    }
    for (name, value) in injected {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(value.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    Some((out, body))
}

/// A response that ends the connection, with `reason` as both the status
/// line's reason and the body, so a client that shows either shows why.
pub(super) fn refusal(status: u16, reason: &str, challenge: bool) -> Vec<u8> {
    let phrase: String = reason
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect();
    let body = format!("{phrase}\n");
    let mut out = format!(
        "HTTP/1.1 {status} {phrase}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nX-Noura-Proxy: refused\r\n",
        body.len()
    );
    if challenge {
        out.push_str("Proxy-Authenticate: Basic realm=\"Noura\"\r\n");
    }
    out.push_str("\r\n");
    out.push_str(&body);
    out.into_bytes()
}

pub(super) const CONNECTED: &[u8] = b"HTTP/1.1 200 Connection established\r\n\r\n";

#[cfg(test)]
mod tests {
    use super::*;

    fn head(method: &str, target: &str, headers: &[(&str, &str)]) -> Head {
        Head {
            method: method.into(),
            target: target.into(),
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).into(), value.as_bytes().to_vec()))
                .collect(),
        }
    }

    #[test]
    fn connect_targets_need_a_port_and_no_user_info() {
        let parsed = target(&head("CONNECT", "Example.COM.:443", &[])).unwrap();
        assert_eq!(parsed.host, TargetHost::Name("example.com".into()));
        assert_eq!(parsed.port, 443);
        let parsed = target(&head("CONNECT", "[::1]:8443", &[])).unwrap();
        assert_eq!(parsed.host, TargetHost::Ip("::1".parse().unwrap()));
        for bad in [
            "example.com",
            "example.com:",
            "example.com:0",
            "user@example.com:443",
            "[::1]",
            "example.com:99999",
        ] {
            assert!(target(&head("CONNECT", bad, &[])).is_none(), "{bad}");
        }
    }

    #[test]
    fn plain_requests_must_be_absolute_http() {
        let parsed = target(&head("GET", "http://example.com/a?b=c", &[])).unwrap();
        assert_eq!(parsed.port, 80);
        assert_eq!(parsed.origin_form.as_deref(), Some("/a?b=c"));
        assert_eq!(parsed.authority, "example.com");
        for bad in [
            "/relative",
            "https://example.com/",
            "ftp://example.com/",
            "http://user:pass@example.com/",
        ] {
            assert!(target(&head("GET", bad, &[])).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_upstream_head_drops_proxy_headers_and_pins_the_host() {
        let request = head(
            "POST",
            "http://example.com:8080/upload",
            &[
                ("Host", "elsewhere.example"),
                ("Proxy-Authorization", "Basic abc"),
                ("Connection", "keep-alive"),
                ("Content-Length", "5"),
                ("Authorization", "Bearer theirs"),
            ],
        );
        let parsed = target(&request).unwrap();
        let injected = [("Authorization".to_owned(), "Bearer ours".to_owned())];
        let (bytes, body) = upstream_head(&request, &parsed, &injected).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(body, 5);
        assert!(text.starts_with("POST /upload HTTP/1.1\r\nHost: example.com:8080\r\n"));
        assert!(!text.contains("elsewhere"));
        assert!(!text.contains("Proxy-Authorization"));
        assert!(!text.contains("theirs"));
        assert!(text.contains("Authorization: Bearer ours\r\n"));
        assert!(text.ends_with("Connection: close\r\n\r\n"));
        let chunked = head(
            "POST",
            "http://example.com/",
            &[("Transfer-Encoding", "chunked")],
        );
        assert!(upstream_head(&chunked, &target(&chunked).unwrap(), &[]).is_none());
    }

    #[test]
    fn tokens_come_from_basic_proxy_authorization() {
        let encoded = base64::engine::general_purpose::STANDARD.encode("noura:abc123");
        let with = head(
            "CONNECT",
            "example.com:443",
            &[("Proxy-Authorization", &format!("Basic {encoded}"))],
        );
        assert_eq!(with.proxy_token().as_deref(), Some("abc123"));
        let bearer = head(
            "CONNECT",
            "example.com:443",
            &[("Proxy-Authorization", "Bearer abc123")],
        );
        assert_eq!(bearer.proxy_token(), None);
        assert_eq!(head("CONNECT", "example.com:443", &[]).proxy_token(), None);
    }
}
