//! Bundled reference docs exposed read-only at `noura-docs://...` (all
//! platforms) and materialized read-only at `<app_data>/docs/<hash>/` as
//! `$NOURA_DOCS` for sandboxed and unsandboxed shell commands.
//!
//! A command in a doc is written for `sh`, and again for Windows
//! PowerShell where that differs. The model reads only the one its
//! commands run in: see [`for_shell`].

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// URI prefix accepted by `read` on Desktop and mobile.
pub(crate) const URI_PREFIX: &str = "noura-docs://";

/// The shell this computer's commands run in, as the docs name it.
const SHELL: &str = if cfg!(windows) { "powershell" } else { "sh" };

/// Every bundled reference file, by relative path, for this computer.
static FILES: LazyLock<Vec<(&str, Cow<'static, str>)>> = LazyLock::new(|| {
    SOURCES
        .iter()
        .map(|&(path, source)| {
            let text = if path.ends_with(".md") {
                Cow::Owned(for_shell(source, SHELL))
            } else {
                Cow::Borrowed(source)
            };
            (path, text)
        })
        .collect()
});

/// `source` without what it says for another shell than `shell`. A line
/// `<!-- sh -->` or `<!-- powershell -->` starts the text for one shell,
/// and `<!-- end -->` ends it.
fn for_shell(source: &str, shell: &str) -> String {
    let mut kept = String::with_capacity(source.len());
    let mut only = None;
    for line in source.split_inclusive('\n') {
        match line.trim_end() {
            "<!-- sh -->" => only = Some("sh"),
            "<!-- powershell -->" => only = Some("powershell"),
            "<!-- end -->" => only = None,
            _ if only.is_none_or(|only| only == shell) => kept.push_str(line),
            _ => {}
        }
    }
    kept
}

/// The same files as they are in the repository.
const SOURCES: &[(&str, &str)] = &[
    (
        "workspace-format.md",
        include_str!("../../docs/workspace-format.md"),
    ),
    ("skills.md", include_str!("../../docs/skills.md")),
    ("orbs.md", include_str!("../../docs/orbs.md")),
    ("mcp.md", include_str!("../../docs/mcp.md")),
    (
        "plugins/README.md",
        include_str!("../../docs/plugins/README.md"),
    ),
    (
        "plugins/js/defaults.js",
        include_str!("../../docs/plugins/js/defaults.js"),
    ),
    (
        "plugins/js/tree.js",
        include_str!("../../docs/plugins/js/tree.js"),
    ),
    (
        "plugins/js/dates.js",
        include_str!("../../docs/plugins/js/dates.js"),
    ),
    (
        "plugins/js/url.js",
        include_str!("../../docs/plugins/js/url.js"),
    ),
    (
        "plugins/js/wit/plugin.wit",
        include_str!("../../../plugin-sdk/wit/plugin.wit"),
    ),
    (
        "plugins/rust-sdk/Cargo.toml",
        include_str!("../../docs/plugins/rust-sdk/Cargo.toml"),
    ),
    (
        "plugins/rust-sdk/src/lib.rs",
        include_str!("../../../plugin-sdk/src/lib.rs"),
    ),
    (
        "plugins/rust-sdk/wit/plugin.wit",
        include_str!("../../../plugin-sdk/wit/plugin.wit"),
    ),
    (
        "examples/skill-example.md",
        include_str!("../../docs/examples/skill-example.md"),
    ),
    (
        "examples/orb-example.md",
        include_str!("../../docs/examples/orb-example.md"),
    ),
    (
        "examples/plugin-example.ts",
        include_str!("../../docs/examples/plugin-example.ts"),
    ),
    (
        "examples/plugin-js/plugin.toml",
        include_str!("../../docs/examples/plugin-js/plugin.toml"),
    ),
    (
        "examples/plugin-js/src/plugin.js",
        include_str!("../../docs/examples/plugin-js/src/plugin.js"),
    ),
    (
        "examples/plugin-js/src/entry.js",
        include_str!("../../docs/examples/plugin-js/src/entry.js"),
    ),
    (
        "examples/plugin-rust/Cargo.toml",
        include_str!("../../docs/examples/plugin-rust/Cargo.toml"),
    ),
    (
        "examples/plugin-rust/plugin.toml",
        include_str!("../../docs/examples/plugin-rust/plugin.toml"),
    ),
    (
        "examples/plugin-rust/src/lib.rs",
        include_str!("../../docs/examples/plugin-rust/src/lib.rs"),
    ),
];

/// Short content hash over every bundled doc file so updated docs land in
/// a clean directory without mixing old and new files.
fn digest() -> String {
    let mut hasher = blake3::Hasher::new();
    for (path, content) in FILES.iter() {
        hasher.update(&(path.len() as u32).to_be_bytes());
        hasher.update(path.as_bytes());
        hasher.update(&(content.len() as u32).to_be_bytes());
        hasher.update(content.as_bytes());
    }
    hasher.finalize().to_hex()[..16].to_owned()
}

/// Look up a bundled document by relative path, rejecting traversal.
pub(crate) fn read_bundled(path: &str) -> Option<&'static str> {
    let clean = path.trim().trim_start_matches('/');
    if clean.is_empty()
        || clean.contains('\\')
        || clean.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return None;
    }
    FILES
        .iter()
        .find(|(known, _)| *known == clean)
        .map(|(_, content)| content.as_ref())
}

