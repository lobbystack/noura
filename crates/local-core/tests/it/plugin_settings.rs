//! Each plugin's workspace settings, `.noura/settings/<plugin-id>.yaml`
//! (v1.md, Plugin settings): the host's writes check the revision, reach
//! the disk before they return and stay inside the folder; sync lists and
//! writes the folder's files and nothing else under `.noura`; a copy sync
//! left beside a plugin's file reads and goes to the trash only while it
//! holds what the reader saw; and an edit in another app reaches the app as
//! a change of that path.

#![allow(
    clippy::result_large_err,
    reason = "CoreError is the engine's structured error, as in the library"
)]

use std::time::{Duration, Instant};

use local_core::{SyncedExpect, WorkspaceEngine};
use tempfile::tempdir;

fn engine() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    (workspace, app_data, engine)
}

fn revision(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

#[test]
fn a_write_checks_what_the_plugin_saw_and_is_on_disk_when_it_returns() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join(".noura/settings/calendar.yaml");
    assert_eq!(engine.read_plugin_settings("calendar").unwrap(), None);

    let written = engine
        .write_plugin_settings("calendar", b"hidden_types: []\n", &SyncedExpect::Absent)
        .unwrap();
    assert_eq!(written, revision(b"hidden_types: []\n"));
    assert_eq!(std::fs::read(&path).unwrap(), b"hidden_types: []\n");
    let read = engine.read_plugin_settings("calendar").unwrap().unwrap();
    assert_eq!(read.bytes, b"hidden_types: []\n");
    assert_eq!(read.revision, written);

    // A file appeared, or changed, since the plugin looked.
    let again = engine.write_plugin_settings("calendar", b"a: 1\n", &SyncedExpect::Absent);
    assert_eq!(again.unwrap_err().code, "revision_conflict");
    std::fs::write(&path, b"hidden_types: [task]\n").unwrap();
    let stale =
        engine.write_plugin_settings("calendar", b"a: 1\n", &SyncedExpect::Revision(written));
    assert_eq!(stale.unwrap_err().code, "revision_conflict");
    assert_eq!(std::fs::read(&path).unwrap(), b"hidden_types: [task]\n");

    let large = vec![b'a'; (1 << 20) + 1];
    let refused = engine.write_plugin_settings(
        "calendar",
        &large,
        &SyncedExpect::Revision(revision(b"hidden_types: [task]\n")),
    );
    assert_eq!(refused.unwrap_err().code, "plugin_settings_too_large");
    std::fs::write(&path, &large).unwrap();
    assert_eq!(
        engine.read_plugin_settings("calendar").unwrap_err().code,
        "plugin_settings_too_large"
    );
}

#[test]
fn a_plugin_id_that_isnt_one_names_no_file() {
    let (workspace, _app_data, engine) = engine();
    for id in ["../workspace", "a/b", "Calendar", "", "calendar.yaml"] {
        assert_eq!(
            engine
                .write_plugin_settings(id, b"{}\n", &SyncedExpect::Absent)
                .unwrap_err()
                .code,
            "invalid_plugin_id",
            "{id:?}"
        );
        assert!(engine.read_plugin_settings(id).is_err(), "{id:?}");
    }
    assert!(!workspace.path().join(".noura/settings").exists());
}

