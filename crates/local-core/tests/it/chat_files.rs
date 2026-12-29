//! Files attached to a chat from outside the workspace: safe names, no
//! overwrites, one copy per content, nothing left by a failed copy, and
//! what the chat's own life does to them.

use std::path::Path;

use local_core::{
    AppendChatUserMessageInput, Chat, ChatFileSource, ChatRetention, CreateChatInput,
    MAX_CHAT_FILE_BYTES, Reach, SearchInput, StageScope, WorkspaceEngine,
};
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    outside: TempDir,
    _app_data: TempDir,
    engine: WorkspaceEngine,
}

fn fixture() -> Fixture {
    let root = tempfile::tempdir().unwrap();
    let app_data = tempfile::tempdir().unwrap();
    let engine = WorkspaceEngine::create_with_app_data(root.path(), app_data.path()).unwrap();
    Fixture {
        root,
        outside: tempfile::tempdir().unwrap(),
        _app_data: app_data,
        engine,
    }
}

impl Fixture {
    fn chat(&self, title: &str) -> Chat {
        let retention = ChatRetention::Ephemeral;
        self.engine
            .create_chat(CreateChatInput {
                title: title.to_owned(),
                retention: Some(retention),
                retention_days: Some(30),
            })
            .unwrap()
            .value
    }

    /// Attach `bytes` as `name` and return the copy's path.
    fn attach(&self, chat: &str, name: &str, bytes: &[u8]) -> String {
        let folder = self.engine.chat_folder(chat).unwrap();
        self.engine
            .attach_chat_file(&folder, name, ChatFileSource::Bytes(bytes))
            .unwrap()
            .relative_path
    }

    fn say(&self, chat: &str, words: &str) {
        let revision = self.engine.read_chat(chat).unwrap().chat.revision;
        self.engine
            .append_chat_user_message(AppendChatUserMessageInput {
                chat_id: chat.to_owned(),
                run_id: "run_1".to_owned(),
                content: words.to_owned(),
                epoch: None,
                expected_chat_revision: revision,
            })
            .unwrap();
    }

    fn holds(&self, folder: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.root.path().join(folder))
            .map(|entries| {
                entries
                    .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').unwrap().0
}

#[test]
fn a_file_is_copied_byte_for_byte_and_the_original_stays() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let original = fixture.outside.path().join("scan.pdf");
    std::fs::write(&original, b"%PDF\xff\xfe").unwrap();
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let copy = fixture
        .engine
        .attach_chat_file(&folder, "scan.pdf", ChatFileSource::Path(&original))
        .unwrap();
    assert!(copy.created);
    assert_eq!(copy.relative_path, format!("{folder}/files/scan.pdf"));
    assert_eq!(
        std::fs::read(fixture.root.path().join(&copy.relative_path)).unwrap(),
        b"%PDF\xff\xfe"
    );
    assert!(original.exists());
    assert_eq!(fixture.holds(&format!("{folder}/files")), ["scan.pdf"]);
    assert_eq!(
        fixture.engine.chat_holding(&copy.relative_path),
        Some(folder)
    );
}

#[test]
fn a_hostile_name_stays_in_the_chats_folder() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    for (at, name) in [
        "../../../escape.txt",
        "/etc/passwd",
        "..\\..\\boot.ini",
        "C:\\Windows\\NUL",
        "a/../../b.txt",
        "..",
        "",
        "\0\n",
        "x]] [[Garden#y|z.txt",
        ".noura",
        "aux.png",
    ]
    .into_iter()
    .enumerate()
    {
        let path = fixture.attach(&chat.id, name, format!("bytes {at}").as_bytes());
        assert_eq!(folder_of(&path), format!("{folder}/files"), "{name:?}");
        let made = path.rsplit('/').next().unwrap();
        assert!(!made.starts_with('.'), "{made}");
        assert!(
            !made.contains(['\\', ':', '[', ']', '#', '|', '\0', '\n']),
            "{made}"
        );
        assert!(fixture.root.path().join(&path).is_file());
    }
    assert_eq!(fixture.holds("Chats").len(), 1);
}

