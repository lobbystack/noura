//! Which addresses an Orb's browser may show.
//!
//! The controller opens `http`, `https`, `about:blank`, and `file` inside
//! the run's workspace. A page that reaches Chrome's own pages
//! (`chrome://`, `devtools://`, extensions, `view-source:`) or a file
//! outside the workspace by any route goes back to `about:blank`.

use std::path::{Path, PathBuf};

use url::Url;

/// Why the controller refused an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// Not a URL.
    Invalid,
    /// Chrome's own pages, extensions, `view-source:`, `javascript:` and
    /// other schemes an Orb doesn't open.
    Scheme,
    /// A `file://` address outside the run's workspace, or any file when
    /// the run has none.
    OutsideWorkspace,
}

impl Blocked {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Invalid => "isn't a web address",
            Self::Scheme => "is a browser page Orbs can't open",
            Self::OutsideWorkspace => "is a file outside the workspace",
        }
    }
}

/// Checks an address the controller is asked to open, and returns it
/// parsed.
pub(crate) fn check_open(address: &str, workspace: Option<&Path>) -> Result<String, Blocked> {
    let url = Url::parse(address.trim()).map_err(|_| Blocked::Invalid)?;
    match url.scheme() {
        "http" | "https" => Ok(url.into()),
        "about" if url.path() == "blank" => Ok(url.into()),
        "file" if file_inside(&url, workspace) => Ok(url.into()),
        "file" => Err(Blocked::OutsideWorkspace),
        _ => Err(Blocked::Scheme),
    }
}

/// Whether a page may stay where it went. Pages reach `data:`, `blob:`
/// and `about:srcdoc` on their own, which is fine; Chrome's own pages and
/// files outside the workspace aren't.
pub(crate) fn page_allowed(address: &str, workspace: Option<&Path>) -> Result<(), Blocked> {
    if address.is_empty() {
        return Ok(());
    }
    let Ok(url) = Url::parse(address) else {
        return Ok(());
    };
    match url.scheme() {
        // Chrome's own page for a load that failed.
        "chrome-error" => Ok(()),
        "chrome" | "chrome-untrusted" | "chrome-extension" | "chrome-search" | "devtools"
        | "view-source" => Err(Blocked::Scheme),
        "file" if !file_inside(&url, workspace) => Err(Blocked::OutsideWorkspace),
        _ => Ok(()),
    }
}

/// Whether a `file://` URL names an existing file inside `workspace`,
/// after symlinks resolve.
pub(crate) fn file_inside(url: &Url, workspace: Option<&Path>) -> bool {
    let Some(workspace) = workspace else {
        return false;
    };
    if url.host_str().is_some_and(|host| !host.is_empty()) {
        return false;
    }
    let Ok(path) = url.to_file_path() else {
        return false;
    };
    let (Ok(path), Ok(root)) = (real(&path), real(workspace)) else {
        return false;
    };
    path.starts_with(root)
}

fn real(path: &Path) -> std::io::Result<PathBuf> {
    crate::folders::real_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_web_pages_and_workspace_files_only() {
        let workspace = tempfile::tempdir().unwrap();
        let inside = workspace.path().join("page.html");
        std::fs::write(&inside, "<p>hi</p>").unwrap();
        let outside = tempfile::NamedTempFile::new().unwrap();
        let file = |path: &Path| {
            Url::from_file_path(real(path).unwrap())
                .unwrap()
                .to_string()
        };

        assert!(check_open("https://example.com/a", None).is_ok());
        assert!(check_open("http://example.com", None).is_ok());
        assert!(check_open("about:blank", None).is_ok());
        assert_eq!(check_open("chrome://settings", None), Err(Blocked::Scheme));
        assert_eq!(
            check_open("devtools://devtools/bundled/inspector.html", None),
            Err(Blocked::Scheme)
        );
        assert_eq!(
            check_open("view-source:https://example.com", None),
            Err(Blocked::Scheme)
        );
        assert_eq!(
            check_open("javascript:alert(1)", None),
            Err(Blocked::Scheme)
        );
        assert_eq!(check_open("data:text/html,hi", None), Err(Blocked::Scheme));
        assert_eq!(check_open("about:settings", None), Err(Blocked::Scheme));
        assert_eq!(check_open("not a url", None), Err(Blocked::Invalid));

        let inside = file(&inside);
        assert!(check_open(&inside, Some(workspace.path())).is_ok());
        assert_eq!(check_open(&inside, None), Err(Blocked::OutsideWorkspace));
        assert_eq!(
            check_open(&file(outside.path()), Some(workspace.path())),
            Err(Blocked::OutsideWorkspace)
        );
        let escape = format!("{}/../{}", inside.rsplit_once('/').unwrap().0, "x");
        assert_eq!(
            check_open(&escape, Some(workspace.path())),
            Err(Blocked::OutsideWorkspace)
        );
    }

    #[test]
    fn pages_may_not_stay_on_browser_pages_or_outside_files() {
        let workspace = tempfile::tempdir().unwrap();
        assert!(page_allowed("https://example.com", None).is_ok());
        assert!(page_allowed("data:text/html,hi", None).is_ok());
        assert!(page_allowed("blob:https://example.com/1", None).is_ok());
        assert!(page_allowed("about:blank", None).is_ok());
        assert!(page_allowed("chrome-error://chromewebdata/", None).is_ok());
        assert_eq!(page_allowed("chrome://version", None), Err(Blocked::Scheme));
        assert_eq!(
            page_allowed("file:///etc/hosts", Some(workspace.path())),
            Err(Blocked::OutsideWorkspace)
        );
    }
}
