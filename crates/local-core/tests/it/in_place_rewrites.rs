//! Another app that rewrites a file in place truncates it, then writes the
//! new bytes, so for a moment the file is empty. The index waits out that
//! moment: an object whose file another app rewrites never leaves the
//! index, while a file that stays empty still counts as emptied.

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
    // The other app truncated the file, and writes its bytes once a read
    // has found it empty.
    std::fs::write(&path, b"").unwrap();
    engine.set_rewrite_wait_hook(Some(Box::new(|path| {
        std::fs::write(path, note("# Plan, revised")).unwrap();
    })));

    let read = engine.read_object(ID).expect("the object is still there");
    assert!(read.body.contains("revised"), "{}", read.body);
    let notes = engine.list_objects("note").unwrap();
    assert!(notes.iter().any(|object| object.id == ID));
}

#[test]
fn a_read_partway_through_another_apps_rewrite_finds_the_object() {
    let (workspace, _app_data, engine) = engine();
    let path = workspace.path().join(PATH);
    let complete = note("# Plan, revised");
    // The other app has written only the opening of the frontmatter.
    std::fs::write(&path, &complete.as_bytes()[..10]).unwrap();
    engine.set_rewrite_wait_hook(Some(Box::new(move |path| {
        std::fs::write(path, &complete).unwrap();
    })));

    let read = engine.read_object(ID).expect("the object is still there");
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