#[test]
fn a_taken_name_gets_a_number_and_the_same_file_gets_one_copy() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let first = fixture.attach(&chat.id, "photo.png", b"one");
    // macOS and Windows take these for the same name.
    let second = fixture.attach(&chat.id, "Photo.PNG", b"two");
    assert!(second.ends_with("/files/Photo 1.PNG"), "{second}");
    // The same file again, under its name or its number, is the one there.
    assert_eq!(fixture.attach(&chat.id, "photo.png", b"two"), second);
    // Under another name it's another file, which keeps that name.
    let other = fixture.attach(&chat.id, "other.png", b"one");
    assert!(other.ends_with("/files/other.png"), "{other}");
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let again = fixture
        .engine
        .attach_chat_file(&folder, "photo.png", ChatFileSource::Bytes(b"one"))
        .unwrap();
    assert!(!again.created);
    // Taking back a message's copies leaves one it only reused.
    fixture.engine.take_back_chat_files(&folder, &[again]);
    assert_eq!(
        std::fs::read(fixture.root.path().join(&first)).unwrap(),
        b"one"
    );
    assert_eq!(fixture.holds(&format!("{folder}/files")).len(), 3);
    // Another chat keeps a copy of its own.
    let other = fixture.chat("Shed");
    assert_ne!(fixture.attach(&other.id, "photo.png", b"one"), first);
}

#[test]
fn a_refused_file_leaves_nothing_and_says_why() {
    let fixture = fixture();
    let outside = fixture.outside.path();
    let large = outside.join("large.bin");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(MAX_CHAT_FILE_BYTES + 1)
        .unwrap();
    let code = |path: &Path| {
        fixture
            .engine
            .attach_chat_file("Chats/new--123456", "x", ChatFileSource::Path(path))
            .unwrap_err()
            .code
    };
    assert_eq!(code(&large), "chat_file_too_large");
    assert_eq!(code(&outside.join("gone.txt")), "chat_file_missing");
    assert_eq!(code(outside), "chat_file_not_a_file");
    assert_eq!(code(Path::new("relative.txt")), "chat_file_missing");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&large, outside.join("link")).unwrap();
        assert_eq!(code(&outside.join("link")), "chat_file_not_a_file");
    }
    assert!(!fixture.root.path().join("Chats").exists());
}

#[cfg(unix)]
#[test]
fn a_failed_write_leaves_no_copy_and_no_folder() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let kept = fixture.attach(&chat.id, "kept.txt", b"kept");
    let files = fixture.root.path().join(folder_of(&kept));
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o500)).unwrap();
    let failed = fixture
        .engine
        .attach_chat_file(&folder, "new.txt", ChatFileSource::Bytes(b"new"));
    std::fs::set_permissions(&files, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(failed.is_err());
    assert_eq!(fixture.holds(&format!("{folder}/files")), ["kept.txt"]);
}

#[cfg(unix)]
#[test]
fn a_files_folder_that_links_out_of_the_workspace_is_refused() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    std::os::unix::fs::symlink(
        fixture.outside.path(),
        fixture.root.path().join(&folder).join("files"),
    )
    .unwrap();
    assert!(
        fixture
            .engine
            .attach_chat_file(&folder, "x.txt", ChatFileSource::Bytes(b"x"))
            .is_err()
    );
    assert_eq!(
        std::fs::read_dir(fixture.outside.path()).unwrap().count(),
        0
    );
}

#[test]
fn copies_taken_back_leave_no_trace_of_a_chat_that_never_was() {
    let fixture = fixture();
    let id = local_core::new_object_id("chat");
    let folder = fixture.engine.new_chat_folder(&id, "Garden").unwrap();
    let copy = fixture
        .engine
        .attach_chat_file(&folder, "a.txt", ChatFileSource::Bytes(b"a"))
        .unwrap();
    assert!(fixture.root.path().join(&copy.relative_path).exists());
    fixture.engine.take_back_chat_files(&folder, &[copy]);
    assert!(fixture.holds("Chats").is_empty());
    // A chat made after its files lands in the same folder.
    fixture
        .engine
        .attach_chat_file(&folder, "a.txt", ChatFileSource::Bytes(b"a"))
        .unwrap();
    let chat = fixture
        .engine
        .create_chat_with_id(
            &id,
            CreateChatInput {
                title: "Garden".to_owned(),
                retention: None,
                retention_days: None,
            },
        )
        .unwrap()
        .value;
    assert_eq!(folder_of(&chat.relative_path), folder);
}

