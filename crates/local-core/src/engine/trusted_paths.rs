//! The files an Orb trusts as its own words: each Orb's `Heartbeat.md` and
//! `Memory.md`, and the file its `memory` link leads to. With the names
//! [`agent_path_refusal`] refuses, this is the one list of protected paths:
//! the file tools ask before they write one, a command's write-back holds
//! one, and no plugin puts a file there.
//!
//! Paths compare as a disk that ignores case and accents' spelling does, so
//! `orbs/builder/HEARTBEAT.md` is the heartbeat of `Orbs/Builder`.

use std::collections::HashSet;

use unicode_normalization::UnicodeNormalization;
use workspace_format::orb;

use super::{WorkspaceEngine, agent_path_refusal, scan::scan_workspace};
use crate::{
    WorkspaceObject,
    error::{ErrorCategory, Result},
};

/// `path` as a disk that ignores case compares it.
fn key(path: &str) -> String {
    workspace_format::name_key(&path.nfd().collect::<String>())
        .nfd()
        .collect()
}

/// The files the workspace's Orbs trust.
pub struct TrustedPaths {
    files: HashSet<String>,
    /// What the Orbs' `memory` links name. A new file with such a name could
    /// become the memory.
    linked: HashSet<String>,
    /// The index was no help, so no link in `linked` is known to lead to a
    /// file.
    unindexed: bool,
}

impl TrustedPaths {
    /// Whether an Orb trusts what the file at `path` says.
    pub fn holds(&self, path: &str) -> bool {
        let path = key(path);
        self.files.contains(&path) || (self.unindexed && self.is_linked(&path))
    }

    /// Whether an Orb's `memory` link names a file such as `path`, a key.
    fn is_linked(&self, path: &str) -> bool {
        let bare = path.strip_suffix(".md").unwrap_or(path);
        std::iter::successors(Some(bare), |rest| {
            rest.split_once('/').map(|(_, rest)| rest)
        })
        .any(|name| self.linked.contains(name))
    }

    /// Whether a plugin may not put a file at `path`: an Orb trusts it, an
    /// Orb would once one lives there, or it is a name no tool may write.
    pub fn refuses_plugin(&self, path: &str) -> bool {
        // A plugin's folder may hold attachments beside its notes.
        if agent_path_refusal(path).is_some_and(|(reason, _)| reason != "file_type") {
            return true;
        }
        let path = key(path);
        let in_orbs = path.starts_with(&format!("{}/", key(orb::ORBS_FOLDER)));
        let name = path.rsplit('/').next().unwrap_or_default();
        self.is_linked(&path)
            || self.files.contains(&path)
            || path == key(workspace_format::suggestions::SUGGESTED_PATH)
            || (in_orbs
                && [orb::MEMORY_FILE, orb::HEARTBEAT_FILE]
                    .map(key)
                    .contains(&name.to_owned()))
    }
}

impl WorkspaceEngine {
    /// The files the workspace's Orbs trust. The Orb whose file is `own`
    /// writes its own memory, as long as it stays in the Orb's folder, so
    /// that memory isn't among them.
    pub fn trusted_paths(&self, own: Option<&str>) -> Result<TrustedPaths> {
        let mut files = HashSet::new();
        let mut linked = HashSet::new();
        let mut beside = |path: &str| {
            files.insert(key(&orb::beside(path, orb::HEARTBEAT_FILE)));
            if Some(path) != own {
                files.insert(key(&orb::beside(path, orb::MEMORY_FILE)));
            }
        };
        let listed = self
            .list_objects(orb::ORB_TYPE)
            .and_then(|orbs| Ok((orbs, self.identity_conflicts()?)));
        let (orbs, conflicts, unindexed) = match listed {
            Ok((orbs, conflicts)) => (orbs, conflicts, false),
            // A write never waits for the index, so the files say it.
            Err(error) if matches!(error.category, ErrorCategory::Index) => {
                tracing::warn!(code = %error.code, "reading each Orb the index couldn't list");
                (self.orbs_on_disk()?, Vec::new(), true)
            }
            Err(error) => return Err(error),
        };
        for object in &orbs {
            beside(&object.relative_path);
        }
        // Two files with one ID stay out of the objects, and each may be
        // the Orb you mean.
        for conflict in conflicts {
            if workspace_format::valid_object_id(&conflict.object_id, orb::ORB_TYPE) {
                for path in &conflict.relative_paths {
                    beside(path);
                }
            }
        }
        for object in &orbs {
            let path = object.relative_path.as_str();
            let Some(link) = orb::read_orb(object).ok().and_then(|orb| orb.memory) else {
                continue;
            };
            let target = workspace_format::links::property_link(&link).unwrap_or(&link);
            let target = key(&workspace_format::links::link_path(target));
            // Only what follows a `./` or `../` names the file.
            let parts: Vec<&str> = target
                .rsplit('/')
                .take_while(|part| !matches!(*part, "" | "." | ".."))
                .collect();
            let named = parts.into_iter().rev().collect::<Vec<_>>().join("/");
            linked.insert(named.strip_suffix(".md").unwrap_or(&named).to_owned());
            if let Ok(Some(memory)) = self.resolve_link(Some(path), &link) {
                let home = orb::orb_home(path);
                let inside_own = if home.is_empty() {
                    memory == orb::beside(path, orb::MEMORY_FILE)
                } else {
                    memory.starts_with(&format!("{home}/"))
                };
                if Some(path) != own || !inside_own {
                    files.insert(key(&memory));
                }
            }
        }
        Ok(TrustedPaths {
            files,
            linked,
            unindexed,
        })
    }

    /// Every Orb's file, read without the index.
    fn orbs_on_disk(&self) -> Result<Vec<WorkspaceObject>> {
        let scan = scan_workspace(&self.root, &self.current_ignore(), None, true)?;
        Ok(scan
            .entries
            .iter()
            .filter(|entry| !entry.is_folder && key(&entry.relative_path).ends_with(".md"))
            .filter_map(|entry| self.object_in_file(&entry.relative_path, orb::ORB_TYPE, None))
            .collect())
    }
}
