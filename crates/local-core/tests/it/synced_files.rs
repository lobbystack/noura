//! The files the v2 sync client carries (sync-v2.md §9, §15): the listing
//! of what the scanner reports, with the entries sync leaves out, and the
//! writes that apply another device's changes. Each write refuses to
//! overwrite an outside edit, stays inside the workspace, reaches the disk
//! before it returns, and brings the index along.

#![allow(
    clippy::result_large_err,
    reason = "CoreError is the engine's structured error, as in the library"
)]

use local_core::{ManifestUpdateInput, SkipReason, SyncedExpect, WorkspaceEngine};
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

const NOTE: &[u8] = b"---\nid: note_01j9z3y7q8r2s4t6v8w0x2y4z6\ntype: note\ncreated: 2026-10-24T12:00:00Z\nupdated: 2026-10-24T12:00:00Z\n---\n# Plan\n";

#[test]
fn the_listing_carries_what_the_scanner_reports_and_names_what_it_skips() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    std::fs::create_dir_all(root.join("Notes/Empty")).unwrap();
    std::fs::write(root.join("Notes/Plan.md"), b"# Plan\n").unwrap();
    std::fs::write(root.join("photo.png"), [1, 2, 3]).unwrap();
    std::fs::write(root.join("Notes/.hidden.md"), b"hidden").unwrap();
    std::fs::write(root.join("build.log"), b"log").unwrap();
    std::fs::write(root.join("Notes/.Later.md.icloud"), b"").unwrap();
    engine
        .manifest_update(ManifestUpdateInput {
            ignore: Some(vec!["*.log".into()]),
            ..ManifestUpdateInput::default()
        })
        .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("photo.png"), root.join("link.png")).unwrap();

    let listing = engine.synced_listing().unwrap();
    assert!(listing.complete);
    let paths: Vec<&str> = listing
        .files
        .iter()
        .map(|f| f.relative_path.as_str())
        .collect();
    assert_eq!(paths, ["Notes/Plan.md", "photo.png"]);
    let plan = &listing.files[0];
    assert_eq!(plan.size, 7);
    assert!(plan.modified_ns > 0);
    #[cfg(unix)]
    assert!(plan.file_id.is_some());
    let skipped: Vec<(Option<&str>, SkipReason)> = listing
        .skipped
        .iter()
        .map(|s| (s.relative_path.as_deref(), s.reason))
        .collect();
    assert!(skipped.contains(&(Some("Notes/Later.md"), SkipReason::NotDownloaded)));
    #[cfg(unix)]
    assert!(skipped.contains(&(Some("link.png"), SkipReason::Symlink)));
}

#[test]
fn a_workspace_holds_synced_files_once_sync_would_carry_one() {
    let (workspace, _app_data, engine) = engine();
    let root = workspace.path();
    engine
        .manifest_update(ManifestUpdateInput {
            ignore: Some(vec!["*.log".into()]),
            ..ManifestUpdateInput::default()
        })
        .unwrap();
    std::fs::create_dir_all(root.join("Notes/Empty")).unwrap();
    std::fs::write(root.join("build.log"), b"log").unwrap();
    std::fs::write(root.join("Notes/.hidden.md"), b"hidden").unwrap();
    let agrees = |holds: bool, what: &str| {
        assert_eq!(engine.holds_synced_files().unwrap(), holds, "{what}");
        let listing = engine.synced_listing().unwrap();
        assert_eq!(!listing.files.is_empty(), holds, "{what}");
    };
    agrees(false, "ignored and hidden files");

    std::fs::write(root.join("Notes/Empty/Plan.md"), b"# Plan\n").unwrap();
    agrees(true, "a note");
    std::fs::remove_file(root.join("Notes/Empty/Plan.md")).unwrap();
    agrees(false, "no note");

    let settings = root.join(".noura/settings");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(settings.join("tasks.json"), b"{}").unwrap();
    agrees(true, "a plugin's settings");
    std::fs::remove_file(settings.join("tasks.json")).unwrap();

    // A file that lives only in the cloud isn't one this device can sync,
    // but the folder isn't empty.
    std::fs::write(root.join("Notes/.Later.md.icloud"), b"").unwrap();
    assert!(engine.holds_synced_files().unwrap());
}

