//! A check for changes the native watcher never reported, as when you come
//! back to Noura from another app. It compares every file's size and time
//! with the index and reads only the files that differ.

use super::*;

/// More differences than this walk the whole workspace, as after lost
/// watcher events.
const PATHS_LIMIT: usize = 256;

impl WorkspaceEngine {
    /// Find what other apps changed that the watcher never reported, and
    /// apply it as if it had. Returns the paths that changed.
    ///
    /// The walk holds no lock, so no write or read of Noura waits for it. It
    /// reads no file, and a file that lives only in the cloud stays there.
    pub fn check_outside_changes(&self) -> Result<Vec<String>> {
        // Without the watcher, rescans every few seconds find changes.
        if !self.watcher.is_available() {
            return Ok(Vec::new());
        }
        self.work.checks.fetch_add(1, Ordering::Relaxed);
        self.check_manifest()?;
        let listing = self.current_entries()?;
        let indexed = self.indexed_stamps()?;
        let scan = scan_workspace(&self.root, &self.current_ignore(), None, true)?;
        let mut suspects: Vec<String> = Vec::new();
        for entry in &scan.entries {
            let listed = find(&listing, &entry.relative_path);
            let same = match listed {
                None => false,
                Some(_) if entry.is_folder => true,
                Some(listed) if entry.not_downloaded => listed.not_downloaded,
                Some(_) => {
                    entry.stamp.is_some()
                        && indexed.get(&entry.relative_path) == entry.stamp.as_ref()
                }
            };
            if !same {
                suspects.push(entry.relative_path.clone());
            }
        }
        let here: HashSet<&str> = scan
            .entries
            .iter()
            .map(|entry| entry.relative_path.as_str())
            .collect();
        let known = listing
            .entries
            .iter()
            .map(|entry| &entry.relative_path)
            .filter(|path| !here.contains(path.as_str()));
        suspects.extend(scan.removed(known));
        if suspects.is_empty() {
            return Ok(Vec::new());
        }

        // Noura may have written some of them while the walk ran. No write
        // of ours lands from here on, so what still differs is another
        // app's.
        let _changes = self.hold_changes();
        let listing = self.current_entries()?;
        let indexed = self.indexed_stamps()?;
        let unreadable: HashSet<String> = self
            .scan_state
            .lock()
            .map_err(|_| lock_error("outside_check"))?
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "unreadable_file")
            .filter_map(|diagnostic| diagnostic.relative_path.clone())
            .collect();
        suspects.retain(|path| {
            !unreadable.contains(path) && self.differs(path, &listing, indexed.get(path))
        });
        if suspects.is_empty() {
            return Ok(suspects);
        }
        tracing::info!(
            changed = suspects.len(),
            "another app changed files the watcher didn't report"
        );
        if suspects.len() > PATHS_LIMIT {
            return self.walk_lost_events();
        }
        self.process_external_changes(suspects.iter().map(|path| self.root.join(path)).collect())
    }

    /// Take over the workspace manifest when another app changed it.
    fn check_manifest(&self) -> Result<()> {
        let manifest = self.root.join(WORKSPACE_MANIFEST_PATH);
        match std::fs::symlink_metadata(&manifest) {
            Ok(metadata) if metadata.is_file() && !is_dataless(&metadata) => {
                let _changes = self.hold_changes();
                self.sync_external_manifest(&[manifest])
            }
            _ => Ok(()),
        }
    }

    fn indexed_stamps(&self) -> Result<HashMap<String, (i64, i64)>> {
        self.index
            .lock()
            .map_err(|_| lock_error("outside_check"))?
            .file_metadata()
    }

    /// Whether what's at `path` now differs from what `listing` and its
    /// index row show.
    fn differs(&self, path: &str, listing: &EntryListing, indexed: Option<&(i64, i64)>) -> bool {
        let listed = find(listing, path);
        let absolute = self.root.join(path);
        match std::fs::symlink_metadata(&absolute) {
            Ok(metadata) if metadata.is_dir() => {
                listed.is_none_or(|entry| entry.kind != WorkspaceEntryKind::Folder)
            }
            Ok(metadata) if is_dataless(&metadata) => {
                listed.is_none_or(|entry| !entry.not_downloaded)
            }
            Ok(metadata) => {
                listed.is_none_or(|entry| entry.not_downloaded)
                    || indexed != Some(&file_stamp(&metadata))
            }
            Err(_) => {
                let in_cloud = icloud_placeholder(&absolute).exists();
                match listed {
                    Some(entry) => !(entry.not_downloaded && in_cloud),
                    None => in_cloud,
                }
            }
        }
    }
}

