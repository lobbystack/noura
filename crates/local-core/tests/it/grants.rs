//! Signed consent records, `.noura/grants/<orb-id>/` and
//! `.noura/approvals/<run-id>/` (v1.md, Grants): the kernel's store writes
//! each record once, durably, and only there; nothing else writes under
//! those folders; sync lists their files and nothing else new under
//! `.noura`; and an edit in another app reaches the app as a change of
//! that path.

#![allow(
    clippy::result_large_err,
    reason = "CoreError is the engine's structured error, as in the library"
)]

use std::time::Duration;

use local_core::{CreateObjectInput, RawSaveInput, WorkspaceEngine};
use tempfile::tempdir;

const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8t";
const RUN: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8z";

fn engine() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    (workspace, app_data, engine)
}

fn grant() -> String {
    format!(".noura/grants/{ORB}/1-48ab3b125beb5bdb50f6e73fd04d4bac.yaml")
}

#[test]
fn a_record_is_written_once_and_on_disk_when_the_write_returns() {
    let (workspace, _app_data, engine) = engine();
    let folder = format!(".noura/grants/{ORB}");
    assert!(engine.read_consent_records(&folder).unwrap().is_empty());

    engine.write_consent_record(&grant(), b"tag: x\n").unwrap();
    assert_eq!(
        std::fs::read(workspace.path().join(grant())).unwrap(),
        b"tag: x\n"
    );
    let read = engine.read_consent_records(&folder).unwrap();
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].relative_path, grant());

    // A record never changes in place.
    let again = engine.write_consent_record(&grant(), b"tag: y\n");
    assert_eq!(again.unwrap_err().code, "already_exists");
    assert_eq!(
        std::fs::read(workspace.path().join(grant())).unwrap(),
        b"tag: x\n"
    );

    // Dot files, folders and other names stay out of the read.
    std::fs::write(workspace.path().join(&folder).join(".DS_Store"), b"x").unwrap();
    std::fs::create_dir(workspace.path().join(&folder).join("old")).unwrap();
    assert_eq!(engine.read_consent_records(&folder).unwrap().len(), 1);
    let approval = format!(".noura/approvals/{RUN}/call_1.yaml");
    engine.write_consent_record(&approval, b"tag: z\n").unwrap();
    assert_eq!(
        engine
            .read_consent_records(&format!(".noura/approvals/{RUN}"))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn nothing_but_the_kernel_writes_grants() {
    let (workspace, _app_data, engine) = engine();
    let markdown = grant().replace(".yaml", ".md");
    // The objects interface, which plugins and the MCP server use.
    let created = engine.create_object(CreateObjectInput {
        object_type: "note".to_owned(),
        title: "Grant".to_owned(),
        body: String::new(),
        relative_path: Some(markdown.clone()),
        properties: Default::default(),
    });
    assert!(created.is_err());
    // Raw note writes, which the editor and file tools use.
    let raw = engine.save_raw_markdown(RawSaveInput {
        relative_path: markdown.clone(),
        base_revision: String::new(),
        base_body: String::new(),
        local_body: "x".to_owned(),
    });
    assert!(raw.is_err());
    assert!(!workspace.path().join(&markdown).exists());
    assert!(!workspace.path().join(".noura/grants").exists());

    // The kernel's store writes only consent records.
    for refused in [
        ".noura/settings/calendar.yaml".to_owned(),
        ".noura/workspace.yaml".to_owned(),
        format!(".noura/grants/{ORB}/a/1.yaml"),
        format!(".noura/grants/{ORB}/.hidden"),
        format!(".noura/grants/{ORB}/../../workspace.yaml"),
        "Notes/1.yaml".to_owned(),
    ] {
        assert!(
            engine.write_consent_record(&refused, b"x").is_err(),
            "{refused}"
        );
    }
}

#[test]
fn sync_lists_the_records_and_nothing_else_new_under_noura() {
    let (workspace, _app_data, engine) = engine();
    engine.write_consent_record(&grant(), b"tag: x\n").unwrap();
    let approval = format!(".noura/approvals/{RUN}/call_1.yaml");
    engine.write_consent_record(&approval, b"tag: z\n").unwrap();
    let root = workspace.path();
    std::fs::write(root.join(format!(".noura/grants/{ORB}/.DS_Store")), b"x").unwrap();
    std::fs::write(root.join(".noura/grants/loose.yaml"), b"x").unwrap();
    std::fs::create_dir_all(root.join(".noura/leases")).unwrap();
    std::fs::write(root.join(".noura/leases/a.yaml"), b"x").unwrap();

    let listing = engine.synced_listing().unwrap();
    let listed: Vec<&str> = listing
        .files
        .iter()
        .map(|file| file.relative_path.as_str())
        .filter(|path| path.starts_with(".noura/"))
        .collect();
    assert_eq!(listed, [approval.as_str(), grant().as_str()]);
}

#[test]
fn an_edit_in_another_app_reaches_the_app() {
    let (workspace, _app_data, engine) = engine();
    engine.force_watch_fault(local_core::WatchFault::Silent);
    let mut events = engine.subscribe();
    // Another app, or sync on a computer without Noura running, makes the
    // folders and a record at once.
    std::fs::create_dir_all(workspace.path().join(format!(".noura/grants/{ORB}"))).unwrap();
    std::fs::write(workspace.path().join(grant()), b"tag: x\n").unwrap();
    // While the disk is busy, macOS can hold its reports back for minutes,
    // so the test makes them: one of the new folder alone, as from a
    // watcher that watches it only once it reports it, and one of the file.
    for reported in [".noura/grants".to_owned(), grant()] {
        engine.inject_watch_event(vec![engine.root().join(&reported)]);
        engine
            .poll_external_changes(Duration::from_millis(50))
            .unwrap();
        let found = std::iter::from_fn(|| events.try_recv().ok()).any(|event| {
            event.source == local_core::EventSource::External
                && event.payload["paths"]
                    .as_array()
                    .is_some_and(|paths| paths.iter().any(|path| *path == grant()))
        });
        assert!(found, "a report of {reported} never reached the app");
    }
    // The record stays out of the index.
    assert!(engine.list_workspace_entries().unwrap().is_empty());
}
