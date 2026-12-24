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
            !unreadable.contains(path)
                && self.differs(path, &listing, indexed.get(path))
                && !self.only_touched(path, indexed.get(path))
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

    fn indexed_stamps(&self) -> Result<HashMap<String, FileStamp>> {
        self.index
            .lock()
            .map_err(|_| lock_error("outside_check"))?
            .file_metadata()
    }

    /// Whether what's at `path` now differs from what `listing` and its
    /// index row show.
    fn differs(&self, path: &str, listing: &EntryListing, indexed: Option<&FileStamp>) -> bool {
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

    /// Whether the Markdown file at `path` holds what the index read, so
    /// something changed its metadata alone. Its new stamp is kept.
    fn only_touched(&self, path: &str, indexed: Option<&FileStamp>) -> bool {
        let absolute = self.root.join(path);
        let Ok(metadata) = std::fs::symlink_metadata(&absolute) else {
            return false;
        };
        let stamp = file_stamp(&metadata);
        if !is_markdown_path(path)
            || is_dataless(&metadata)
            || !indexed.is_some_and(|indexed| indexed.may_be_untouched(&stamp))
        {
            return false;
        }
        std::fs::read(&absolute)
            .is_ok_and(|bytes| self.keeps_revision(path, &bytes, stamp).unwrap_or(false))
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

    /// Another app writes other text of the same size into the file at
    /// `path`, and sets its modification time back.
    #[cfg(unix)]
    fn rewrite_in_disguise(engine: &WorkspaceEngine, path: &str, text: &str) {
        let path = engine.root().join(path);
        let before = std::fs::metadata(&path).unwrap();
        assert_eq!(before.len(), text.len() as u64);
        std::fs::write(&path, text).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(before.modified().unwrap()).unwrap();
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    }

    #[cfg(unix)]
    const TASK: &str = "---\nid: task_01k00000000000000000000001\ntype: task\n---\nBefore\n";

    /// An edit that keeps the file's size and modification time shows in a
    /// list at once, and to the check and the rescan, though the watcher
    /// reports nothing.
    #[cfg(unix)]
    #[test]
    fn an_edit_that_keeps_size_and_date_is_found() {
        let after = TASK.replace("Before", "Beyond");
        let task = || {
            let (engine, folders) = engine();
            put(&engine, "Task.md", TASK);
            engine.reconcile().unwrap();
            engine.watched.store(false, Ordering::SeqCst);
            assert_eq!(engine.list_objects("task").unwrap()[0].body, "Before\n");
            rewrite_in_disguise(&engine, "Task.md", &after);
            rewrite_in_disguise(&engine, "scan.pdf", "%PDF-2.0\n");
            engine.watched.store(false, Ordering::SeqCst);
            (engine, folders)
        };
        let indexed = |engine: &WorkspaceEngine| {
            let objects = engine.query_objects(Some("task")).unwrap();
            objects[0].body.clone()
        };

        let (engine, _folders) = task();
        assert_eq!(engine.list_objects("task").unwrap()[0].body, "Beyond\n");

        let (engine, _folders) = task();
        assert_eq!(
            engine.check_outside_changes().unwrap(),
            ["Task.md", "scan.pdf"]
        );
        assert_eq!(indexed(&engine), "Beyond\n");

        let (engine, _folders) = task();
        let mut events = engine.subscribe();
        engine.reconcile().unwrap();
        assert_eq!(indexed(&engine), "Beyond\n");
        let mut named = Vec::new();
        while let Ok(event) = events.try_recv() {
            named.extend(crate::model::named_paths(&event.payload));
        }
        assert!(named.contains(&"Task.md".to_owned()), "{named:?}");
        assert!(named.contains(&"scan.pdf".to_owned()), "{named:?}");
    }

    /// iCloud changes a file's metadata alone once it has the file. That's
    /// no edit, and the file is read once to tell.
    #[cfg(unix)]
    #[test]
    fn a_note_whose_metadata_alone_changed_is_no_change() {
        use std::os::unix::fs::PermissionsExt;

        for rescan in [false, true] {
            let (engine, _folders) = engine();
            let path = engine.root().join("Plan.md");
            let stamp = file_stamp(&std::fs::metadata(&path).unwrap());
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            let touched = file_stamp(&std::fs::metadata(&path).unwrap());
            assert!(stamp != touched && stamp.may_be_untouched(&touched));
            let version = engine.settled_files_version();
            if rescan {
                engine.reconcile().unwrap();
            } else {
                assert!(engine.check_outside_changes().unwrap().is_empty());
            }
            assert_eq!(engine.settled_files_version(), version);
            assert_eq!(engine.indexed_stamps().unwrap()["Plan.md"], touched);
        }
    }

    /// An index from before stamps held the change time keeps its rows, and
    /// one walk fills the stamps in without announcing a change.
    #[test]
    fn an_older_index_learns_the_stamps_without_a_change() {
        let (engine, _folders) = engine();
        let stamps = engine.indexed_stamps().unwrap();
        for (path, stamp) in &stamps {
            let old = FileStamp {
                changed: 0,
                inode: 0,
                ..*stamp
            };
            engine.index.lock().unwrap().restamp(path, old).unwrap();
        }
        let counts = engine.change_counts();
        engine.reconcile().unwrap();
        assert_eq!(engine.change_counts(), counts);
        assert_eq!(engine.indexed_stamps().unwrap(), stamps);
    }
}