#[cfg(unix)]
#[test]
fn a_name_with_no_utf8_form_is_skipped_with_its_folder() {
    use std::os::unix::ffi::OsStrExt;
    let (workspace, _app_data, engine) = engine();
    std::fs::create_dir_all(workspace.path().join("Notes")).unwrap();
    let name = std::ffi::OsStr::from_bytes(b"bad\xff.md");
    // Some file systems refuse such a name; then there is nothing to skip.
    if std::fs::write(workspace.path().join("Notes").join(name), b"x").is_err() {
        return;
    }
    let listing = engine.synced_listing().unwrap();
    assert!(listing.files.is_empty());
    assert_eq!(listing.skipped.len(), 1);
    assert_eq!(listing.skipped[0].reason, SkipReason::UnsupportedName);
    assert_eq!(listing.skipped[0].relative_path.as_deref(), Some("Notes"));
}

#[test]
fn posix_names_list_and_write_unchanged() {
    let (_workspace, _app_data, engine) = engine();
    let names = [
        "PDFs/HEC: Lecture?.pdf",
        "Notes/Question? | Draft*.md",
        "Notes/Plan.",
        "Notes/Plan ",
        "Notes/CON",
        "Notes/NUL.txt",
    ];
    for name in names {
        engine
            .write_synced(name, b"bytes", &SyncedExpect::Absent)
            .unwrap();
        assert!(engine.sync_local_join(name).is_file(), "{name}");
    }
    let listing = engine.synced_listing().unwrap();
    assert!(listing.skipped.is_empty(), "{:?}", listing.skipped);
    let paths: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect();
    for name in names {
        assert!(paths.contains(&name), "{name} missing from {paths:?}");
    }
    assert_eq!(
        engine
            .read_synced("PDFs/HEC: Lecture?.pdf")
            .unwrap()
            .as_deref(),
        Some(&b"bytes"[..])
    );
    let con_revision = engine.hash_synced("Notes/CON").unwrap().unwrap();
    engine
        .move_synced("Notes/CON", "Notes/Renamed: CON?", &con_revision)
        .unwrap();
    assert!(engine.sync_local_join("Notes/Renamed: CON?").is_file());
    assert!(!engine.sync_local_join("Notes/CON").exists());
    engine
        .delete_synced("Notes/Plan ", &revision(b"bytes"))
        .unwrap();
    assert!(!engine.sync_local_join("Notes/Plan ").exists());
}

