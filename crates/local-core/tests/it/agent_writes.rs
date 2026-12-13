//! The writes a run's file tools make: revision-checked, durable, indexed
//! and kept apart from the paths no tool may write. Files stay canonical:
//! a write the index missed, a move, another app's edit and a rebuilt
//! index all agree with the bytes on disk.

use local_core::WorkspaceEngine;
use workspace_format::{revision, text_edit::TextEdit};

struct Workspace {
    root: tempfile::TempDir,
    app_data: tempfile::TempDir,
    engine: WorkspaceEngine,
}

impl Workspace {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
        Self {
            root,
            app_data,
            engine,
        }
    }

    fn reopen(self) -> Self {
        let Self {
            root,
            app_data,
            engine,
        } = self;
        drop(engine);
        let engine = WorkspaceEngine::open_with_app_data(root.path(), app_data.path()).unwrap();
        Self {
            root,
            app_data,
            engine,
        }
    }

    fn read(&self, relative: &str) -> Vec<u8> {
        std::fs::read(self.root.path().join(relative)).unwrap()
    }

    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

const ID: &str = "note_01jd8x3k9q2m7v4c6b1n0p5r8n";

#[test]
fn a_note_round_trips_through_writes_edits_and_a_rebuilt_index() {
    let workspace = Workspace::new();
    let engine = &workspace.engine;
    let text = format!("---\nid: {ID}\ntype: note\n---\nSeeds.\n");
    let created = engine
        .write_text_checked("Notes/Garden.md", &text, None)
        .unwrap();
    assert!(created.created);
    assert_eq!(created.object_id.as_deref(), Some(ID));
    assert_eq!(workspace.read("Notes/Garden.md"), text.as_bytes());
    assert_eq!(
        engine.read_object(ID).unwrap().relative_path,
        "Notes/Garden.md"
    );
    let read = engine.read_raw_markdown("Notes/Garden.md").unwrap();
    assert_eq!(read.revision, created.revision);
    let edited = engine
        .edit_text_checked(
            "Notes/Garden.md",
            &[TextEdit {
                old_text: "Seeds.".to_owned(),
                new_text: "Bulbs.".to_owned(),
            }],
            &read.revision,
        )
        .unwrap();
    assert!(!edited.created);
    assert_eq!(engine.read_object(ID).unwrap().body, "Bulbs.\n");

    // Delete the index: the files rebuild the same state.
    let workspace = workspace.reopen();
    workspace.engine.rebuild_index().unwrap();
    let object = workspace.engine.read_object(ID).unwrap();
    assert_eq!(object.relative_path, "Notes/Garden.md");
    assert_eq!(object.body, "Bulbs.\n");
    assert_eq!(object.revision, edited.revision);
}

#[test]
fn a_moved_or_changed_file_fails_and_keeps_its_bytes() {
    let workspace = Workspace::new();
    let engine = &workspace.engine;
    let written = engine
        .write_text_checked("Notes/Plan.md", "One.\n", None)
        .unwrap();
    // Another app moves the file: the write to its old path finds nothing
    // where the run read it, and creates nothing there.
    engine
        .move_file("Notes/Plan.md", "Archive/Plan.md")
        .unwrap();
    let moved = engine
        .write_text_checked("Notes/Plan.md", "Two.\n", Some(&written.revision))
        .unwrap_err();
    assert_eq!(moved.code, "file_changed");
    assert_eq!(
        moved.details.unwrap()["currentRevision"],
        serde_json::Value::Null
    );
    assert!(!workspace.root.path().join("Notes/Plan.md").exists());
    // Another app edits it: the stale write fails with the new revision.
    workspace.write("Archive/Plan.md", b"Theirs.\n");
    let stale = engine
        .edit_text_checked(
            "Archive/Plan.md",
            &[TextEdit {
                old_text: "One".to_owned(),
                new_text: "Two".to_owned(),
            }],
            &written.revision,
        )
        .unwrap_err();
    assert_eq!(stale.code, "file_changed");
    assert_eq!(
        stale.details.unwrap()["currentRevision"],
        revision(b"Theirs.\n")
    );
    assert_eq!(workspace.read("Archive/Plan.md"), b"Theirs.\n");
}