#[test]
fn sync_lists_and_writes_the_settings_folder_and_nothing_else_under_noura() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    std::fs::create_dir_all(root.join(".noura/settings/old")).unwrap();
    std::fs::write(root.join(".noura/settings/calendar.yaml"), b"a: 1\n").unwrap();
    std::fs::write(root.join(".noura/settings/calendar (2).yaml"), b"a: 2\n").unwrap();
    std::fs::write(root.join(".noura/settings/.DS_Store"), b"x").unwrap();
    std::fs::write(root.join(".noura/settings/old/tasks.yaml"), b"x").unwrap();
    std::fs::write(root.join(".noura/notes.yaml"), b"x").unwrap();
    std::fs::write(root.join("Plan.md"), b"# Plan\n").unwrap();

    let listing = engine.synced_listing().unwrap();
    let paths: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            ".noura/settings/calendar (2).yaml",
            ".noura/settings/calendar.yaml",
            "Plan.md"
        ]
    );
    assert!(listing.skipped.is_empty(), "{:?}", listing.skipped);

    // Sync applies another device's settings, and only there.
    engine
        .write_synced(
            ".noura/settings/tasks.yaml",
            b"sort: due\n",
            &SyncedExpect::Absent,
        )
        .unwrap();
    assert_eq!(
        std::fs::read(root.join(".noura/settings/tasks.yaml")).unwrap(),
        b"sort: due\n"
    );
    for refused in [
        ".noura/workspace.yaml",
        ".noura/sync/state.json",
        ".noura/settings/../workspace.yaml",
        ".noura/settings/old/tasks.yaml",
        ".noura/settings/.hidden",
        ".noura/settings/a\\..\\..\\escape",
    ] {
        assert!(
            engine
                .write_synced(refused, b"x", &SyncedExpect::Absent)
                .is_err(),
            "{refused}"
        );
    }
    // The settings never reach the index or the file tree.
    let entries: Vec<String> = engine
        .list_workspace_entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.relative_path)
        .collect();
    assert_eq!(entries, ["Plan.md"]);
}

#[test]
fn a_copy_beside_a_plugins_file_reads_and_goes_to_the_trash_unchanged() {
    let (workspace, _app_data, engine) = engine();
    let copy = ".noura/settings/calendar (2).yaml";
    std::fs::create_dir_all(workspace.path().join(".noura/settings")).unwrap();
    std::fs::write(workspace.path().join(copy), b"hidden_types: [task]\n").unwrap();

    let read = engine.read_settings_folder_file(copy).unwrap();
    assert_eq!(read.bytes, b"hidden_types: [task]\n");
    assert_eq!(read.revision, revision(b"hidden_types: [task]\n"));

    // Changed since it was read: it stays.
    std::fs::write(workspace.path().join(copy), b"hidden_types: [project]\n").unwrap();
    let stale = engine.trash_settings_folder_file(copy, &read.revision);
    assert_eq!(stale.unwrap_err().code, "revision_conflict");
    assert!(workspace.path().join(copy).exists());

    let current = engine.read_settings_folder_file(copy).unwrap();
    engine
        .trash_settings_folder_file(copy, &current.revision)
        .unwrap();
    assert!(!workspace.path().join(copy).exists());
    assert_eq!(
        engine.read_settings_folder_file(copy).unwrap_err().code,
        "file_not_found"
    );
}

#[test]
fn only_files_directly_in_the_settings_folder_read_or_go_to_the_trash_as_settings() {
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir_all(workspace.path().join(".noura/settings/old")).unwrap();
    std::fs::write(workspace.path().join("Plan.md"), b"# Plan\n").unwrap();
    std::fs::write(workspace.path().join(".noura/notes.yaml"), b"a: 1\n").unwrap();
    std::fs::write(
        workspace.path().join(".noura/settings/old/a.yaml"),
        b"a: 1\n",
    )
    .unwrap();
    std::fs::write(workspace.path().join(".noura/settings/.hidden"), b"a: 1\n").unwrap();
    for path in [
        "Plan.md",
        ".noura/notes.yaml",
        ".noura/settings/old/a.yaml",
        ".noura/settings/.hidden",
        ".noura/settings/../notes.yaml",
        "../outside.yaml",
        "/etc/hosts",
    ] {
        assert_eq!(
            engine.read_settings_folder_file(path).unwrap_err().code,
            "not_a_settings_file",
            "{path}"
        );
        assert_eq!(
            engine
                .trash_settings_folder_file(path, &revision(b"a: 1\n"))
                .unwrap_err()
                .code,
            "not_a_settings_file",
            "{path}"
        );
    }
    assert!(workspace.path().join("Plan.md").exists());
    assert!(workspace.path().join(".noura/notes.yaml").exists());

    // A folder at a settings name isn't a file, and a file over 1 MiB
    // doesn't read.
    std::fs::create_dir(workspace.path().join(".noura/settings/tasks (2).yaml")).unwrap();
    assert_eq!(
        engine
            .read_settings_folder_file(".noura/settings/tasks (2).yaml")
            .unwrap_err()
            .code,
        "not_a_settings_file"
    );
    std::fs::write(
        workspace.path().join(".noura/settings/big (2).yaml"),
        vec![b'a'; (1 << 20) + 1],
    )
    .unwrap();
    assert_eq!(
        engine
            .read_settings_folder_file(".noura/settings/big (2).yaml")
            .unwrap_err()
            .code,
        "plugin_settings_too_large"
    );
}