#[test]
fn an_attached_note_is_no_note_and_takes_nothing_from_the_one_it_copies() {
    let fixture = fixture();
    let note = "---\nid: note_01j00000000000000000000001\ntype: note\naliases: [Beds]\n---\nZucchini and [[Shed]].\n";
    std::fs::create_dir(fixture.root.path().join("Deep")).unwrap();
    std::fs::write(fixture.root.path().join("Deep/Plan.md"), note).unwrap();
    std::fs::write(fixture.root.path().join("Shed.md"), "Tools.\n").unwrap();
    fixture.engine.reconcile().unwrap();
    let chat = fixture.chat("Garden");
    let copy = fixture.attach(&chat.id, "Plan.md", note.as_bytes());
    let check = |engine: &WorkspaceEngine| {
        assert_eq!(
            engine
                .read_object("note_01j00000000000000000000001")
                .unwrap()
                .relative_path,
            "Deep/Plan.md"
        );
        assert!(engine.identity_conflicts().unwrap().is_empty());
        let found = engine
            .search(&SearchInput {
                query: "zucchini".to_owned(),
                ..SearchInput::default()
            })
            .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].relative_path, "Deep/Plan.md");
        assert_eq!(engine.backlinks("Shed.md").unwrap().len(), 1);
        assert_eq!(
            engine.resolve_file(None, "Plan").unwrap().as_deref(),
            Some("Deep/Plan.md")
        );
        assert_eq!(
            engine.resolve_file(None, &copy).unwrap().as_deref(),
            Some(copy.as_str())
        );
        assert!(
            engine
                .recent_file_summaries(20)
                .unwrap()
                .iter()
                .all(|file| !file.relative_path.starts_with("Chats/"))
        );
    };
    check(&fixture.engine);
    // The same from a walk of the files alone.
    let app_data = tempfile::tempdir().unwrap();
    let rebuilt =
        WorkspaceEngine::open_with_app_data(fixture.root.path(), app_data.path()).unwrap();
    rebuilt.reconcile().unwrap();
    check(&rebuilt);
}

#[test]
fn a_deleted_chat_takes_its_files_and_brings_them_back() {
    let fixture = fixture();
    fixture.engine.set_system_trash(None);
    let chat = fixture.chat("Garden");
    let copy = fixture.attach(&chat.id, "photo.png", b"pixels");
    fixture.say(&chat.id, &format!("Look ![[{copy}]]"));
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let trashed = fixture.engine.trash_path(&folder).unwrap().unwrap();
    assert!(!fixture.root.path().join(&copy).exists());
    assert_eq!(fixture.engine.resolve_file(None, &copy).unwrap(), None);
    std::fs::rename(
        fixture.root.path().join(trashed),
        fixture.root.path().join(&folder),
    )
    .unwrap();
    fixture.engine.reconcile().unwrap();
    let read = fixture.engine.read_chat(&chat.id).unwrap();
    assert_eq!(read.messages.len(), 1);
    assert_eq!(
        fixture.engine.resolve_file(None, &copy).unwrap().as_deref(),
        Some(copy.as_str())
    );
    assert_eq!(
        std::fs::read(fixture.root.path().join(&copy)).unwrap(),
        b"pixels"
    );
}