#[test]
fn windows_aliases_round_trip_through_listing_and_checked_writes() {
    let (workspace, _app_data, engine) = engine();
    engine.set_windows_sync_names(true);
    assert_eq!(
        engine.sync_local_path("PDFs/HEC: Lecture?.pdf"),
        "PDFs/HEC\u{f03a} Lecture\u{f03f}.pdf"
    );
    assert_eq!(
        engine
            .sync_canonical_path("PDFs/HEC\u{f03a} Lecture\u{f03f}.pdf")
            .as_deref(),
        Some("PDFs/HEC: Lecture?.pdf")
    );
    assert_eq!(engine.sync_canonical_path("Notes/bad\u{f0ff}.md"), None);

    for name in [
        "PDFs/HEC: Lecture?.pdf",
        "Notes/Question? | Draft*.md",
        "Notes/CON",
        "Notes/NUL.txt",
        "Notes/Plan.",
        "Notes/Plan ",
        "Collisions/a:b.md",
        "Collisions/a\u{f03a}b.md",
        "Collisions/a%3A.md",
    ] {
        engine
            .write_synced(name, b"bytes", &SyncedExpect::Absent)
            .unwrap();
    }
    for (canonical, local) in [
        (
            "PDFs/HEC: Lecture?.pdf",
            "PDFs/HEC\u{f03a} Lecture\u{f03f}.pdf",
        ),
        ("Notes/CON", "Notes/\u{f143}ON"),
        ("Notes/NUL.txt", "Notes/\u{f14e}UL.txt"),
        ("Notes/Plan.", "Notes/Plan\u{f02e}"),
        ("Notes/Plan ", "Notes/Plan\u{f020}"),
        ("Collisions/a:b.md", "Collisions/a\u{f03a}b.md"),
        (
            "Collisions/a\u{f03a}b.md",
            "Collisions/a\u{f0ff}\u{f03a}b.md",
        ),
        ("Collisions/a%3A.md", "Collisions/a%3A.md"),
    ] {
        assert!(workspace.path().join(local).is_file(), "{canonical}");
    }
    let listing = engine.synced_listing().unwrap();
    assert!(listing.skipped.is_empty(), "{:?}", listing.skipped);
    let paths: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .collect();
    for name in [
        "PDFs/HEC: Lecture?.pdf",
        "Notes/Question? | Draft*.md",
        "Notes/CON",
        "Notes/NUL.txt",
        "Notes/Plan.",
        "Notes/Plan ",
        "Collisions/a:b.md",
        "Collisions/a\u{f03a}b.md",
        "Collisions/a%3A.md",
    ] {
        assert!(paths.contains(&name), "{name} missing from {paths:?}");
    }
    assert_eq!(
        engine
            .read_synced("PDFs/HEC: Lecture?.pdf")
            .unwrap()
            .as_deref(),
        Some(&b"bytes"[..])
    );
    assert_eq!(
        engine.read_synced("Collisions/a:b.md").unwrap().unwrap(),
        b"bytes"
    );
    assert_eq!(
        engine
            .read_synced("Collisions/a\u{f03a}b.md")
            .unwrap()
            .unwrap(),
        b"bytes"
    );

    let revision = engine.hash_synced("Collisions/a:b.md").unwrap().unwrap();
    engine
        .move_synced(
            "Collisions/a:b.md",
            "Collisions/renamed: file?.md",
            &revision,
        )
        .unwrap();
    assert!(!workspace.path().join("Collisions/a\u{f03a}b.md").exists());
    assert!(
        workspace
            .path()
            .join("Collisions/renamed\u{f03a} file\u{f03f}.md")
            .is_file()
    );
    let revision = engine.hash_synced("Notes/CON").unwrap().unwrap();
    engine.delete_synced("Notes/CON", &revision).unwrap();
    assert!(!workspace.path().join("Notes/\u{f143}ON").exists());

    // A local name outside the alias image is reported, not folded into
    // another canonical path.
    std::fs::write(workspace.path().join("bad\u{f0ff}.md"), b"x").unwrap();
    let listing = engine.synced_listing().unwrap();
    assert!(
        listing
            .files
            .iter()
            .all(|file| file.relative_path != "bad\u{f0ff}.md")
    );
    assert!(
        listing
            .skipped
            .iter()
            .any(|entry| entry.reason == SkipReason::UnsupportedName)
    );
}

#[test]
fn windows_aliases_refuse_special_components_before_mapping() {
    let (workspace, _app_data, engine) = engine();
    engine.set_windows_sync_names(true);
    let outside = tempdir().unwrap();
    let source = outside.path().join("download.plain");
    std::fs::write(&source, b"x").unwrap();
    for path in [
        "../outside.md",
        "/etc/hosts",
        "Notes/..",
        "Notes/.",
        ".noura/settings/.",
        "Notes//Plan.md",
        "Notes/\0bad.md",
    ] {
        for error in [
            engine
                .write_synced(path, b"x", &SyncedExpect::Absent)
                .unwrap_err(),
            engine
                .write_synced_from(path, &source, &revision(b"x"), &SyncedExpect::Absent)
                .unwrap_err(),
            engine
                .move_synced("Plan.md", path, &revision(b"x"))
                .unwrap_err(),
            engine.delete_synced(path, &revision(b"x")).unwrap_err(),
            engine.read_synced(path).unwrap_err(),
            engine.hash_synced(path).unwrap_err(),
            engine.open_synced(path).unwrap_err(),
        ] {
            assert_eq!(error.code, "unsafe_path", "{path}");
        }
        assert_eq!(engine.synced_entry(path), local_core::SyncedEntry::Other);
    }
    assert!(!workspace.path().join("outside.md").exists());
}

