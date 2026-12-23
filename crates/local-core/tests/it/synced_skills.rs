//! Skills in `.agents/skills` (v1.md, Skills and Local metadata): sync
//! lists every file a skill's hash covers and nothing else from a dot
//! folder; an edit in another app reaches sync as a change of that path;
//! and a skill sync writes stays out of the index.

#![allow(
    clippy::result_large_err,
    reason = "CoreError is the engine's structured error, as in the library"
)]

use std::time::Duration;

use local_core::{SyncedExpect, WorkspaceEngine};
use tempfile::tempdir;

const SKILL: &str = ".agents/skills/pdf-forms/SKILL.md";
const SCRIPT: &str = ".agents/skills/pdf-forms/scripts/fill.py";

fn engine() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    (workspace, app_data, engine)
}

fn write(root: &std::path::Path, path: &str, bytes: &[u8]) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, bytes).unwrap();
}

#[test]
fn sync_lists_skill_files_and_skips_every_other_dot_folder() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    for path in [
        SKILL,
        SCRIPT,
        ".agents/skills/pdf-forms/.env.example",
        ".agents/skills/pdf-forms/.cache/notes.md",
        // Left out of the hash and of sync.
        ".agents/skills/pdf-forms/.DS_Store",
        ".agents/skills/README.md",
        ".agents/skills/.hidden/SKILL.md",
        ".agents/other/notes.md",
        ".agents/AGENTS.md",
        ".vscode/settings.json",
        ".obsidian/app.json",
        "Notes/.agents/skills/pdf-forms/SKILL.md",
        "Plan.md",
    ] {
        write(root, path, b"x\n");
    }

    let listing = engine.synced_listing().unwrap();
    assert!(listing.complete);
    let listed: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect();
    assert_eq!(
        listed,
        [
            ".agents/skills/pdf-forms/.cache/notes.md",
            ".agents/skills/pdf-forms/.env.example",
            SKILL,
            SCRIPT,
            "Plan.md",
        ]
    );
}

#[test]
fn only_the_folder_spelled_agents_skills_syncs() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    write(root, ".Agents/Skills/pdf-forms/SKILL.md", b"x\n");
    let listing = engine.synced_listing().unwrap();
    assert!(
        listing.files.is_empty(),
        "{:?}, also where the file system ignores case",
        listing.files
    );
}

#[cfg(unix)]
#[test]
fn a_link_in_a_skill_is_reported_and_never_followed() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    write(root, SKILL, b"x\n");
    write(root, "Elsewhere/secret.md", b"secret\n");
    std::os::unix::fs::symlink(
        root.join("Elsewhere"),
        root.join(".agents/skills/pdf-forms/linked"),
    )
    .unwrap();
    std::os::unix::fs::symlink(
        root.join("Elsewhere/secret.md"),
        root.join(".agents/skills/pdf-forms/secret.md"),
    )
    .unwrap();
    let listing = engine.synced_listing().unwrap();
    let listed: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect();
    assert_eq!(listed, [SKILL, "Elsewhere/secret.md"]);
    let links: Vec<_> = listing
        .skipped
        .iter()
        .filter(|skipped| skipped.reason == local_core::SkipReason::Symlink)
        .filter_map(|skipped| skipped.relative_path.as_deref())
        .collect();
    assert!(
        links.contains(&".agents/skills/pdf-forms/secret.md"),
        "{links:?}"
    );
}

#[test]
fn an_edit_in_another_app_reaches_sync() {
    const HIDDEN: &str = ".agents/skills/pdf-forms/.DS_Store";
    let (workspace, _app_data, engine) = engine();
    engine.force_watch_fault(local_core::WatchFault::Silent);
    let mut events = engine.subscribe();
    // Another app makes the folders and the skill's files at once.
    write(workspace.path(), SKILL, b"x\n");
    write(workspace.path(), SCRIPT, b"print()\n");
    write(workspace.path(), HIDDEN, b"x");
    // While the disk is busy, macOS can hold its reports back for minutes,
    // so the test makes them: one of the new folder alone, as from a
    // watcher that watches it only once it reports it, and one of the files.
    for reported in [&[".agents"][..], &[SKILL, SCRIPT, HIDDEN]] {
        let paths = reported.iter().map(|path| engine.root().join(path));
        engine.inject_watch_event(paths.collect());
        engine
            .poll_external_changes(Duration::from_millis(50))
            .unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for event in std::iter::from_fn(|| events.try_recv().ok()) {
            if event.source != local_core::EventSource::External {
                continue;
            }
            for path in event.payload["paths"].as_array().into_iter().flatten() {
                seen.insert(path.as_str().unwrap().to_owned());
            }
        }
        let seen: Vec<&str> = seen.iter().map(String::as_str).collect();
        assert_eq!(seen, [SKILL, SCRIPT], "after a report of {reported:?}");
    }
    // The skill stays out of the index.
    assert!(engine.list_workspace_entries().unwrap().is_empty());
}

#[test]
fn a_skill_sync_writes_stays_out_of_the_index() {
    let (workspace, _app_data, engine) = engine();
    let bytes = b"---\nname: pdf-forms\ndescription: Fill PDF forms.\n---\n";
    engine
        .write_synced(SKILL, bytes, &SyncedExpect::Absent)
        .unwrap();
    assert_eq!(std::fs::read(workspace.path().join(SKILL)).unwrap(), bytes);
    assert!(engine.list_workspace_entries().unwrap().is_empty());
    let listing = engine.synced_listing().unwrap();
    assert_eq!(listing.files.len(), 1);
    assert_eq!(listing.files[0].relative_path, SKILL);
}
