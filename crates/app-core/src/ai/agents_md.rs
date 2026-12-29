//! Nested `AGENTS.md` files, found the way Codex finds them (`openai/codex`
//! at `3960d8f5`, `codex-rs/core/src/agents_md.rs`, Apache-2.0; see
//! `docs/provenance/codex.md`): a global file in Noura's app data, then
//! the workspace's top folder, then each folder down to the one the run
//! works in. At each level `AGENTS.override.md` takes the place of
//! `AGENTS.md`. The files go into the prompt root first, up to 32 KiB in
//! all: the files nearest the root stay whole, the first that doesn't fit
//! is cut and ends with a note, and the rest stay out.
//!
//! Noura reads the files when a run starts, through `local-core`'s
//! checked read, which keeps each path inside the workspace and refuses a
//! symlink at any level. They are instructions, not data, so an Orb's
//! `reads` don't limit them.

use std::path::Path;

use local_core::WorkspaceEngine;

use super::prompt::ProjectFile;

/// The most bytes of `AGENTS.md` text a run's prompt carries, as Codex's
/// `project_doc_max_bytes` default.
pub(crate) const MAX_BYTES: usize = 32 * 1024;

/// The names Noura looks for at each level, the one that wins first.
const NAMES: [&str; 2] = ["AGENTS.override.md", "AGENTS.md"];

/// The largest file Noura reads at all, cut or not.
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// What ends a file Noura cut to stay within [`MAX_BYTES`].
pub(crate) const CUT_NOTE: &str = "\n\n[Noura cut the rest of this file: the AGENTS.md files \
went past 32 KiB.]";

/// The path the prompt and the chat give the global file, which lives in
/// Noura's app data rather than the workspace.
pub(crate) const GLOBAL: &str = "global";

/// The files a run loaded, root first, and the ones it left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Loaded {
    pub(crate) files: Vec<ProjectFile>,
    /// Each file it cut to fit, by path.
    pub(crate) cut: Vec<String>,
    /// Each file that didn't fit at all, by path.
    pub(crate) dropped: Vec<String>,
}

impl Loaded {
    /// Whether the chat has anything to show.
    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty() && self.dropped.is_empty()
    }
}

/// The folders from the top of the workspace down to `folder`, the top
/// first, as workspace paths: `""`, `Clients`, `Clients/Acme`.
fn levels(folder: &str) -> Vec<String> {
    let mut levels = vec![String::new()];
    let mut path = String::new();
    for part in folder.split('/').filter(|part| !part.is_empty()) {
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(part);
        levels.push(path.clone());
    }
    levels
}

/// The `AGENTS.md` files a run working in `folder` loads: the global one
/// in `app_data`, then one per level of the workspace down to `folder`.
pub(crate) fn load(engine: &WorkspaceEngine, app_data: Option<&Path>, folder: &str) -> Loaded {
    let mut found: Vec<(String, String)> = Vec::new();
    if let Some((name, text)) = app_data.and_then(global) {
        tracing::debug!(name, "a run loads the global AGENTS.md");
        found.push((GLOBAL.to_owned(), text));
    }
    for level in levels(folder) {
        for name in NAMES {
            let path = if level.is_empty() {
                name.to_owned()
            } else {
                format!("{level}/{name}")
            };
            match engine.read_instructions_file(&path, MAX_FILE_BYTES) {
                Ok(None) => continue,
                Ok(Some(text)) => found.push((path, text)),
                // A file Noura refuses still takes its level: an
                // `AGENTS.md` beside a refused override stays out too.
                Err(error) => {
                    tracing::warn!(code = %error.code, %path, "a run left out an AGENTS.md file");
                }
            }
            break;
        }
    }
    fit(found)
}

/// The global file in `app_data`: `AGENTS.override.md`, else
/// `AGENTS.md`, when it is a UTF-8 file and no symlink.
fn global(app_data: &Path) -> Option<(&'static str, String)> {
    for name in NAMES {
        let path = app_data.join(name);
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            tracing::warn!(
                name,
                "the global AGENTS.md isn't a plain file, so runs leave it out"
            );
            return None;
        }
        if metadata.len() > MAX_FILE_BYTES {
            tracing::warn!(
                name,
                "the global AGENTS.md is too large, so runs leave it out"
            );
            return None;
        }
        return match std::fs::read(&path).map(String::from_utf8) {
            Ok(Ok(text)) => Some((name, text)),
            _ => {
                tracing::warn!(name, "the global AGENTS.md can't be read as text");
                None
            }
        };
    }
    None
}

/// `found`, root first, within [`MAX_BYTES`]: whole files while they fit,
/// then the first that doesn't, cut, then none. Empty files stay out.
fn fit(found: Vec<(String, String)>) -> Loaded {
    let mut loaded = Loaded::default();
    let mut left = MAX_BYTES;
    for (path, text) in found {
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        if !loaded.dropped.is_empty() || !loaded.cut.is_empty() {
            loaded.dropped.push(path);
            continue;
        }
        if text.len() <= left {
            left -= text.len();
            loaded.files.push(ProjectFile {
                path,
                text: text.to_owned(),
            });
            continue;
        }
        let mut keep = left.saturating_sub(CUT_NOTE.len());
        while keep > 0 && !text.is_char_boundary(keep) {
            keep -= 1;
        }
        if keep == 0 {
            loaded.dropped.push(path);
            continue;
        }
        loaded.cut.push(path.clone());
        loaded.files.push(ProjectFile {
            path,
            text: format!("{}{CUT_NOTE}", text[..keep].trim_end()),
        });
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_outside_the_workspace_are_refused() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("Garden");
        std::fs::create_dir_all(root.join("Clients")).unwrap();
        std::fs::write(root.join("AGENTS.md"), "Root.").unwrap();
        std::fs::write(parent.path().join("AGENTS.md"), "Above the workspace.").unwrap();
        let outside = parent.path().join("Elsewhere");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("AGENTS.md"), "Outside.").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, root.join("Clients/Acme")).unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(&root, parent.path().join("App data")).unwrap();

        for folder in ["..", "../Elsewhere", "Clients/Acme", "/etc"] {
            let loaded = load(&engine, None, folder);
            let paths: Vec<&str> = loaded.files.iter().map(|file| file.path.as_str()).collect();
            assert_eq!(paths, ["AGENTS.md"], "{folder}");
        }
    }

    #[test]
    fn levels_run_from_the_top_down() {
        assert_eq!(levels(""), [""]);
        assert_eq!(levels("Clients/Acme/"), ["", "Clients", "Clients/Acme"]);
    }

    #[test]
    fn the_cap_keeps_whole_files_until_one_doesnt_fit() {
        let big = "é".repeat(MAX_BYTES / 2);
        let loaded = fit(vec![
            ("AGENTS.md".to_owned(), "Root.".to_owned()),
            ("A/AGENTS.md".to_owned(), big.clone()),
            ("A/B/AGENTS.md".to_owned(), big.clone()),
            ("A/B/C/AGENTS.md".to_owned(), "Last.".to_owned()),
        ]);
        assert_eq!(loaded.files.len(), 2);
        assert_eq!(loaded.files[0].text, "Root.");
        assert_eq!(loaded.cut, ["A/AGENTS.md"]);
        assert!(loaded.files[1].text.ends_with(CUT_NOTE));
        let total: usize = loaded.files.iter().map(|file| file.text.len()).sum();
        assert!(total <= MAX_BYTES, "{total}");
        assert_eq!(loaded.dropped, ["A/B/AGENTS.md", "A/B/C/AGENTS.md"]);
    }
}