#[test]
fn windows_aliases_map_journal_authors_to_local_paths() {
    let (_workspace, _app_data, engine) = engine();
    engine.set_windows_sync_names(true);
    engine.set_file_authors(vec![(
        "Notes/HEC: Lecture.md".into(),
        "rev".into(),
        Some("account".into()),
    )]);
    assert_eq!(
        engine.author_of("Notes/HEC\u{f03a} Lecture.md", "rev"),
        local_core::AuthorRecord::Known {
            account: Some("account".into())
        }
    );
    assert_eq!(
        engine.author_of("Notes/HEC: Lecture.md", "rev"),
        local_core::AuthorRecord::NoEntry
    );
}

#[test]
fn a_write_creates_the_file_and_its_folders_on_disk_and_in_the_index() {
    let (workspace, _app_data, engine) = engine();
    let mut events = engine.subscribe();
    let before = engine.change_counts();
    let (result, synced) = local_core::durability_probe::record(|| {
        engine.write_synced("Notes/Week/Plan.md", NOTE, &SyncedExpect::Absent)
    });
    result.unwrap();
    assert_eq!(
        std::fs::read(workspace.path().join("Notes/Week/Plan.md")).unwrap(),
        NOTE
    );
    // The file's folder, and each folder the write created, reached the disk
    // before the write returned.
    let root = workspace.path().canonicalize().unwrap();
    let synced: Vec<_> = synced
        .iter()
        .map(|p| p.canonicalize().unwrap_or_else(|_| p.clone()))
        .collect();
    for folder in ["Notes/Week", "Notes", ""] {
        assert!(
            synced.contains(&root.join(folder).canonicalize().unwrap()),
            "{folder} wasn't synced: {synced:?}"
        );
    }
    let object = engine
        .get_object("note_01j9z3y7q8r2s4t6v8w0x2y4z6")
        .unwrap()
        .expect("the index holds the note");
    assert_eq!(object.relative_path, "Notes/Week/Plan.md");
    assert!(engine.change_counts().outside > before.outside);
    let mut heard = false;
    while let Ok(event) = events.try_recv() {
        heard |=
            event.event_type == "file:changed" && event.source == local_core::EventSource::Sync;
    }
    assert!(heard, "the views hear of the synced change");
}

#[test]
fn a_write_never_replaces_an_outside_edit() {
    let (workspace, _app_data, engine) = engine();
    let file = workspace.path().join("Plan.md");
    std::fs::write(&file, b"# Mine\n").unwrap();

    let error = engine
        .write_synced("Plan.md", b"# Theirs\n", &SyncedExpect::Absent)
        .unwrap_err();
    assert_eq!(error.code, "revision_conflict");
    let error = engine
        .write_synced(
            "Plan.md",
            b"# Theirs\n",
            &SyncedExpect::Revision(revision(b"# Before\n")),
        )
        .unwrap_err();
    assert_eq!(error.code, "revision_conflict");
    assert_eq!(std::fs::read(&file).unwrap(), b"# Mine\n");

    engine
        .write_synced(
            "Plan.md",
            b"# Theirs\n",
            &SyncedExpect::Revision(revision(b"# Mine\n")),
        )
        .unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"# Theirs\n");
}

#[test]
fn a_move_checks_the_bytes_takes_the_file_along_and_leaves_no_empty_folder() {
    let (workspace, _app_data, engine) = engine();
    engine
        .write_synced("Old/Plan.md", NOTE, &SyncedExpect::Absent)
        .unwrap();
    let error = engine
        .move_synced("Old/Plan.md", "New/Plan.md", &revision(b"other"))
        .unwrap_err();
    assert_eq!(error.code, "revision_conflict");
    std::fs::write(workspace.path().join("Taken.md"), b"x").unwrap();
    let error = engine
        .move_synced("Old/Plan.md", "Taken.md", &revision(NOTE))
        .unwrap_err();
    assert_eq!(error.code, "path_exists");

    engine
        .move_synced("Old/Plan.md", "New/Plan.md", &revision(NOTE))
        .unwrap();
    // Whoever shows the file at its old path learns where it went.
    assert_eq!(
        engine.synced_move("Old/Plan.md").as_deref(),
        Some("New/Plan.md")
    );
    assert_eq!(engine.synced_move("New/Plan.md"), None);
    assert!(!workspace.path().join("Old").exists());
    assert_eq!(
        std::fs::read(workspace.path().join("New/Plan.md")).unwrap(),
        NOTE
    );
    let object = engine
        .get_object("note_01j9z3y7q8r2s4t6v8w0x2y4z6")
        .unwrap()
        .expect("indexed");
    assert_eq!(object.relative_path, "New/Plan.md");
}

