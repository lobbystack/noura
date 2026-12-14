//! Another app that rewrites a file in place truncates it, then writes the
//! new bytes, so for a moment the file is empty. The index waits out that
//! moment: an object whose file another app rewrites never leaves the
//! index, while a file that stays empty still counts as emptied.

use std::time::Duration;

use local_core::WorkspaceEngine;
use tempfile::tempdir;

const ID: &str = "note_01k00000000000000000000009";
const PATH: &str = "Plan.md";

fn note(body: &str) -> String {
    format!("---\nid: {ID}\ntype: note\n---\n{body}\n")
}

fn engine() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
    let workspace = tempdir().unwrap();
    let app_data = tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
    std::fs::write(workspace.path().join(PATH), note("# Plan")).unwrap();
    engine.read_object(ID).expect("the note is indexed");
    (workspace, app_data, engine)
}

#[test]
fn a_read_while_another_app_rewrites_the_file_finds_the_object() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join(PATH);
    // The other app truncated the file and writes its bytes a moment
    // after the read starts.
    std::fs::write(&path, b"").unwrap();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&path, note("# Plan, revised")).unwrap();
    });

    let read = engine.read_object(ID).expect("the object is still there");
    writer.join().unwrap();
    assert!(read.body.contains("revised"), "{}", read.body);
    let notes = engine.list_objects("note").unwrap();
    assert!(notes.iter().any(|object| object.id == ID));
}

#[test]
fn a_file_that_stays_empty_no_longer_holds_its_object() {
    let (workspace, _app_data, engine) = engine();
    std::fs::write(workspace.path().join(PATH), b"").unwrap();

    let error = engine.read_object(ID).unwrap_err();
    assert_eq!(error.code, "object_not_found");
    assert!(engine.list_objects("note").unwrap().is_empty());
}
