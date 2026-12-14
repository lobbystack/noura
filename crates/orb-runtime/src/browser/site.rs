//! Sites: what a site approval names. A site is a page's registrable
//! domain by the public suffix list, so `www.example.co.uk` and
//! `shop.example.co.uk` are the same site, `example.co.uk`.

use url::Url;

/// The site of the page at `address`: its registrable domain, or its
/// host when the host is an address or has no registrable domain, such
/// as `localhost`. None for pages that aren't on the web, such as
/// `about:blank`.
pub fn site_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host()?;
    let name = match host {
        url::Host::Domain(name) => name.trim_end_matches('.').to_ascii_lowercase(),
        url::Host::Ipv4(address) => return Some(address.to_string()),
        url::Host::Ipv6(address) => return Some(address.to_string()),
    };
    Some(
        psl::domain_str(&name)
            .map(str::to_owned)
            .unwrap_or(name),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_the_registrable_domain() {
        assert_eq!(
            site_of("https://www.example.com/a").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            site_of("https://shop.example.co.uk/").as_deref(),
            Some("example.co.uk")
        );
        assert_eq!(
            site_of("http://news.example/x").as_deref(),
            Some("news.example")
        );
        assert_eq!(
            site_of("https://a.b.github.io/").as_deref(),
            Some("b.github.io")
        );
        assert_eq!(site_of("http://127.0.0.1:8080/").as_deref(), Some("127.0.0.1"));
        assert_eq!(site_of("about:blank"), None);
        assert_eq!(site_of("data:text/html,hi"), None);
    }
}