#[test]
fn a_delete_checks_the_bytes_and_keeps_them_in_the_trash() {
    let (workspace, _app_data, engine) = engine();
    engine
        .write_synced("Notes/Plan.md", NOTE, &SyncedExpect::Absent)
        .unwrap();
    std::fs::write(workspace.path().join("Notes/Plan.md"), b"# Edited\n").unwrap();
    let error = engine
        .delete_synced("Notes/Plan.md", &revision(NOTE))
        .unwrap_err();
    assert_eq!(error.code, "revision_conflict");
    assert!(workspace.path().join("Notes/Plan.md").exists());

    engine
        .delete_synced("Notes/Plan.md", &revision(b"# Edited\n"))
        .unwrap();
    assert!(!workspace.path().join("Notes").exists());
    let trash = workspace.path().join(".noura/trash");
    let kept = walk(&trash);
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read(&kept[0]).unwrap(), b"# Edited\n");
    assert!(
        engine
            .get_object("note_01j9z3y7q8r2s4t6v8w0x2y4z6")
            .unwrap()
            .is_none()
    );
}

#[test]
fn every_write_stays_inside_the_workspace() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("Plan.md"), b"x").unwrap();
    for path in [
        "../outside.md",
        "/etc/hosts",
        ".noura/sync/state",
        ".git/config",
    ] {
        let error = engine
            .write_synced(path, b"x", &SyncedExpect::Absent)
            .unwrap_err();
        assert!(
            ["unsafe_path", "absolute_path", "reserved_path"].contains(&error.code.as_str()),
            "{path}: {}",
            error.code
        );
        assert!(engine.read_synced(path).is_err(), "{path}");
        assert!(
            engine
                .move_synced("Plan.md", path, &revision(b"x"))
                .is_err()
        );
        assert!(engine.delete_synced(path, &revision(b"x")).is_err());
    }
    #[cfg(unix)]
    {
        let outside = tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), workspace.path().join("Linked")).unwrap();
        let error = engine
            .write_synced("Linked/Plan.md", b"x", &SyncedExpect::Absent)
            .unwrap_err();
        assert_eq!(error.code, "symlink_escape");
        assert!(std::fs::read_dir(outside.path()).unwrap().next().is_none());
    }
}

#[test]
fn a_read_returns_the_bytes_or_nothing() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join("Plan.md"), b"# Plan\n").unwrap();
    assert_eq!(engine.read_synced("Plan.md").unwrap().unwrap(), b"# Plan\n");
    assert!(engine.read_synced("Missing.md").unwrap().is_none());
    std::fs::write(workspace.path().join(".Cloud.md.icloud"), b"").unwrap();
    assert_eq!(
        engine.read_synced("Cloud.md").unwrap_err().code,
        "file_not_downloaded"
    );
}

