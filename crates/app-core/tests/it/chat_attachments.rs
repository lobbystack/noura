//! Files attached to a chat or an Orb: they wait in memory until you
//! send, then the chat's folder holds a copy of each outside one, which
//! only that chat's runs read. And the files a chat offers after `@` and
//! names in its messages.

use std::{path::PathBuf, sync::Arc};

use app_core::{
    AiProviderInput, App, CHAT_MENTION_LIMIT, ChatMention, FileKind, GalleryPreview,
    MAX_ATTACHMENTS, PluginAction,
};
use plugin_host::{AiAttachmentKind, AiRequest, AiRun};
use serde_json::json;
use workspace_format::orb::DEFAULT_ORB_ID;

use crate::support::{
    self, FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, MEETINGS_FILE, Reply, Scripted},
};

const GARDEN: &str = "Notes/Garden.md";

fn png(side: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(side, side)
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

struct Desk {
    app: App,
    provider: String,
    scripted: Arc<Scripted>,
    fixture: Fixture,
}

/// A workspace with an Orb whose frontmatter adds `lines`, and a provider
/// that reads `read`, when it isn't empty, before it answers.
fn desk(lines: &str, read: impl Fn() -> String + Send + Sync + 'static) -> Desk {
    let orb = orbs::orb_file(
        MEETINGS,
        &format!("tools:\n- '*'\nwrites:\n- '*'\n{lines}"),
        "Follow up.\n",
        "2026-11-01T10:00:00Z",
    );
    let fixture = Fixture::new(&[(MEETINGS_FILE, &orb), (GARDEN, b"Beds.\n")]);
    let scripted = Scripted::new(move |request| {
        let path = read();
        let asked = request
            .messages
            .iter()
            .rposition(|line| line.starts_with("user:"))
            .unwrap_or_default();
        let answered = request.messages[asked..]
            .iter()
            .any(|line| line.starts_with("tool: result"));
        if answered || path.is_empty() {
            Reply::Text("Done.".to_owned())
        } else {
            Reply::Call("read".to_owned(), json!({ "path": path }))
        }
    });
    let system = FakeSystem::new();
    system.set_clock("2026-12-20T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    app.set_ai_client(scripted.clone());
    let input: AiProviderInput = ai::provider("Local", "anthropic", "claude-sonnet-5-5", None);
    let provider = app.save_ai_provider(input).unwrap();
    support::settle(&mut app);
    Desk {
        app,
        provider,
        scripted,
        fixture,
    }
}

fn quiet() -> Desk {
    desk("", String::new)
}

impl Desk {
    fn outside(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.fixture.outside().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// Send as the Chat plugin does, in a chat it starts when `chat` is
    /// none.
    fn send(&mut self, chat: Option<&str>, message: &str) -> Result<AiRun, String> {
        let chats = self.app.ai_chats("chat");
        let chat = chat.map_or_else(|| chats.create_chat().unwrap().id, str::to_owned);
        let sent = chats
            .send(AiRequest {
                chat,
                provider: self.provider.clone(),
                message: message.to_owned(),
                tools: Vec::new(),
            })
            .map_err(|error| format!("{error:?}"));
        self.finish(&sent);
        sent
    }

    fn send_to_orb(&mut self, message: &str) -> AiRun {
        let sent = self
            .app
            .ai_chats("orbs")
            .send_to_orb(MEETINGS, message)
            .map_err(|error| format!("{error:?}"));
        self.finish(&sent);
        sent.unwrap()
    }

    fn finish(&mut self, sent: &Result<AiRun, String>) {
        if let Ok(run) = sent {
            let (chats, id) = (self.app.ai_chats("chat"), run.id.clone());
            let other = self.app.ai_chats("orbs");
            // An Orb takes its next message once its record is written.
            ai::wait_until(&mut self.app, "the run ends", |app| {
                let ended = [&chats, &other].into_iter().any(|chats| {
                    chats.read_run(&id).is_ok_and(|run| {
                        !matches!(
                            run.status,
                            plugin_host::AiRunStatus::Streaming
                                | plugin_host::AiRunStatus::WaitingForApproval
                        )
                    })
                });
                let asks = !app.ai_waiting_approvals().is_empty();
                asks || ended
                    && app.orbs().is_ok_and(|orbs| {
                        orbs.iter()
                            .all(|orb| orb.state != app_core::AiOrbState::Working)
                    })
            });
        }
        support::settle(&mut self.app);
    }

    /// The paths in the folder that holds the chats, `/files/` ones only.
    fn attached(&self) -> Vec<String> {
        support::files_recursive(&self.fixture.root)
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| path.starts_with("Chats/") && path.contains("/files/"))
            .collect()
    }

    fn said(&self, chat: &str) -> Vec<String> {
        let read = self.app.workspace_engine().unwrap().read_chat(chat);
        read.map(|read| {
            read.messages
                .into_iter()
                .filter(|message| message.kind == local_core::ChatMessageKind::User)
                .map(|message| message.content.trim().to_owned())
                .collect()
        })
        .unwrap_or_default()
    }
}

#[test]
fn a_sent_message_links_a_copy_of_each_outside_file() {
    let mut desk = quiet();
    let photo = png(8);
    let report = desk.outside("soil report.pdf", b"%PDF-1.4");
    let before = desk.fixture.snapshot();
    let app = &mut desk.app;
    app.attach_file("chat", DEFAULT_ORB_ID, &report).unwrap();
    app.attach_bytes("chat", DEFAULT_ORB_ID, "../shot.png", photo.clone())
        .unwrap();
    let garden = desk.fixture.root.join(GARDEN);
    let linked = app.attach_file("chat", DEFAULT_ORB_ID, &garden).unwrap();
    // Twice is once.
    assert_eq!(
        app.attach_file("chat", DEFAULT_ORB_ID, &garden).unwrap(),
        linked
    );
    // The plugin sees names, kinds and sizes; another plugin sees nothing.
    let chats = app.ai_chats("chat");
    let shown: Vec<_> = chats
        .attachments(DEFAULT_ORB_ID)
        .unwrap()
        .into_iter()
        .map(|file| (file.name, file.kind, file.size))
        .collect();
    assert_eq!(
        shown,
        [
            ("soil report.pdf".to_owned(), AiAttachmentKind::Pdf, 8),
            (
                "shot.png".to_owned(),
                AiAttachmentKind::Image,
                photo.len() as u64
            ),
            ("Garden.md".to_owned(), AiAttachmentKind::Markdown, 6),
        ]
    );
    let orbs = app.ai_chats("orbs");
    assert!(orbs.attachments(DEFAULT_ORB_ID).unwrap().is_empty());
    let picture = app.attachments("chat", DEFAULT_ORB_ID)[1].id.clone();
    let (sender, bytes) = std::sync::mpsc::channel();
    app.read_attachment_picture("chat", &picture, move |bytes| {
        sender.send(bytes).unwrap();
    });
    assert_eq!(bytes.recv().unwrap().as_deref(), Some(&photo[..]));
    // Nothing is written before you send.
    assert_eq!(desk.fixture.snapshot(), before);

    let run = desk.send(None, "Look at these").unwrap();
    let files = desk.attached();
    let folder = files[0].rsplit_once('/').unwrap().0.to_owned();
    assert!(folder.starts_with("Chats/look-at-these--"), "{folder}");
    assert_eq!(
        files,
        [
            format!("{folder}/shot.png"),
            format!("{folder}/soil report.pdf")
        ]
    );
    assert_eq!(desk.fixture.read(&files[0]), photo);
    let chat_file = format!("{}/chat.md", folder.trim_end_matches("/files"));
    assert!(desk.fixture.exists(&chat_file));
    let text = format!(
        "Look at these\n\n![[{folder}/soil report.pdf]] ![[{folder}/shot.png]] ![[{GARDEN}]]"
    );
    assert_eq!(desk.said(&run.chat), std::slice::from_ref(&text));
    let request = &desk.scripted.requests()[0].messages[0];
    assert!(request.contains(" | image image/png "), "{request}");
    assert!(
        request.contains(&format!(
            "[Files the person mentioned in this message: {folder}/soil report.pdf, {GARDEN}]"
        )),
        "{request}"
    );
    assert!(desk.app.attachments("chat", &run.chat).is_empty());

    // What the page draws of it.
    let drawn = desk.app.message_files(&text);
    assert_eq!(drawn.len(), 3);
    assert!(drawn.iter().all(|file| file.attached));
    assert_eq!(drawn[1].name, "shot.png");
    assert_eq!(drawn[1].kind, FileKind::Image);
    assert_eq!(
        &text[drawn[1].range.clone()],
        format!("![[{folder}/shot.png]]")
    );
    let shot = drawn[1].clone();
    ai::wait_until(&mut desk.app, "the picture is ready", |app| {
        matches!(
            app.chat_file_preview(&shot),
            GalleryPreview::ImageBytes { .. } | GalleryPreview::Picture { .. }
        )
    });
    let gone = desk.app.message_files("![[Chats/x/files/gone.png]]");
    assert_eq!((gone[0].name.as_str(), &gone[0].path), ("gone.png", &None));

    // The next message of the chat reuses the copy it has.
    desk.app.attach_file("chat", &run.chat, &report).unwrap();
    desk.send(Some(&run.chat), "").unwrap();
    assert_eq!(desk.attached().len(), 2);
    assert_eq!(
        desk.said(&run.chat)[1],
        format!("![[{folder}/soil report.pdf]]")
    );
}

#[test]
fn a_message_of_files_alone_names_its_chat_and_an_empty_one_is_refused() {
    let mut desk = quiet();
    let path = desk.outside("Soil [draft].txt", b"Clay.\n");
    assert!(desk.send(None, "  ").is_err());
    desk.app.attach_file("chat", DEFAULT_ORB_ID, &path).unwrap();
    let run = desk.send(None, "").unwrap();
    let files = desk.attached();
    assert_eq!(files.len(), 1);
    assert!(files[0].ends_with("/files/Soil (draft).txt"), "{files:?}");
    let folder = files[0].rsplit_once("/files/").unwrap().0;
    // The chat and its files share the folder its title names.
    assert_eq!(
        desk.app
            .workspace_engine()
            .unwrap()
            .chat_folder(&run.chat)
            .unwrap(),
        folder
    );
}

#[test]
fn a_file_removed_before_sending_leaves_nothing() {
    let mut desk = quiet();
    let path = desk.outside("a.txt", b"a");
    let before = desk.fixture.snapshot();
    let id = desk
        .app
        .attach_file("chat", DEFAULT_ORB_ID, &path)
        .unwrap()
        .id;
    desk.app.remove_attachment("chat", &id);
    assert!(desk.app.attachments("chat", DEFAULT_ORB_ID).is_empty());
    assert_eq!(desk.fixture.snapshot(), before);
    assert!(path.exists());
    let code = |result: Result<_, app_core::AppError>| {
        result
            .map(|_: app_core::ChatAttachment| ())
            .unwrap_err()
            .code
    };
    let folder = desk.fixture.outside();
    let app = &mut desk.app;
    assert_eq!(
        code(app.attach_file("chat", DEFAULT_ORB_ID, &folder)),
        "chat_file_not_a_file"
    );
    assert_eq!(
        code(app.attach_file("chat", DEFAULT_ORB_ID, &folder.join("gone"))),
        "chat_file_missing"
    );
    for at in 0..MAX_ATTACHMENTS {
        app.attach_bytes("chat", DEFAULT_ORB_ID, "a.txt", vec![at as u8])
            .unwrap();
    }
    assert_eq!(
        code(app.attach_bytes("chat", DEFAULT_ORB_ID, "a.txt", vec![99])),
        "too_many_attachments"
    );
}

#[test]
fn a_message_that_does_not_go_out_keeps_its_files_and_leaves_no_copy() {
    let mut desk = quiet();
    let kept = desk.outside("kept.txt", b"kept");
    let gone = desk.outside("gone.txt", b"gone");
    for path in [&kept, &gone] {
        desk.app.attach_file("chat", DEFAULT_ORB_ID, path).unwrap();
    }
    // One of them left before you sent.
    std::fs::remove_file(&gone).unwrap();
    let error = desk.send(None, "Read these").unwrap_err();
    assert!(
        error.contains("“gone.txt” is no longer where it was"),
        "{error}"
    );
    // Chat shows it in your language, the file's name as it is.
    let shown = error
        .trim_start_matches("Failed(\"")
        .trim_end_matches("\")");
    let french = app_core::i18n::Lang::Fr.message(shown);
    assert_eq!(
        french,
        "« gone.txt » n'est plus au même endroit. Retirez-le ou joignez-le à nouveau."
    );
    assert_eq!(desk.app.attachments("chat", DEFAULT_ORB_ID).len(), 2);
    assert!(!desk.fixture.exists("Chats"));

    // It's back, but the provider went.
    std::fs::write(&gone, b"gone").unwrap();
    let provider = std::mem::replace(&mut desk.provider, "nobody".to_owned());
    desk.send(None, "Read these").unwrap_err();
    assert_eq!(desk.attached(), Vec::<String>::new());
    assert_eq!(desk.app.attachments("chat", DEFAULT_ORB_ID).len(), 2);

    desk.provider = provider;
    let run = desk.send(None, "Read these").unwrap();
    assert_eq!(desk.attached().len(), 2);

    // The same message again fails: the one before it doesn't count as it,
    // and its files stay.
    for path in [&kept, &gone] {
        desk.app.attach_file("chat", &run.chat, path).unwrap();
    }
    desk.provider = "nobody".to_owned();
    desk.send(Some(&run.chat), "Read these").unwrap_err();
    assert_eq!(desk.app.attachments("chat", &run.chat).len(), 2);
    assert_eq!(desk.attached().len(), 2);
}

#[cfg(unix)]
#[test]
fn a_copy_that_fails_takes_the_others_back() {
    use std::os::unix::fs::PermissionsExt;
    let mut desk = quiet();
    let run = desk.send(None, "Hello").unwrap();
    let engine = desk.app.workspace_engine().unwrap();
    let folder = engine.chat_folder(&run.chat).unwrap();
    let one = desk.outside("one.txt", b"one");
    let two = desk.outside("two.txt", b"two");
    for path in [&one, &two] {
        desk.app.attach_file("chat", &run.chat, path).unwrap();
    }
    // One can't be read.
    std::fs::set_permissions(&two, std::fs::Permissions::from_mode(0o000)).unwrap();
    let error = desk.send(Some(&run.chat), "Read these").unwrap_err();
    assert!(error.contains("“two.txt” can't be read"), "{error}");
    assert!(!desk.fixture.exists(&format!("{folder}/files")));
    assert_eq!(desk.said(&run.chat), ["Hello"]);
    assert_eq!(desk.app.attachments("chat", &run.chat).len(), 2);
    std::fs::set_permissions(&two, std::fs::Permissions::from_mode(0o600)).unwrap();
    // The first copies, and the workspace hides files like the third.
    let hidden = desk.outside("three.log", b"three");
    let hidden = desk.app.attach_file("chat", &run.chat, &hidden).unwrap();
    desk.app.open_ignored_files();
    assert!(desk.app.add_ignored("*.log"));
    let error = desk.send(Some(&run.chat), "Read these").unwrap_err();
    assert!(error.contains("files like “three.log”"), "{error}");
    assert!(!desk.fixture.exists(&format!("{folder}/files")));
    desk.app.remove_attachment("chat", &hidden.id);
    // The chat's folder takes no new file.
    let locked = desk.fixture.root.join(&folder);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
    let failed = desk.send(Some(&run.chat), "Read these");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    failed.unwrap_err();
    assert_eq!(desk.said(&run.chat), ["Hello"]);
    assert_eq!(desk.app.attachments("chat", &run.chat).len(), 2);
}

/// An Orb reads the file attached to its own thread, however narrow its
/// reads, and never one attached to another chat, however wide.
#[test]
fn an_orb_reads_its_own_files_and_no_other_chats() {
    for lines in ["", "reads:\n- '[[Garden]]'\n"] {
        let wanted = Arc::new(std::sync::Mutex::new(String::new()));
        let reading = wanted.clone();
        let mut desk = desk(lines, move || reading.lock().unwrap().clone());
        let secret = desk.outside("secret.txt", b"The code is 4711.\n");
        desk.app
            .attach_file("chat", DEFAULT_ORB_ID, &secret)
            .unwrap();
        desk.send(None, "Keep this").unwrap();
        let theirs = desk.attached().remove(0);

        for path in [
            theirs.clone(),
            theirs.replace("/files/", "/FILES/"),
            theirs.replace("Chats/", "chats/"),
            theirs.replace("Chats/", "Chats//"),
            theirs.replace("/files/", "/./files/"),
            theirs.replace("/files/", "/files/./"),
            theirs.replace("/files/", "//files/"),
        ] {
            *wanted.lock().unwrap() = path.clone();
            desk.send_to_orb(&format!("Read ![[{theirs}]]"));
            let requests = desk.scripted.orb_requests();
            let request = requests.last().unwrap();
            assert!(
                !request.messages.iter().any(|line| line.contains("4711")),
                "{path}: {request:?}"
            );
            assert!(
                !request
                    .messages
                    .iter()
                    .any(|line| line.contains("Files the person mentioned")),
                "{request:?}"
            );
            // It's refused, not put to you.
            let asks = desk.app.ai_waiting_approvals();
            assert!(asks.is_empty(), "{path}");
        }

        // A path that climbs asks an Orb with narrow reads, as any other
        // does, and allowing it still reads nothing.
        *wanted.lock().unwrap() = theirs.replace("Chats/", "Notes/../Chats/");
        let climbing = desk
            .app
            .ai_chats("orbs")
            .send_to_orb(MEETINGS, "Read it")
            .map_err(|error| format!("{error:?}"));
        if !lines.is_empty() {
            let ask = ai::tool_prompt(&mut desk.app);
            desk.app.answer_ai_tool(&ask, true);
        }
        desk.finish(&climbing);
        let requests = desk.scripted.orb_requests();
        let request = requests.last().unwrap();
        assert!(!request.messages.iter().any(|line| line.contains("4711")));

        // The same file attached to its thread.
        let own = desk.outside("plan.txt", b"Dig on Monday.\n");
        desk.app.attach_file("orbs", MEETINGS, &own).unwrap();
        let mine = |desk: &Desk| {
            desk.attached()
                .into_iter()
                .find(|path| path.ends_with("/plan.txt"))
        };
        // Sent once, to know the path the copy gets.
        wanted.lock().unwrap().clear();
        desk.send_to_orb("Keep the plan");
        let own = mine(&desk).unwrap();
        *wanted.lock().unwrap() = own.clone();
        desk.send_to_orb("Now read it");
        let requests = desk.scripted.orb_requests();
        let request = requests.last().unwrap();
        assert!(
            request
                .messages
                .iter()
                .any(|line| line.contains("Dig on Monday.")),
            "{request:?}"
        );
        assert!(desk.app.ai_waiting_approvals().is_empty());
        // What it says came from outside.
        let tainted = orbs::run_files(&desk.fixture.root)
            .into_iter()
            .filter(|(_, record)| record.contains("untrusted:") && record.contains(&own))
            .count();
        assert!(tainted >= 1);

        // Another plain chat can't read it either.
        desk.send(None, &format!("Read ![[{own}]]")).unwrap();
        let last = desk.scripted.requests().pop().unwrap();
        assert!(!last.messages.iter().any(|line| line.contains("Monday")));
    }
}

#[test]
fn another_chats_file_is_copied_for_this_one() {
    let mut desk = quiet();
    let path = desk.outside("a.txt", b"a");
    desk.app.attach_file("chat", DEFAULT_ORB_ID, &path).unwrap();
    desk.send(None, "One").unwrap();
    let first = desk.fixture.root.join(desk.attached().remove(0));
    desk.app
        .attach_file("chat", DEFAULT_ORB_ID, &first)
        .unwrap();
    let run = desk.send(None, "Two").unwrap();
    assert_eq!(desk.attached().len(), 2);
    let said = desk.said(&run.chat).remove(0);
    assert!(said.contains("![[Chats/two--"), "{said}");
}

#[test]
fn a_run_you_start_takes_its_files_to_a_new_chat_or_the_orbs_thread() {
    let mut desk = quiet();
    let path = desk.outside("a.txt", b"a");
    let place = desk.app.ai_chats("orbs").home().unwrap().places[0]
        .id
        .clone();
    for (orb, folder) in [
        (DEFAULT_ORB_ID, "Chats/go--"),
        (MEETINGS, "Chats/meetings--"),
    ] {
        desk.app.attach_file("orbs", orb, &path).unwrap();
        let started = desk
            .app
            .ai_chats("orbs")
            .start_run(orb, "Go", &place)
            .map_err(|error| format!("{error:?}"));
        desk.finish(&started);
        let chat = started.unwrap().chat;
        let said = desk.said(&chat).remove(0);
        assert!(said.starts_with(&format!("Go\n\n![[{folder}")), "{said}");
        ai::wait_until(&mut desk.app, "the copy is listed", |app| {
            app.message_files(&said)[0].path.is_some()
        });
        assert!(desk.app.attachments("orbs", orb).is_empty());
    }
    assert_eq!(desk.attached().len(), 2);
}

#[test]
fn a_composer_attaches_where_its_plugin_says() {
    let desk = quiet();
    assert_eq!(desk.app.composer_attaches_to("chat", "composer"), None);
    let chats = desk.app.ai_chats("chat");
    chats.attach_to("composer", DEFAULT_ORB_ID).unwrap();
    assert_eq!(
        desk.app.composer_attaches_to("chat", "composer").as_deref(),
        Some(DEFAULT_ORB_ID)
    );
    assert_eq!(desk.app.composer_attaches_to("orbs", "composer"), None);
}

/// The files `@` and `typed` offer in a message to `to`.
fn offered(app: &App, to: &str, typed: &str) -> Vec<ChatMention> {
    let (sender, found) = std::sync::mpsc::channel();
    app.find_chat_mentions(to, typed, || {}, move |files| sender.send(files).unwrap());
    found.recv().unwrap()
}

#[test]
fn mentions_offer_ranked_files_with_their_types_and_no_chats() {
    let mut desk = quiet();
    let root = &desk.fixture.root;
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "Tasks/Garden beds.md",
        "---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8a\ntype: task\n---\n",
    );
    write(
        "Notes/Soil.md",
        "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8b\ntype: note\naliases: [Gardening dirt]\n---\n",
    );
    write("Photos/garden.png", "x");
    write("Old/Garden.md", "Beds.\n");
    let path = desk.outside("garden plan.txt", b"a");
    desk.app.attach_file("chat", DEFAULT_ORB_ID, &path).unwrap();
    desk.send(None, "Garden").unwrap();
    // Aliases come from a read on another thread.
    offered(&desk.app, DEFAULT_ORB_ID, "garden");
    ai::wait_until(&mut desk.app, "the aliases are read", |app| {
        offered(app, DEFAULT_ORB_ID, "dirt").len() == 1
    });
    let found: Vec<_> = offered(&desk.app, DEFAULT_ORB_ID, "garden")
        .into_iter()
        .map(|file| (file.title, file.folder, file.object_type, file.link))
        .collect();
    let row = |title: &str, folder: &str, kind: Option<&str>, link: &str| {
        (
            title.to_owned(),
            folder.to_owned(),
            kind.map(str::to_owned),
            link.to_owned(),
        )
    };
    assert_eq!(
        found,
        [
            row("Garden", "Notes", None, "[[Notes/Garden]]"),
            row("Garden", "Old", None, "[[Old/Garden]]"),
            row("garden.png", "Photos", None, "[[garden.png]]"),
            row("Garden beds", "Tasks", Some("task"), "[[Garden beds]]"),
            row("Gardening dirt", "Notes", Some("note"), "[[Soil]]"),
        ]
    );
    // Every link leads to its file from a message.
    for file in offered(&desk.app, DEFAULT_ORB_ID, "garden") {
        assert_eq!(
            desk.app.message_files(&file.link)[0].path,
            Some(file.path),
            "{}",
            file.link
        );
    }
    let recent = offered(&desk.app, DEFAULT_ORB_ID, "");
    assert!(!recent.is_empty() && recent.len() <= CHAT_MENTION_LIMIT);
    assert!(recent.iter().all(|file| !file.path.starts_with("Chats/")));
}

/// An Orb with narrow reads isn't offered what it may not read, in its own
/// thread or before it starts one.
#[test]
fn mentions_leave_out_what_an_orb_may_not_read() {
    let mut desk = desk("reads:\n- '[[Garden]]'\n", String::new);
    std::fs::write(desk.fixture.root.join("Notes/Gardens.md"), "Many.\n").unwrap();
    ai::wait_until(&mut desk.app, "the note is listed", |app| {
        offered(app, DEFAULT_ORB_ID, "gardens").len() == 1
    });
    let paths = |desk: &Desk, to: &str, typed: &str| {
        let mut paths: Vec<_> = offered(&desk.app, to, typed)
            .into_iter()
            .map(|file| file.path)
            .collect();
        paths.sort();
        paths
    };
    let every = [GARDEN, "Notes/Gardens.md"];
    assert_eq!(paths(&desk, DEFAULT_ORB_ID, "garden"), every);
    assert_eq!(paths(&desk, MEETINGS, "garden"), [GARDEN]);
    assert!(!paths(&desk, MEETINGS, "").contains(&every[1].to_owned()));
    let run = desk.send_to_orb("Hello");
    assert_eq!(paths(&desk, &run.chat, "garden"), [GARDEN]);
}

/// How long `@` takes to search a workspace of 10,000 notes, each with an
/// alias. Run it in release:
///
/// ```text
/// cargo test --release -p app-core --test it mention_search_times -- --ignored --nocapture
/// ```
#[test]
#[ignore = "prints times, which only a release build makes worth reading"]
fn mention_search_times() {
    let fixture = Fixture::new(&[]);
    for at in 0..10_000 {
        let folder = fixture.root.join(format!("Area {}", at % 100));
        std::fs::create_dir_all(&folder).unwrap();
        let text = format!("---\naliases: [Plot {at}]\n---\nBeds.\n");
        std::fs::write(folder.join(format!("Garden note {at}.md")), text).unwrap();
    }
    let mut app = fixture.app();
    offered(&app, DEFAULT_ORB_ID, "plot");
    ai::wait_until(&mut app, "the aliases are read", |app| {
        !offered(app, DEFAULT_ORB_ID, "plot 9999").is_empty()
    });
    for typed in ["", "g", "garden", "note 9999", "area 7", "plot 12", "zzz"] {
        let mut times: Vec<_> = (0..20)
            .map(|_| {
                let started = std::time::Instant::now();
                let found = offered(&app, DEFAULT_ORB_ID, typed);
                assert!(found.len() <= CHAT_MENTION_LIMIT);
                started.elapsed()
            })
            .collect();
        times.sort();
        println!("{typed:?}: median {:?}, slowest {:?}", times[10], times[19]);
    }
}