#[test]
fn an_id_the_index_hasnt_seen_still_counts_as_taken() {
    let workspace = Workspace::new();
    // Another app writes a note the index doesn't know of yet.
    workspace.write(
        "Notes/Elsewhere.md",
        format!("---\nid: {ID}\ntype: note\n---\nMine.\n").as_bytes(),
    );
    let copy = workspace
        .engine
        .write_text_checked(
            "Notes/Copy.md",
            &format!("---\nid: {ID}\ntype: note\n---\nCopy.\n"),
            None,
        )
        .unwrap_err();
    assert_eq!(copy.code, "duplicate_id");
    assert!(!workspace.root.path().join("Notes/Copy.md").exists());
}

#[test]
fn malformed_and_non_text_files_stay_as_they_are() {
    let workspace = Workspace::new();
    let engine = &workspace.engine;
    let latin1 = b"caf\xe9\n";
    workspace.write("Notes/Latin.txt", latin1);
    let edited = engine
        .edit_text_checked(
            "Notes/Latin.txt",
            &[TextEdit {
                old_text: "caf".to_owned(),
                new_text: "tea".to_owned(),
            }],
            &revision(latin1),
        )
        .unwrap_err();
    assert_eq!(edited.code, "not_text");
    assert_eq!(workspace.read("Notes/Latin.txt"), latin1);
    // A malformed note isn't managed, so a write replaces it whole.
    let broken = b"---\nid: [broken\n---\nBody.\n";
    workspace.write("Notes/Broken.md", broken);
    engine
        .write_text_checked("Notes/Broken.md", "Fixed.\n", Some(&revision(broken)))
        .unwrap();
    assert_eq!(workspace.read("Notes/Broken.md"), b"Fixed.\n");
    // A write keeps the file's CRLF and byte-order mark.
    let crlf = b"\xEF\xBB\xBFOne\r\nTwo\r\n";
    workspace.write("Notes/Crlf.md", crlf);
    engine
        .write_text_checked("Notes/Crlf.md", "One\nThree\n", Some(&revision(crlf)))
        .unwrap();
    assert_eq!(
        workspace.read("Notes/Crlf.md"),
        b"\xEF\xBB\xBFOne\r\nThree\r\n"
    );
}

#[test]
fn a_chats_plan_lives_beside_it_and_leaves_with_it() {
    use local_core::{ChatRetention, CreateChatInput};
    let workspace = Workspace::new();
    let engine = &workspace.engine;
    let chat = engine
        .create_chat(CreateChatInput {
            title: "Trip".into(),
            retention: Some(ChatRetention::Ephemeral),
            retention_days: Some(30),
        })
        .unwrap()
        .value;
    assert!(engine.read_chat_plan(&chat.id).unwrap().is_none());
    let path = engine
        .write_chat_plan(&chat.id, "- [ ] Pick a date\n")
        .unwrap();
    let folder = chat.relative_path.rsplit_once('/').unwrap().0.to_owned();
    assert_eq!(path, format!("{folder}/Plan.md"));
    assert_eq!(workspace.read(&path), b"- [ ] Pick a date\n");
    engine
        .write_chat_plan(&chat.id, "- [x] Pick a date\n")
        .unwrap();
    let read = engine.read_chat_plan(&chat.id).unwrap().unwrap();
    assert_eq!(read.body, "- [x] Pick a date\n");
    // The plan is no message, and the file tools can't reach it.
    assert!(engine.read_chat(&chat.id).unwrap().messages.is_empty());
    assert_eq!(
        engine.check_agent_write(&path).unwrap_err().code,
        "path_not_writable"
    );
    // A plan anywhere else in the folder keeps the chat; beside `chat.md`
    // it leaves with it.
    workspace.write(&format!("{folder}/messages/Plan.md"), b"- [ ] Stray\n");
    assert!(
        engine
            .expire_chats("2031-01-01T00:00:00Z")
            .unwrap()
            .is_empty()
    );
    std::fs::remove_file(
        workspace
            .root
            .path()
            .join(format!("{folder}/messages/Plan.md")),
    )
    .unwrap();
    std::fs::remove_dir(workspace.root.path().join(format!("{folder}/messages"))).unwrap();
    assert_eq!(
        engine.expire_chats("2031-01-01T00:00:00Z").unwrap(),
        vec![chat.id]
    );
    assert!(!workspace.root.path().join(&folder).exists());
}