#[cfg(unix)]
#[test]
fn a_link_in_the_settings_folder_reads_nothing_behind_it() {
    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    std::fs::write(outside.path().join("secret.yaml"), b"a: 1\n").unwrap();
    std::fs::create_dir_all(workspace.path().join(".noura/settings")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.yaml"),
        workspace.path().join(".noura/settings/calendar (2).yaml"),
    )
    .unwrap();
    assert!(
        engine
            .read_settings_folder_file(".noura/settings/calendar (2).yaml")
            .is_err()
    );
    assert!(
        engine
            .trash_settings_folder_file(".noura/settings/calendar (2).yaml", &revision(b"a: 1\n"))
            .is_err()
    );
    assert!(outside.path().join("secret.yaml").exists());
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_the_settings_folder_leads_sync_nowhere() {
    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    std::fs::write(outside.path().join("calendar.yaml"), b"a: 1\n").unwrap();
    std::os::unix::fs::symlink(outside.path(), workspace.path().join(".noura/settings")).unwrap();
    let listing = engine.synced_listing().unwrap();
    assert!(listing.files.is_empty(), "{:?}", listing.files);
    assert_eq!(
        listing.skipped[0].relative_path.as_deref(),
        Some(".noura/settings")
    );
    assert!(
        engine
            .write_synced(".noura/settings/tasks.yaml", b"x", &SyncedExpect::Absent)
            .is_err()
    );
    assert!(engine.read_plugin_settings("calendar").is_err());
    assert!(!outside.path().join("tasks.yaml").exists());
}

#[test]
fn an_edit_in_another_app_reaches_the_app_and_the_hosts_own_write_doesnt() {
    let (workspace, _app_data, engine) = engine();
    let mut events = engine.subscribe();
    engine
        .write_plugin_settings("calendar", b"a: 1\n", &SyncedExpect::Absent)
        .unwrap();
    let own = events.try_recv().unwrap();
    assert_eq!(own.event_type, "file:changed");
    assert_eq!(own.source, local_core::EventSource::Application);
    assert_eq!(own.payload["paths"][0], ".noura/settings/calendar.yaml");

    // The watcher's report of the host's own write isn't another app's.
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        engine
            .poll_external_changes(Duration::from_millis(50))
            .unwrap();
    }
    while let Ok(event) = events.try_recv() {
        assert_ne!(event.source, local_core::EventSource::External, "{event:?}");
    }

    std::fs::write(
        workspace.path().join(".noura/settings/calendar.yaml"),
        b"a: 2\n",
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let heard = loop {
        engine
            .poll_external_changes(Duration::from_millis(50))
            .unwrap();
        if let Some(event) = std::iter::from_fn(|| events.try_recv().ok()).find(|event| {
            event.event_type == "file:changed" && event.source == local_core::EventSource::External
        }) {
            break event;
        }
        assert!(Instant::now() < deadline, "the edit never reached the app");
    };
    assert_eq!(heard.payload["paths"][0], ".noura/settings/calendar.yaml");
    // The edit stays out of the index.
    assert!(engine.list_workspace_entries().unwrap().is_empty());

    // Another app makes the folder and a file in it at once, faster than
    // a watcher that watches the new folder only once it reports it.
    std::fs::remove_dir_all(workspace.path().join(".noura/settings")).unwrap();
    std::fs::create_dir(workspace.path().join(".noura/settings")).unwrap();
    std::fs::write(
        workspace.path().join(".noura/settings/tasks.yaml"),
        b"sort: due\n",
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        engine
            .poll_external_changes(Duration::from_millis(50))
            .unwrap();
        let found = std::iter::from_fn(|| events.try_recv().ok()).any(|event| {
            event.source == local_core::EventSource::External
                && event.payload["paths"].as_array().is_some_and(|paths| {
                    paths
                        .iter()
                        .any(|path| path == ".noura/settings/tasks.yaml")
                })
        });
        if found {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the new file never reached the app"
        );
    }
}