fn find<'a>(listing: &'a EntryListing, path: &str) -> Option<&'a WorkspaceEntry> {
    let entries = &listing.entries;
    entries
        .binary_search_by(|entry| entry.relative_path.as_str().cmp(path))
        .ok()
        .map(|index| &entries[index])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WatchFault;
    use tempfile::{TempDir, tempdir};

    fn put(engine: &WorkspaceEngine, path: &str, text: &str) {
        let path = engine.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// An engine over a few files whose watcher runs and reports nothing.
    fn engine() -> (WorkspaceEngine, [TempDir; 2]) {
        let folders = [tempdir().unwrap(), tempdir().unwrap()];
        let engine =
            WorkspaceEngine::create_with_app_data(folders[0].path(), folders[1].path()).unwrap();
        engine.force_watch_fault(WatchFault::Silent);
        for (path, text) in [
            ("Plan.md", "# Plan\n"),
            ("scan.pdf", "%PDF-1.7\n"),
            ("Docs/Spec.md", "# Spec\n"),
        ] {
            put(&engine, path, text);
        }
        engine.reconcile().unwrap();
        engine.watched.store(false, Ordering::SeqCst);
        engine.current_entries().unwrap();
        (engine, folders)
    }

    #[test]
    fn a_check_that_finds_nothing_announces_nothing_and_never_reconciles() {
        let (engine, _folders) = engine();
        // Noura's own changes aren't another app's.
        engine.create_file("Garden/Rake.md", b"# Rake\n").unwrap();
        engine.create_folder("Empty").unwrap();
        engine.trash_path("Docs/Spec.md").unwrap();
        engine.current_entries().unwrap();
        let (counts, before) = (engine.change_counts(), engine.work_counts());
        assert_eq!(
            engine.check_outside_changes().unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(engine.change_counts(), counts);
        assert_eq!(
            engine.work_counts().since(before),
            crate::WorkCounts {
                checks: 1,
                ..Default::default()
            }
        );
    }

    #[test]
    fn a_check_finds_each_change_the_watcher_missed() {
        type Change = fn(&WorkspaceEngine);
        let changes: [(&str, Change, &[&str]); 7] = [
            (
                "an edit",
                |engine| put(engine, "Plan.md", "# Plan\n\nMore.\n"),
                &["Plan.md"],
            ),
            (
                "an edit of another file",
                |engine| put(engine, "scan.pdf", "%PDF"),
                &["scan.pdf"],
            ),
            (
                "a file in a new folder",
                |engine| put(engine, "New/A.md", "# A\n"),
                &["New", "New/A.md"],
            ),
            (
                "an empty folder",
                |engine| std::fs::create_dir(engine.root().join("Empty")).unwrap(),
                &["Empty"],
            ),
            (
                "a deletion",
                |engine| std::fs::remove_file(engine.root().join("scan.pdf")).unwrap(),
                &["scan.pdf"],
            ),
            (
                "a move",
                |engine| {
                    let root = engine.root();
                    std::fs::rename(root.join("Plan.md"), root.join("Docs/Plan.md")).unwrap();
                },
                &["Docs/Plan.md", "Plan.md"],
            ),
            (
                "a file that went to the cloud",
                |engine| {
                    let root = engine.root();
                    std::fs::rename(root.join("Docs/Spec.md"), root.join("Docs/.Spec.md.icloud"))
                        .unwrap();
                },
                &["Docs/Spec.md"],
            ),
        ];
        for (what, change, expected) in changes {
            let (engine, _folders) = engine();
            let version = engine.settled_files_version();
            assert!(version.is_some(), "{what}");
            change(&engine);
            engine.watched.store(false, Ordering::SeqCst);
            assert_eq!(engine.check_outside_changes().unwrap(), expected, "{what}");
            assert_ne!(engine.settled_files_version(), version, "{what}");
            let kept = engine.current_entries().unwrap();
            assert_eq!(
                kept.entries,
                engine.list_workspace_entries().unwrap(),
                "{what}"
            );
            assert!(engine.check_outside_changes().unwrap().is_empty(), "{what}");
        }
    }

    #[test]
    fn a_check_that_finds_many_changes_walks_once() {
        let (engine, _folders) = engine();
        for index in 0..=PATHS_LIMIT {
            put(&engine, &format!("Pulled/{index}.md"), "# Pulled\n");
        }
        engine.watched.store(false, Ordering::SeqCst);
        let before = engine.work_counts();
        assert_eq!(
            engine.check_outside_changes().unwrap().len(),
            PATHS_LIMIT + 1
        );
        assert_eq!(engine.work_counts().since(before).walks, 1);
        assert!(engine.check_outside_changes().unwrap().is_empty());
    }

    #[test]
    fn a_check_takes_over_the_manifest_another_app_edited() {
        let (engine, _folders) = engine();
        let path = engine.root().join(WORKSPACE_MANIFEST_PATH);
        let text = std::fs::read_to_string(&path).unwrap();
        let mut manifest: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text).unwrap();
        manifest["ignore"] = serde_yaml_ng::from_str("[Docs]").unwrap();
        std::fs::write(&path, serde_yaml_ng::to_string(&manifest).unwrap()).unwrap();
        engine.check_outside_changes().unwrap();
        assert_eq!(engine.manifest().ignore, ["Docs"]);
        assert!(find(&engine.current_entries().unwrap(), "Docs").is_none());
    }
}