/// Whether `raw` points at the bundled documentation namespace (`noura-docs://`,
/// `$NOURA_DOCS/`, or the materialized `docs_dir/`).
pub(crate) fn is_docs_path(raw: &str, docs_dir: Option<&Path>) -> bool {
    raw.starts_with(URI_PREFIX)
        || raw.starts_with("$NOURA_DOCS/")
        || docs_dir.is_some_and(|dir| {
            let prefix = format!("{}/", dir.to_string_lossy().trim_end_matches('/'));
            raw.starts_with(&prefix)
        })
}

/// If `raw` names a bundled doc via `noura-docs://...`, `$NOURA_DOCS/...`,
/// or `docs_dir/...`, return its canonical `noura-docs://` path and content.
pub(crate) fn resolve_read(raw: &str, docs_dir: Option<&Path>) -> Option<(String, &'static str)> {
    let rest = if let Some(rest) = raw.strip_prefix(URI_PREFIX) {
        rest
    } else if let Some(rest) = raw.strip_prefix("$NOURA_DOCS/") {
        rest
    } else {
        let dir = docs_dir?;
        let prefix = format!("{}/", dir.to_string_lossy().trim_end_matches('/'));
        raw.strip_prefix(&prefix)?
    };
    let clean = rest.trim().trim_start_matches('/');
    let content = read_bundled(clean)?;
    Some((format!("{URI_PREFIX}{clean}"), content))
}

/// Materialize bundled docs read-only under `<app_data>/docs/<hash>/`.
pub(crate) fn materialize(app_data: &Path) -> std::io::Result<PathBuf> {
    let root = app_data.join("docs").join(digest());
    for (relative, content) in FILES.iter() {
        let target = root.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let matches =
            std::fs::read_to_string(&target).is_ok_and(|existing| existing == content.as_ref());
        if !matches {
            if target.exists() {
                let mut perms = std::fs::metadata(&target)?.permissions();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    perms.set_mode(0o644);
                    std::fs::set_permissions(&target, perms.clone())?;
                }
                #[cfg(not(unix))]
                #[allow(clippy::permissions_set_readonly_false)]
                {
                    perms.set_readonly(false);
                    std::fs::set_permissions(&target, perms)?;
                }
            }
            let tmp = target.with_extension("tmp");
            std::fs::write(&tmp, content.as_bytes())?;
            set_read_only(&tmp)?;
            std::fs::rename(&tmp, &target)?;
        } else {
            let _ = set_read_only(&target);
        }
    }
    Ok(root)
}

fn set_read_only(path: &Path) -> std::io::Result<()> {
    let mut perms = std::fs::metadata(path)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(0o444);
    }
    #[cfg(not(unix))]
    {
        perms.set_readonly(true);
    }
    std::fs::set_permissions(path, perms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_uri_env_and_materialized_path() {
        let temp = tempfile::tempdir().unwrap();
        let dir = materialize(temp.path()).unwrap();
        let expected = read_bundled("workspace-format.md").unwrap();
        assert_eq!(
            resolve_read("noura-docs://workspace-format.md", Some(&dir)),
            Some(("noura-docs://workspace-format.md".to_owned(), expected))
        );
        assert_eq!(
            resolve_read("$NOURA_DOCS/workspace-format.md", Some(&dir)),
            Some(("noura-docs://workspace-format.md".to_owned(), expected))
        );
        let full = format!("{}/workspace-format.md", dir.display());
        assert_eq!(
            resolve_read(&full, Some(&dir)),
            Some(("noura-docs://workspace-format.md".to_owned(), expected))
        );
        assert_eq!(resolve_read("noura-docs://../secret", Some(&dir)), None);
        assert_eq!(read_bundled("plugins/../orbs.md"), None);
    }

    #[test]
    fn js_plugin_starter_and_wit_are_bundled() {
        let temp = tempfile::tempdir().unwrap();
        let dir = materialize(temp.path()).unwrap();
        for rel in [
            "plugins/README.md",
            "plugins/js/defaults.js",
            "plugins/js/tree.js",
            "plugins/js/dates.js",
            "plugins/js/url.js",
            "plugins/js/wit/plugin.wit",
            "examples/plugin-js/plugin.toml",
            "examples/plugin-js/src/plugin.js",
            "examples/plugin-js/src/entry.js",
        ] {
            let content = read_bundled(rel).unwrap_or_else(|| panic!("missing bundled {rel}"));
            assert!(!content.is_empty(), "empty bundled {rel}");
            assert!(dir.join(rel).is_file(), "not materialized: {rel}");
        }
        assert_eq!(
            read_bundled("plugins/js/wit/plugin.wit"),
            read_bundled("plugins/rust-sdk/wit/plugin.wit")
        );
    }

    /// The model reads the commands for its own shell and no others.
    #[test]
    fn each_shell_reads_its_own_commands() {
        for (path, source) in SOURCES.iter().filter(|(path, _)| path.ends_with(".md")) {
            let (sh, powershell) = (for_shell(source, "sh"), for_shell(source, "powershell"));
            for text in [&sh, &powershell] {
                assert!(!text.contains("<!--"), "{path} keeps a marker");
                assert_eq!(text.matches("```").count() % 2, 0, "{path} cuts a block");
            }
            assert!(
                !sh.contains("powershell") && !sh.contains("$env:"),
                "{path}"
            );
            for unix in ["```sh", "<<'END'", "mkdir -p", "`sed ", "cat >"] {
                assert!(!powershell.contains(unix), "{path} says {unix}");
            }
        }
        let guide = read_bundled("plugins/README.md").unwrap();
        assert!(guide.contains(&format!("```{SHELL}\n")));
    }
}
