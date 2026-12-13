//! Which addresses an Orb's browser may show.
//!
//! The controller opens `http`, `https` and `about:blank`. It refuses
//! files and Chrome's own pages (`chrome://`, `devtools://`, extensions,
//! `view-source:`). A page that reaches one of those by any route goes
//! back to `about:blank`.

use url::Url;

/// Why the controller refused an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Not a URL.
    Invalid,
    /// Chrome's own pages, extensions, `view-source:`, `javascript:`,
    /// `data:` and other schemes an Orb doesn't open.
    Scheme,
    /// A `file://` address. The model reads files with its file tools.
    File,
}

impl Blocked {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Invalid => "isn't a web address",
            Self::Scheme => "is a browser page Orbs can't open",
            Self::File => "is a file, and Orbs' browsers open web pages only",
        }
    }
}

/// Checks an address the controller is asked to open, and returns it
/// parsed.
pub(crate) fn check_open(address: &str) -> Result<String, Blocked> {
    let url = Url::parse(address.trim()).map_err(|_| Blocked::Invalid)?;
    match url.scheme() {
        "http" | "https" => Ok(url.into()),
        "about" if url.path() == "blank" => Ok(url.into()),
        "file" => Err(Blocked::File),
        _ => Err(Blocked::Scheme),
    }
}

/// Whether a page may stay where it went. Pages reach `data:`, `blob:`
/// and `about:srcdoc` on their own, which is fine; Chrome's own pages and
/// files aren't.
pub(crate) fn page_allowed(address: &str) -> Result<(), Blocked> {
    let Ok(url) = Url::parse(address) else {
        return Ok(());
    };
    match url.scheme() {
        // Chrome's own page for a load that failed.
        "chrome-error" => Ok(()),
        "chrome" | "chrome-untrusted" | "chrome-extension" | "chrome-search" | "devtools"
        | "view-source" => Err(Blocked::Scheme),
        "file" => Err(Blocked::File),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_web_pages_only() {
        assert!(check_open("https://example.com/a").is_ok());
        assert!(check_open("http://example.com").is_ok());
        assert!(check_open("about:blank").is_ok());
        assert_eq!(check_open("chrome://settings"), Err(Blocked::Scheme));
        assert_eq!(
            check_open("devtools://devtools/bundled/inspector.html"),
            Err(Blocked::Scheme)
        );
        assert_eq!(
            check_open("view-source:https://example.com"),
            Err(Blocked::Scheme)
        );
        assert_eq!(check_open("javascript:alert(1)"), Err(Blocked::Scheme));
        assert_eq!(check_open("data:text/html,hi"), Err(Blocked::Scheme));
        assert_eq!(check_open("about:settings"), Err(Blocked::Scheme));
        assert_eq!(check_open("file:///etc/hosts"), Err(Blocked::File));
        assert_eq!(check_open("FILE:///C:/Windows/win.ini"), Err(Blocked::File));
        assert_eq!(check_open("not a url"), Err(Blocked::Invalid));
    }

    #[test]
    fn pages_may_not_stay_on_browser_pages_or_files() {
        assert!(page_allowed("https://example.com").is_ok());
        assert!(page_allowed("data:text/html,hi").is_ok());
        assert!(page_allowed("blob:https://example.com/1").is_ok());
        assert!(page_allowed("about:blank").is_ok());
        assert!(page_allowed("").is_ok());
        assert!(page_allowed("chrome-error://chromewebdata/").is_ok());
        assert_eq!(page_allowed("chrome://version"), Err(Blocked::Scheme));
        assert_eq!(page_allowed("file:///etc/hosts"), Err(Blocked::File));
    }
}