#[test]
fn a_moved_or_renamed_chat_keeps_its_links() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    let photo = fixture.attach(&chat.id, "photo.png", b"pixels");
    let plan = fixture.attach(&chat.id, "Plan.md", b"Beds.\n");
    fixture.say(&chat.id, &format!("Look ![[{photo}]] ![[{plan}]]"));
    let revision = fixture.engine.read_chat(&chat.id).unwrap().chat.revision;
    fixture
        .engine
        .rename_chat(local_core::RenameChatInput {
            chat_id: chat.id.clone(),
            title: "Allotment".to_owned(),
            expected_chat_revision: revision,
        })
        .unwrap();
    assert!(fixture.root.path().join(&photo).exists());
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let links = |to: &str| {
        let read = fixture.engine.read_chat(&chat.id).unwrap();
        assert_eq!(
            read.messages[0].content,
            format!("Look ![[{to}/files/photo.png]] ![[{to}/files/Plan.md]]")
        );
        for name in ["photo.png", "Plan.md"] {
            let path = format!("{to}/files/{name}");
            assert_eq!(
                fixture.engine.resolve_file(None, &path).unwrap(),
                Some(path)
            );
        }
    };
    links(&folder);
    fixture
        .engine
        .move_folder(&folder, "Chats/allotment")
        .unwrap();
    links("Chats/allotment");
    // Another app moves it out of the folder.
    std::fs::create_dir(fixture.root.path().join("Archive")).unwrap();
    std::fs::rename(
        fixture.root.path().join("Chats/allotment"),
        fixture.root.path().join("Archive/allotment"),
    )
    .unwrap();
    fixture.engine.reconcile().unwrap();
    fixture.engine.reconcile().unwrap();
    // Outside Chats they are files like any other, linked by title.
    let read = fixture.engine.read_chat(&chat.id).unwrap();
    let text = &read.messages[0].content;
    let led: Vec<_> = workspace_format::links::body_links(text)
        .into_iter()
        .map(|link| {
            let source = Some(read.messages[0].relative_path.as_str());
            let path = fixture.engine.resolve_file(source, &text[link.target]);
            path.unwrap().unwrap()
        })
        .collect();
    assert_eq!(
        led,
        [
            "Archive/allotment/files/photo.png",
            "Archive/allotment/files/Plan.md"
        ]
    );
    assert_eq!(
        fixture
            .engine
            .chat_holding("Archive/allotment/files/photo.png")
            .as_deref(),
        Some("Archive/allotment")
    );
}

#[test]
fn an_expired_chat_goes_to_the_trash_with_its_files() {
    let fixture = fixture();
    fixture.engine.set_system_trash(None);
    let chat = fixture.chat("Garden");
    let copy = fixture.attach(&chat.id, "Plan.md", b"Beds.\n");
    let odd = fixture.chat("Shed");
    fixture.attach(&odd.id, "a.txt", b"a");
    let odd_files = fixture
        .root
        .path()
        .join(fixture.engine.chat_folder(&odd.id).unwrap())
        .join("files");
    // A folder there is none of Noura's, so its chat stays.
    std::fs::create_dir(odd_files.join("mine")).unwrap();
    let expired = fixture.engine.expire_chats("2099-01-01T00:00:00Z").unwrap();
    assert_eq!(expired, [chat.id]);
    assert!(!fixture.root.path().join(copy).exists());
    assert!(odd_files.join("a.txt").exists());
}

#[test]
fn an_ignored_kind_of_file_is_refused() {
    let fixture = fixture();
    fixture
        .engine
        .manifest_update(local_core::ManifestUpdateInput {
            ignore: Some(vec!["*.log".to_owned()]),
            ..Default::default()
        })
        .unwrap();
    let error = fixture
        .engine
        .attach_chat_file("Chats/new--123456", "a.log", ChatFileSource::Bytes(b"a"))
        .unwrap_err();
    assert_eq!(error.code, "chat_file_ignored");
    assert!(!fixture.root.path().join("Chats").exists());
}

#[test]
fn commands_see_no_attached_file_even_in_a_chat_moved_out_of_chats() {
    let fixture = fixture();
    let chat = fixture.chat("Garden");
    fixture.attach(&chat.id, "secret.txt", b"4711");
    let folder = fixture.engine.chat_folder(&chat.id).unwrap();
    let root = fixture.root.path();
    // A note called chat.md makes no chat of its folder.
    for (path, text) in [("Notes/chat.md", "On chats.\n"), ("Notes/files/a.txt", "a")] {
        std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        std::fs::write(root.join(path), text).unwrap();
    }
    assert_eq!(fixture.engine.chat_holding("Notes/files/a.txt"), None);
    for moved in [false, true] {
        if moved {
            std::fs::rename(root.join(&folder), root.join("Archive")).unwrap();
        }
        fixture.engine.reconcile().unwrap();
        let sources = fixture
            .engine
            .stage_sources(&StageScope {
                orb: None,
                reads: Reach::Everything,
                writes: Reach::Everything,
                hidden: Vec::new(),
                seen: Vec::new(),
                chat: String::new(),
            })
            .unwrap();
        let staged = format!("{sources:?}");
        assert!(staged.contains("Notes/files/a.txt"), "{staged}");
        assert!(!staged.contains("secret.txt"), "{staged}");
    }
}