/// A large file sync streams from outside the workspace, as a downloaded
/// attachment.
fn attachment(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn a_streamed_write_lands_whole_and_durable_from_a_file_outside() {
    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    let source = outside.path().join("download.plain");
    let bytes = attachment(3 * 1024 * 1024 + 17);
    std::fs::write(&source, &bytes).unwrap();
    let (result, synced) = local_core::durability_probe::record(|| {
        engine.write_synced_from(
            "Docs/Week/Report.pdf",
            &source,
            &revision(&bytes),
            &SyncedExpect::Absent,
        )
    });
    result.unwrap();
    assert!(std::fs::read(workspace.path().join("Docs/Week/Report.pdf")).unwrap() == bytes);
    let root = workspace.path().canonicalize().unwrap();
    let synced: Vec<_> = synced
        .iter()
        .map(|p| p.canonicalize().unwrap_or_else(|_| p.clone()))
        .collect();
    for folder in ["Docs/Week", "Docs", ""] {
        assert!(
            synced.contains(&root.join(folder).canonicalize().unwrap()),
            "{folder} wasn't synced: {synced:?}"
        );
    }
    assert_eq!(
        engine.hash_synced("Docs/Week/Report.pdf").unwrap(),
        Some(revision(&bytes))
    );
    assert!(engine.hash_synced("Missing.pdf").unwrap().is_none());
    let mut opened = Vec::new();
    std::io::Read::read_to_end(
        &mut engine.open_synced("Docs/Week/Report.pdf").unwrap().unwrap(),
        &mut opened,
    )
    .unwrap();
    assert!(opened == bytes);

    // The same bytes again over the file with its revision round-trip.
    engine
        .write_synced_from(
            "Docs/Week/Report.pdf",
            &source,
            &revision(&bytes),
            &SyncedExpect::Revision(revision(&bytes)),
        )
        .unwrap();
    assert!(std::fs::read(workspace.path().join("Docs/Week/Report.pdf")).unwrap() == bytes);
}

#[test]
fn a_streamed_write_never_replaces_an_outside_edit_or_writes_changed_bytes() {
    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    let source = outside.path().join("download.plain");
    let theirs = attachment(400_000);
    std::fs::write(&source, &theirs).unwrap();
    let file = workspace.path().join("Report.pdf");
    std::fs::write(&file, b"mine").unwrap();

    for expected in [
        SyncedExpect::Absent,
        SyncedExpect::Revision(revision(b"before")),
    ] {
        let error = engine
            .write_synced_from("Report.pdf", &source, &revision(&theirs), &expected)
            .unwrap_err();
        assert_eq!(error.code, "revision_conflict");
        assert_eq!(std::fs::read(&file).unwrap(), b"mine");
    }

    // A source whose bytes no longer have the revision writes nothing.
    let error = engine
        .write_synced_from(
            "Report.pdf",
            &source,
            &revision(b"other"),
            &SyncedExpect::Revision(revision(b"mine")),
        )
        .unwrap_err();
    assert_eq!(error.code, "sync_source_changed");
    assert_eq!(std::fs::read(&file).unwrap(), b"mine");
    let error = engine
        .write_synced_from(
            "New.pdf",
            &source,
            &revision(b"other"),
            &SyncedExpect::Absent,
        )
        .unwrap_err();
    assert_eq!(error.code, "sync_source_changed");
    assert!(!workspace.path().join("New.pdf").exists());
}

#[test]
fn a_streamed_write_and_read_stay_inside_the_workspace() {
    #[cfg_attr(not(unix), allow(unused_variables))]
    let (workspace, _app_data, engine) = engine();
    let outside = tempdir().unwrap();
    let source = outside.path().join("download.plain");
    std::fs::write(&source, b"x").unwrap();
    for path in [
        "../outside.pdf",
        "/etc/hosts",
        ".noura/sync/state",
        ".git/x",
    ] {
        let error = engine
            .write_synced_from(path, &source, &revision(b"x"), &SyncedExpect::Absent)
            .unwrap_err();
        assert!(
            ["unsafe_path", "absolute_path", "reserved_path"].contains(&error.code.as_str()),
            "{path}: {}",
            error.code
        );
        assert!(engine.hash_synced(path).is_err(), "{path}");
        assert!(engine.open_synced(path).is_err(), "{path}");
    }
    #[cfg(unix)]
    {
        let elsewhere = tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), workspace.path().join("Linked")).unwrap();
        let error = engine
            .write_synced_from(
                "Linked/Report.pdf",
                &source,
                &revision(b"x"),
                &SyncedExpect::Absent,
            )
            .unwrap_err();
        assert_eq!(error.code, "symlink_escape");
        assert!(
            std::fs::read_dir(elsewhere.path())
                .unwrap()
                .next()
                .is_none()
        );
    }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_owned()];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
}
