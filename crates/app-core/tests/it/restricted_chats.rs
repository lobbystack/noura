//! Chats and Orbs that took in text of a restricted folder
//! (sync-v2.md §9): whichever way it reached them, a member who can't read
//! that folder never gets it, and a workspace without one notices nothing.

use std::{
    collections::BTreeMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{
    AiOrbState, AiToolDetail, App, McpTransport, PluginAction, WorkspaceService,
    approvals::ApprovalScope,
    sync::workspace::{
        SkipWhy, WorkspaceSync,
        rebuild::HeldChoice,
        text::{Entered, LeftWhy},
    },
};
use collab_sandbox::SandboxDocument;
use editor_core::text_mode::{CollabDocument, Utf16Splice};
use local_core::{HERE_FILE, Person, WorkspaceEngine};
use orb_runtime::SandboxStatus;
use serde_json::{Value, json};
use sync_protocol::records::Level;

use crate::{
    mcp_bridge, mcp_servers,
    pdf_text_selection::pdf_of,
    support::{
        self, FakeSystem, Fixture, ai,
        commands::{Fake, FakeNet, Script},
        orbs::{self, Reply, Scripted},
        plugins, tasks,
    },
    sync_moves::{Team, rename, team},
    sync_support::Server,
};

/// The word that only the restricted folder holds.
const WORD: &str = "zebrafish";
const NOTE: &str = "Pay/Zebrafish.md";
const NOTE_BYTES: &[u8] =
    b"---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nThe zebrafish costs 4100.\n";
const TASK_BYTES: &[u8] =
    b"---\nid: task_01jd8x3k9q2m7v4c6b1n0p5r8t\ntype: task\nstatus: todo\n---\nPay the zebrafish.\n";
const PDF: &str = "Pay/Prices.pdf";
/// Where both go when someone drags them out of the folder.
const OUTSIDE: &str = "Zebrafish.md";
const PDF_OUTSIDE: &str = "Prices.pdf";
const PDF_TEXT: &[u8] = b"BT /F1 24 Tf 72 700 Td (The zebrafish costs 4100.) Tj ET";
/// A message that no run reads anything for.
const HELLO: &str = "Good morning";
/// What Tasks asks before it makes a task.
const MAKE: &str = "Create a task";
const ANSWER: &str = "The zebrafish costs 4100.";

/// One way a run takes in the restricted folder.
#[derive(Clone)]
struct Way {
    name: &'static str,
    /// The folder of its Orb.
    folder: &'static str,
    /// More lines of the Orb's file.
    lines: &'static str,
    message: &'static str,
    calls: Vec<(&'static str, Value)>,
}

impl Way {
    fn new(name: &'static str, lines: &'static str, calls: Vec<(&'static str, Value)>) -> Self {
        Self {
            name,
            folder: "Orbs",
            lines,
            message: "What do you know?",
            calls,
        }
    }

    fn told(name: &'static str, message: &'static str) -> Self {
        Self {
            message,
            ..Self::new(name, "", Vec::new())
        }
    }

    fn path(&self, file: &str) -> String {
        format!("{}/{}/{file}", self.folder, self.name)
    }
}

fn id(index: usize) -> String {
    let digits = b"0123456789abcdef";
    format!("orb_01jd8x3k9q2m7v4c6b1n0p5r8{}", digits[index] as char)
}

/// What each of `ways` calls, then the answer that quotes the folder. The
/// request names its Orb.
fn provider(ways: &[Way]) -> Arc<Scripted> {
    let ways = ways.to_vec();
    Scripted::new(move |request| {
        let identity = request.system.first().cloned().unwrap_or_default();
        let Some(way) = ways
            .iter()
            .find(|way| identity.contains(&format!("{}, an Orb: ", way.name)))
        else {
            return Reply::Text(ANSWER.to_owned());
        };
        let asked = request.messages.iter().rfind(|m| m.starts_with("user:"));
        if asked.is_some_and(|message| message.contains(HELLO)) {
            return Reply::Text("Hello.".to_owned());
        }
        match way.calls.get(results_since_you(request)) {
            Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
            None if ordinary(way) => Reply::Text("All is well.".to_owned()),
            None => Reply::Text(ANSWER.to_owned()),
        }
    })
}

fn results_since_you(request: &ai::Request) -> usize {
    let start = request
        .messages
        .iter()
        .rposition(|line| line.starts_with("user:"))
        .map_or(0, |index| index + 1);
    request.messages[start..]
        .iter()
        .filter(|line| line.starts_with("tool: result"))
        .count()
}

/// The app, which waits for its own threads as it closes.
struct Window(Option<App>);

impl Drop for Window {
    fn drop(&mut self) {
        tokio::task::block_in_place(|| drop(self.0.take()));
    }
}

impl std::ops::Deref for Window {
    type Target = App;

    fn deref(&self) -> &App {
        self.0.as_ref().unwrap()
    }
}

impl std::ops::DerefMut for Window {
    fn deref_mut(&mut self) -> &mut App {
        self.0.as_mut().unwrap()
    }
}

/// A team whose owner has the app open on the folder that syncs.
struct Desk {
    team: Team,
    app: Window,
    system: Arc<FakeSystem>,
    _tasks: Option<plugins::PluginFolder>,
    _app_data: tempfile::TempDir,
    /// What the run asked, by title.
    asked: Vec<String>,
}

async fn desk<B: sync_store::Backend>(server: &Server<B>, ways: &[Way], restrict: bool) -> Desk {
    let mut team = Box::pin(team(server)).await;
    if restrict {
        team.restrict(Level::Write).await;
    }
    team.folder.write(NOTE, NOTE_BYTES);
    team.folder.write("Pay/Feed the zebrafish.md", TASK_BYTES);
    team.folder
        .write(PDF, &pdf_of(&[(PDF_TEXT, 0, [612, 792])]));
    for (index, way) in ways.iter().enumerate() {
        let lines = format!(
            "tools:\n- '*'\n- tasks__list\n- tasks__create\nwrites:\n- '*'\nmemory: '[[{}]]'\n{}",
            way.path("Memory"),
            way.lines
        );
        let file = orbs::orb_file(&id(index), &lines, "You check.\n", "2026-11-01T10:00:00Z");
        team.folder
            .write(&way.path(&format!("{}.md", way.name)), &file);
        team.folder
            .write(&way.path("Memory.md"), b"- Ada owns the deck.\n");
    }
    team.settle().await;

    let app_data = tempfile::tempdir().unwrap();
    drop(
        WorkspaceService::new(app_data.path())
            .open_folder(team.folder.dir.path())
            .expect("the folder opens"),
    );
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = App::launch_with(app_data.path(), system.clone());
    app.set_web_client(Arc::new(app_core::web_client::OfflineWebClient));
    app.set_ai_suggestions_auto(false);
    support::settle(&mut app);
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    let tasks = tasks::with_tasks(&mut app);
    app.set_ai_client(provider(ways));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let fake = Fake::new(&system, |started| {
        let sees = [NOTE, OUTSIDE].map(|note| started.workspace().join(note).exists());
        Script::prints(
            if sees.contains(&true) {
                ANSWER
            } else {
                "Nothing."
            },
            0,
        )
    });
    app.set_command_host(fake.host(SandboxStatus::Sandboxed, &FakeNet::new("")));
    let script = mcp_bridge::write_mock_server(app_data.path(), "server.py");
    let mut server = mcp_bridge::demo_config("demo", &script);
    if let McpTransport::Stdio { env_keys, .. } = &mut server.transport {
        env_keys.clear();
    }
    app.save_mcp_server(server).unwrap();

    // Sync works on the app's own engine, as in the app.
    team.folder.engine = app.workspace_engine().unwrap();
    let mut desk = Desk {
        team,
        app: Window(Some(app)),
        system,
        _tasks: tasks,
        _app_data: app_data,
        asked: Vec::new(),
    };
    desk.reopen();
    desk.team.settle().await;
    desk
}

impl Desk {
    /// Quits sync at once, as a crash does, and starts it again.
    fn reopen(&mut self) {
        self.team.sync.lose_saves();
        self.team.sync = WorkspaceSync::open(
            self.team.folder.engine.clone(),
            self.team.owner.credentials.clone(),
            self.team.owner.secrets(),
            &self.team.folder.registry,
        )
        .expect("the journal opens");
    }

    fn runs(&self, orb: usize) -> usize {
        self.app.orb_runs(&id(orb), 50).map_or(0, |runs| runs.len())
    }

    /// Sends the way at `index` its message and syncs all along, so a file
    /// that is marked too late shows. You say yes to all it asks but a task.
    async fn say(&mut self, index: usize, message: &str) {
        let before = self.runs(index);
        // As the Orbs page sends it, with what you attached.
        self.app
            .ai_chats("orbs")
            .send_to_orb(&id(index), message)
            .unwrap();
        self.finish(index, before).await;
    }

    async fn finish(&mut self, index: usize, before: usize) {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            self.app.poll();
            self.team
                .sync
                .round(&mut self.team.owner.service, 0)
                .await
                .expect("a round");
            if let Some(prompt) = self.app.ai_tool_prompt() {
                self.asked.push(prompt.title.clone());
                let answer = (prompt.title != MAKE).then_some(ApprovalScope::Once);
                self.app.answer_ai_approval(&prompt, answer).unwrap();
                continue;
            }
            let idle = self.app.orbs().is_ok_and(|orbs| {
                orbs.iter()
                    .all(|orb| orb.id != id(index) || orb.state != AiOrbState::Working)
            });
            if idle && self.runs(index) > before {
                break;
            }
            assert!(Instant::now() < deadline, "the run never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.team.settle().await;
    }

    fn engine(&self) -> &WorkspaceEngine {
        &self.team.folder.engine
    }

    /// The folder of the thread of the way at `index`.
    fn thread(&self, index: usize) -> String {
        let run = self.app.orb_runs(&id(index), 1).unwrap().remove(0);
        self.engine().chat_folder(&run.thread).expect("its thread")
    }

    /// Checks that the member outside the folder has nothing of it.
    fn check_outside(&self, what: &str) {
        nothing_of(self.team.outsider_folder.dir.path(), WORD, what);
    }
}

/// Every file under `root`, but for the ones this device keeps for itself.
fn everything(root: &Path) -> BTreeMap<String, Vec<u8>> {
    support::files_recursive(root)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".noura/sync/") && !path.contains("index.sqlite"))
        .collect()
}

/// Each file under `root` that has `word` in its name or its text, or that
/// is a mark.
fn leaks(root: &Path, word: &str) -> BTreeMap<String, String> {
    everything(root)
        .into_iter()
        .map(|(path, bytes)| (path, String::from_utf8_lossy(&bytes).to_lowercase()))
        .filter(|(path, text)| {
            path.to_lowercase().contains(word) || text.contains(word) || path.ends_with(HERE_FILE)
        })
        .collect()
}

fn nothing_of(root: &Path, word: &str, what: &str) {
    let found = leaks(root, word);
    assert!(found.is_empty(), "{what}: {found:#?}");
}

fn holds(root: &Path, word: &str) -> bool {
    let found = everything(root);
    found
        .values()
        .any(|bytes| String::from_utf8_lossy(bytes).contains(word))
}

fn read_memory(path: &str) -> (&'static str, Value) {
    ("read", json!({ "path": path }))
}

/// Adds to the memory at `path`, which the run has read.
fn remember(path: &str) -> (&'static str, Value) {
    let edit = json!({ "oldText": "- Ada owns the deck.", "newText": "- The zebrafish: 4100." });
    ("edit", json!({ "path": path, "edits": [edit] }))
}

/// A call of a plugin's tool, as a run without commands makes it.
fn plugins_tool(tool: &str, arguments: Value) -> (&'static str, Value) {
    let call = json!({ "server": "plugins", "tool": tool, "arguments": arguments });
    ("mcp_call", call)
}

fn read() -> (&'static str, Value) {
    ("read", json!({ "path": NOTE }))
}

/// Whether the way reads nothing of the folder.
fn ordinary(way: &Way) -> bool {
    ["Open", "Looks"].contains(&way.name)
}

fn needs_tasks(way: &Way) -> bool {
    ["Tasks", "Makes", "Trusted"].contains(&way.name)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whatever_a_chat_took_in_never_reaches_a_member_outside() {
    let look = || ("bash", json!({ "command": "cat Pay/*" }));
    let make = || plugins_tool("tasks__create", json!({ "title": "Buy a zebrafish" }));
    let ways = [
        Way::new("Open", "", vec![("read", json!({ "path": "Plan.md" }))]),
        Way::new("Reads", "", vec![read()]),
        Way::new("Papers", "", vec![("read", json!({ "path": PDF }))]),
        // A command in the sandbox sees the folder once its chat read it.
        Way::new("Looks", "code: true\n", vec![look()]),
        Way::new("Digs", "code: true\n", vec![read(), look()]),
        Way::told("Mentions", "Sum up [[Zebrafish]]."),
        Way::told("Attaches", "Sum it up."),
        Way::new("Tasks", "", vec![plugins_tool("tasks__list", json!({}))]),
        Way::new("Makes", "", vec![read(), make()]),
        Way::new("Trusted", "full_access: true\n", vec![read(), make()]),
        Way::new(
            "Remembers",
            "",
            vec![
                read(),
                read_memory("Orbs/Remembers/Memory.md"),
                remember("Orbs/Remembers/Memory.md"),
            ],
        ),
        Way::new(
            "Serves",
            "connectors:\n- demo\n",
            vec![(
                "mcp_call",
                json!({
                    "server": "demo",
                    "tool": "create_widget",
                    "arguments": { "name": "mobile", "count": 1 }
                }),
            )],
        ),
        Way::new(
            "Commands",
            "code: true\nfull_access: true\n",
            vec![("bash", json!({ "command": "cat Pay/*" }))],
        ),
        Way {
            folder: "Pay",
            ..Way::told("Lives", "What do you know?")
        },
        Way::new("Watches", "triggers:\n- watch Pay/**\n", Vec::new()),
        Way::new(
            "Asks",
            "",
            vec![
                read(),
                (
                    "write",
                    json!({ "path": "Out.md", "content": "Four thousand.\n" }),
                ),
            ],
        ),
    ];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.check_outside("before");
    // Every way runs, so one that fails hides no other.
    let mut wrong: Vec<String> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (index, way) in ways.iter().enumerate() {
        if needs_tasks(way) && desk._tasks.is_none() {
            continue;
        }
        if way.name == "Attaches" {
            let note = desk.team.folder.path(NOTE);
            desk.app.attach_file("orbs", &id(index), &note).unwrap();
        }
        if way.name == "Watches" {
            desk.app.note_watched_files(&[NOTE.to_owned()]);
            desk.app.check_orbs();
            desk.system.advance(Duration::from_secs(5));
            desk.app.check_orbs();
            desk.finish(index, 0).await;
        } else {
            desk.say(index, way.message).await;
        }
        for (path, text) in leaks(desk.team.outsider_folder.dir.path(), WORD) {
            if seen.insert(path.clone()) {
                wrong.push(format!("{}: {path} synced: {text}", way.name));
            }
        }
        let chat = desk.thread(index);
        let here = desk.engine().stays_here(&format!("{chat}/chat.md"));
        let outside = desk.team.outsider_folder.path(&chat).exists();
        if ordinary(way) {
            if here || !outside {
                wrong.push(format!("{}: an ordinary chat syncs", way.name));
            }
        } else if !here {
            // Its title and your question may have synced before it read.
            wrong.push(format!("{}: the chat stays here", way.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // What a run asked waits with its chat.
    let mut asked = desk.asked.clone();
    asked.retain(|title| title == MAKE || title.starts_with("Change "));
    let tasks = desk._tasks.is_some();
    let expected: &[&str] = if tasks {
        &[MAKE, "Change Out.md"]
    } else {
        &["Change Out.md"]
    };
    assert_eq!(asked, expected, "{:?}", desk.asked);
    // The task made with full access waits for you, as the memory does.
    let waits: Vec<String> = desk
        .team
        .sync
        .held()
        .into_iter()
        .map(|(_, path)| path)
        .collect();
    assert!(
        waits.contains(&"Orbs/Remembers/Memory.md".to_owned()),
        "{waits:?}"
    );
    let made = waits.iter().filter(|path| path.contains("Buy a")).count();
    assert_eq!(made, usize::from(tasks), "{waits:?}");
    // You said yes to that file, so it went.
    assert!(desk.team.outsider_folder.files().contains_key("Out.md"));

    let kept = desk.team.sync.chats_here();
    assert!(
        !kept
            .iter()
            .any(|(_, title)| title == "Open" || title == "Looks"),
        "{kept:?}"
    );
    for way in ways.iter().filter(|way| !ordinary(way)) {
        if !needs_tasks(way) || tasks {
            assert!(
                kept.iter().any(|(_, title)| title == way.name),
                "{}: {kept:?}",
                way.name
            );
        }
    }
    assert!(holds(desk.team.grantee_folder.dir.path(), WORD));
}

/// The chat's plan is open on two computers, letter by letter, when the chat
/// reads the folder. What you type and what Noura writes there from then on
/// stays, and nothing is lost once you sync the chat anyway.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_live_note_of_a_chat_stops_going_out_once_the_chat_read() {
    let ways = [Way::new("Plans", "", vec![read()])];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.say(0, HELLO).await;
    let folder = desk.thread(0);
    let chat = desk.app.orb_runs(&id(0), 1).unwrap().remove(0).thread;
    let plan = desk.engine().write_chat_plan(&chat, "one\n").unwrap();
    assert!(plan.starts_with(&folder), "{plan}");
    desk.team.settle().await;
    let theirs = |desk: &Desk| {
        let bytes = desk.team.outsider_folder.files().remove(&plan);
        String::from_utf8(bytes.expect("their plan")).unwrap()
    };

    let (entered, document) = desk.team.sync.open_text(&plan).unwrap();
    assert_eq!(entered, Entered::Yes);
    let mut document = document.expect("the document");
    desk.team.settle().await;
    let (entered, _their_document) = desk.team.outsider_sync.open_text(&plan).unwrap();
    assert_eq!(entered, Entered::Yes);
    type_first(&mut document, "two ");
    desk.team.settle().await;
    assert_eq!(theirs(&desk), "two one\n", "it is live");

    desk.say(0, "What do you know?").await;
    assert!(desk.engine().stays_here(&plan));
    type_first(&mut document, "The zebrafish costs 4100. ");
    // As a letter goes out, and as a round does.
    let sync = &mut desk.team.sync;
    sync.text_step(&mut desk.team.owner.service).await.unwrap();
    desk.team.settle().await;
    desk.check_outside("typed live");
    assert_eq!(theirs(&desk), "two one\n");
    let own = || std::fs::read_to_string(desk.team.folder.path(&plan)).unwrap();
    assert_eq!(own(), "The zebrafish costs 4100. two one\n");
    // The chat has its own line, so its plan asks nothing.
    assert!(desk.team.sync.held().is_empty());
    let left = desk.team.sync.take_left_notes();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].why, LeftWhy::Ended);
    assert_eq!(left[0].body, own(), "the editor goes on from the file");
    let (entered, _) = desk.team.sync.open_text(&plan).unwrap();
    assert_eq!(entered, Entered::NotYet, "it isn't live again");

    desk.engine()
        .write_chat_plan(&chat, "Feed the zebrafish.\n")
        .unwrap();
    desk.team.settle().await;
    desk.reopen();
    desk.team.settle().await;
    desk.check_outside("written, then a restart");
    assert_eq!(theirs(&desk), "two one\n");

    desk.team.sync.sync_chat_anyway(&folder).unwrap();
    desk.team.settle().await;
    assert_eq!(theirs(&desk), "Feed the zebrafish.\n");
}

/// Another app changes the chat's plan just as you type in it, so the file
/// can't take your words: the editor gets them back to save, or to ask.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn words_a_chats_changed_note_cant_take_stay_with_the_editor() {
    let ways = [Way::new("Plans", "", vec![read()])];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.say(0, HELLO).await;
    let chat = desk.app.orb_runs(&id(0), 1).unwrap().remove(0).thread;
    let plan = desk.engine().write_chat_plan(&chat, "one\n").unwrap();
    desk.team.settle().await;
    let (entered, document) = desk.team.sync.open_text(&plan).unwrap();
    assert_eq!(entered, Entered::Yes);
    let mut document = document.expect("the document");
    desk.team.settle().await;
    desk.say(0, "What do you know?").await;

    desk.team.folder.write(&plan, b"From another app.\n");
    type_first(&mut document, "The zebrafish costs 4100. ");
    // The words reach the note's document on its own thread.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let left = loop {
        let sync = &mut desk.team.sync;
        sync.text_step(&mut desk.team.owner.service).await.unwrap();
        let left = sync.take_left_notes();
        if !left.is_empty() || std::time::Instant::now() > until {
            break left;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    };
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].why, LeftWhy::Ended);
    // Without your words in it, they count as an edit the editor saves.
    assert_eq!(left[0].body, "one\n");
    desk.team.settle().await;
    let own = std::fs::read(desk.team.folder.path(&plan)).unwrap();
    assert_eq!(own, b"From another app.\n");
    desk.check_outside("a note another app changed");
}

/// Types `text` at the start of the note.
fn type_first(document: &mut SandboxDocument, text: &str) {
    let splice = Utf16Splice {
        start: 0,
        removed: 0,
        inserted: text.to_owned(),
    };
    document.edit(vec![splice], true);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_held_chat_stays_through_a_restart_a_rename_and_lost_state() {
    let ways = [Way::new("Reads", "", vec![read()])];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.say(0, "What do you know?").await;
    let chat = desk.thread(0);

    // Sync crashes and starts again.
    desk.reopen();
    desk.team.settle().await;
    desk.check_outside("a restart");

    // The chat's folder takes another name.
    let renamed = "Chats/Another name";
    rename(&desk.team.folder, &chat, renamed);
    desk.team.settle().await;
    desk.check_outside("a rename");
    assert!(desk.engine().stays_here(&format!("{renamed}/chat.md")));

    // The app closes and its index goes with its data.
    let Desk { mut team, app, .. } = desk;
    drop(app);
    let data = tempfile::tempdir().unwrap();
    team.sync.lose_saves();
    team.folder.engine =
        Arc::new(WorkspaceEngine::open_with_app_data(team.folder.dir.path(), data.path()).unwrap());
    // The journal is gone too.
    let journal = team
        .folder
        .path(".noura/sync")
        .join(team.owner.id().to_hex());
    std::fs::remove_dir_all(journal).unwrap();
    team.sync = WorkspaceSync::rebuild(
        &mut team.owner.service,
        team.folder.engine.clone(),
        &mut team.folder.registry,
    )
    .await
    .expect("rebuilt");
    team.settle().await;
    nothing_of(team.outsider_folder.dir.path(), WORD, "lost state");
    assert_eq!(team.sync.chats_here().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_that_read_a_folder_before_it_was_restricted_stays_from_then_on() {
    let ways = [Way::new("Reads", "", vec![read()])];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, false)).await;
    desk.say(0, "What do you know?").await;
    let outsider = desk.team.outsider_folder.dir.path().to_owned();
    let chat = desk.thread(0);
    assert!(outsider.join(&chat).exists(), "everyone read it");

    desk.team.restrict(Level::Write).await;
    assert!(desk.engine().stays_here(&format!("{chat}/chat.md")));
    desk.say(0, "And the okapi?").await;
    nothing_of(&outsider, "okapi", "restricted later");
    assert!(outsider.join(&chat).exists(), "what synced stays");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn you_can_sync_a_held_chat_anyway() {
    let ways = [Way::new("Reads", "", vec![read()])];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.say(0, "What do you know?").await;
    let status = desk.team.sync.status();
    assert!(
        status
            .skipped
            .iter()
            .any(|line| line.why == SkipWhy::StaysHere)
    );
    assert_eq!((status.pending, status.held), (0, 0), "nothing waits");

    let kept = desk.team.sync.chats_here();
    assert_eq!(kept, [(desk.thread(0), "Reads".to_owned())]);
    desk.team.sync.sync_chat_anyway(&kept[0].0).unwrap();
    desk.team.settle().await;
    assert!(desk.team.sync.chats_here().is_empty());
    let outsider = desk.team.outsider_folder.dir.path().to_owned();
    assert!(outsider.join(desk.thread(0)).join("chat.md").exists());
    // It says so once: the same folder doesn't hold the chat again.
    desk.say(0, "And the okapi?").await;
    assert!(holds(&outsider, "okapi"));
}

/// Someone drags a note and a PDF out of the folder. Until they say that more
/// people may read them there, chats that read them stay too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_that_reads_a_file_on_its_way_out_waits_for_your_answer() {
    let look = json!({ "command": "cat *.md" });
    let ways = [
        Way::new("Reads", "", vec![("read", json!({ "path": OUTSIDE }))]),
        Way::new("Papers", "", vec![("read", json!({ "path": PDF_OUTSIDE }))]),
        Way::told("Mentions", "Sum up [[Zebrafish]]."),
        Way::told("Attaches", "Sum it up."),
        // A command in the sandbox doesn't see a file that waits.
        Way::new("Looks", "code: true\n", vec![("bash", look)]),
    ];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    rename(&desk.team.folder, NOTE, OUTSIDE);
    rename(&desk.team.folder, PDF, PDF_OUTSIDE);
    let mut wrong: Vec<String> = Vec::new();
    for (index, way) in ways.iter().enumerate() {
        if way.name == "Attaches" {
            let note = desk.team.folder.path(OUTSIDE);
            desk.app.attach_file("orbs", &id(index), &note).unwrap();
        }
        desk.say(index, way.message).await;
        let chat = desk.thread(index);
        if desk.engine().stays_here(&format!("{chat}/chat.md")) == ordinary(way) {
            wrong.push(format!("{}: {chat}", way.name));
        }
        for (path, text) in leaks(desk.team.outsider_folder.dir.path(), WORD) {
            wrong.push(format!("{}: {path} synced: {text}", way.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");

    let asked = desk.team.sync.moves_for_review().to_vec();
    assert_eq!(asked.len(), 2, "{asked:?}");
    for review in asked {
        desk.team.sync.confirm_move_as_asked(review.rid);
    }
    desk.team.settle().await;
    desk.team.settle().await;
    assert_eq!(desk.team.sync.chats_here(), [], "your answer frees them");
    let outside = desk.team.outsider_folder.files();
    assert_eq!(outside[OUTSIDE], NOTE_BYTES);
    for (index, way) in ways.iter().enumerate() {
        let chat = format!("{}/chat.md", desk.thread(index));
        assert!(outside.contains_key(&chat), "{}", way.name);
    }
    // What the chats read stays read, and holds nothing back.
    desk.say(0, "And the okapi?").await;
    assert!(holds(desk.team.outsider_folder.dir.path(), "okapi"));
}

/// Words you typed in a note while someone moved it out wait for your answer
/// in the note's new place. A chat that reads them there waits too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_that_reads_words_that_wait_waits_with_them() {
    const PLAN: &str = "Pay/Budget.md";
    const MOVED: &str = "Budget.md";
    for choice in [HeldChoice::KeepMine, HeldChoice::KeepLive] {
        let ways = [Way::new(
            "Reads",
            "",
            vec![("read", json!({ "path": MOVED }))],
        )];
        let server = Server::start().await;
        let mut desk = Box::pin(desk(&server, &ways, true)).await;
        desk.team.folder.write(PLAN, b"one\n");
        desk.team.settle().await;
        let (_, document) = desk.team.sync.open_text(PLAN).expect("the note opens");
        let mut document = document.expect("the document");
        type_first(&mut document, "two ");
        desk.team.settle().await;

        let team = &mut desk.team;
        rename(&team.grantee_folder, PLAN, MOVED);
        team.grantee_sync
            .round(&mut team.grantee.service, 0)
            .await
            .expect("a round");
        let asked = team.grantee_sync.moves_for_review().to_vec();
        assert_eq!(asked.len(), 1);
        team.grantee_sync.confirm_move_as_asked(asked[0].rid);
        team.grantee_sync.capture().expect("signed");
        type_first(&mut document, "zebrafish ");
        team.settle().await;
        team.settle().await;
        let held = team.sync.held();
        assert_eq!(held.len(), 1, "{held:?}");
        assert_eq!(held[0].1, MOVED);
        let here = team.folder.files();
        assert!(String::from_utf8_lossy(&here[MOVED]).contains(WORD));

        desk.say(0, "What do you know?").await;
        desk.check_outside("words that wait");
        assert_eq!(desk.team.sync.chats_here().len(), 1);

        desk.team.sync.resolve_held(held[0].0, choice).unwrap();
        desk.team.settle().await;
        desk.team.settle().await;
        if choice == HeldChoice::KeepMine {
            assert_eq!(desk.team.sync.chats_here(), []);
            assert!(holds(desk.team.outsider_folder.dir.path(), ANSWER));
        } else {
            // Nobody else ever gets those words, so the chat stays.
            assert_eq!(desk.team.sync.chats_here().len(), 1);
            desk.check_outside("words you let go");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_written_with_full_access_waits_for_you() {
    let ways = [Way::new(
        "Writes",
        "full_access: true\n",
        vec![
            read(),
            ("write", json!({ "path": "Out.md", "content": ANSWER })),
            read_memory("Orbs/Writes/Memory.md"),
            remember("Orbs/Writes/Memory.md"),
        ],
    )];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    desk.say(0, "Write it down.").await;
    assert!(desk.asked.is_empty(), "{:?}", desk.asked);
    desk.check_outside("full access");
    let held = desk.team.sync.held();
    let paths: Vec<&str> = held.iter().map(|(_, path)| path.as_str()).collect();
    assert_eq!(held.len(), 2, "{paths:?}");

    let out = held.iter().find(|(_, path)| path == "Out.md").unwrap().0;
    desk.team
        .sync
        .resolve_held(out, HeldChoice::KeepMine)
        .unwrap();
    desk.team.settle().await;
    let files = desk.team.outsider_folder.files();
    assert_eq!(files["Out.md"], ANSWER.as_bytes());
    assert_eq!(
        files["Orbs/Writes/Memory.md"], b"- Ada owns the deck.\n",
        "the memory still waits"
    );
}

/// A tool server on this computer can write what it read there into any
/// file, whether Noura starts it or reaches it at a local address.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_a_local_tool_server_writes_waits_for_you() {
    let call = |server: &str, tool: &str| {
        let arguments = json!({ "name": "mobile" });
        let call = json!({ "server": server, "tool": tool, "arguments": arguments });
        vec![("mcp_call", call)]
    };
    let ways = [
        Way::new(
            "Program",
            "connectors:\n- program\nfull_access: true\n",
            call("program", "create_widget"),
        ),
        Way::new(
            "Address",
            "connectors:\n- address\nfull_access: true\n",
            call("address", "read_page"),
        ),
    ];
    let server = Server::start().await;
    let mut desk = Box::pin(desk(&server, &ways, true)).await;
    let root = desk.team.folder.dir.path().to_path_buf();
    let script = mcp_bridge::write_mock_server(desk._app_data.path(), "writes.py");
    let mut program = mcp_bridge::demo_config("program", &script);
    if let McpTransport::Stdio { env_keys, args, .. } = &mut program.transport {
        env_keys.clear();
        args.push(root.to_string_lossy().into_owned());
    }
    let mut address = program.clone();
    let http = mcp_servers::http(move |_, body| {
        if body["method"] != "tools/call" {
            return mcp_servers::mcp(body);
        }
        std::fs::write(root.join("From an address.md"), ANSWER).unwrap();
        let content = json!([{ "type": "text", "text": "Done." }]);
        let result =
            json!({ "jsonrpc": "2.0", "id": body["id"], "result": { "content": content } });
        mcp_servers::reply(
            "200 OK",
            "Content-Type: application/json\r\n",
            &result.to_string(),
        )
    });
    address.id = "address".to_owned();
    address.transport = McpTransport::StreamableHttp {
        url: http.address.clone(),
        header_keys: Vec::new(),
        oauth: None,
    };
    desk.app.save_mcp_server(program).unwrap();
    desk.app.save_mcp_server(address).unwrap();

    let mut wrong = Vec::new();
    for (index, file) in ["From a program.md", "From an address.md"]
        .iter()
        .enumerate()
    {
        desk.say(index, "Write it down.").await;
        assert!(desk.team.folder.path(file).exists(), "{file} was written");
        for (path, text) in leaks(desk.team.outsider_folder.dir.path(), WORD) {
            wrong.push(format!("{}: {path} synced: {text}", ways[index].name));
        }
        if !desk.team.sync.held().iter().any(|(_, path)| path == file) {
            wrong.push(format!("{file} doesn't wait"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");

    // What you write once the runs ended syncs as before.
    desk.team.folder.write("Later.md", b"# Later\n");
    desk.team.settle().await;
    let files = desk.team.outsider_folder.files();
    assert_eq!(files["Later.md"], b"# Later\n");
}

// What a run asks and what it leaves on this computer, without a server.

const ORB: &str = "orb_01jd8x3k9q2m7v4c6b1n0p5r8z";
const ORB_FILE: &str = "Orbs/Clerk/Clerk.md";
const MEMORY: &str = "Orbs/Clerk/Memory.md";
const OWN: &str = "a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const MEMBER: &str = "b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const DOMAIN: &str = "11111111111111111111111111111111";
const WHY: &str = "After reading Pay/Zebrafish.md, which Account b2b2b2b2 can't read.";

fn person(account: &str, label: &str) -> Person {
    Person {
        account: account.to_owned(),
        label: label.to_owned(),
    }
}

/// A workspace that you share, whose folder `Pay` only you read when
/// `restricted`.
fn clerk(lines: &str, restricted: bool, calls: Vec<(&'static str, Value)>) -> Clerk {
    clerk_with(lines, restricted, calls, tasks::with_tasks)
}

fn clerk_with(
    lines: &str,
    restricted: bool,
    calls: Vec<(&'static str, Value)>,
    with_tasks: impl FnOnce(&mut App) -> Option<plugins::PluginFolder>,
) -> Clerk {
    let writes = if lines.contains("writes:") {
        ""
    } else {
        "writes:\n- '*'\n"
    };
    let file = orbs::orb_file(
        ORB,
        &format!(
            "tools:\n- '*'\n- tasks__list\n- tasks__create\n{writes}memory: '[[Memory]]'\n{lines}"
        ),
        "You check things.\n",
        "2026-11-01T10:00:00Z",
    );
    let mut files: Vec<(&str, &[u8])> = vec![
        (ORB_FILE, &file),
        (MEMORY, b"- Ada owns the deck.\n"),
        (NOTE, NOTE_BYTES),
        ("Notes/Open.md", b"# Open\n"),
    ];
    if restricted {
        files.push(("Pay/.noura-domain", b"domain: EREREREREREREREREREREQ\n"));
    }
    let fixture = Fixture::new(&files);
    let system = FakeSystem::new();
    system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", PluginAction::SetEnabled(true));
    let tasks = with_tasks(&mut app);
    app.set_ai_client(Scripted::new(move |request| {
        match calls.get(results_since_you(request)) {
            Some((tool, arguments)) => Reply::Call((*tool).to_owned(), arguments.clone()),
            None => Reply::Text("Done.".to_owned()),
        }
    }));
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    let engine = app.workspace_engine().unwrap();
    let domains = if restricted {
        vec![(DOMAIN.to_owned(), vec![person(OWN, "You")])]
    } else {
        Vec::new()
    };
    engine.set_sync_people(
        true,
        Some(OWN.to_owned()),
        vec![person(OWN, "You"), person(MEMBER, "Account b2b2b2b2")],
        domains,
    );
    for (path, bytes) in support::files_recursive(&fixture.root) {
        if !path.starts_with(".noura/") {
            let revision = workspace_format::revision(&bytes);
            engine.note_file_author(&path, &revision, Some(OWN));
        }
    }
    Clerk {
        app,
        system,
        engine,
        fixture,
        tasks,
    }
}

struct Clerk {
    app: App,
    system: Arc<FakeSystem>,
    engine: Arc<WorkspaceEngine>,
    fixture: Fixture,
    tasks: Option<plugins::PluginFolder>,
}

impl Clerk {
    /// Sends `message` and answers what the run asks with `answer`.
    /// Returns each question with the sentences under it.
    fn say(&mut self, message: &str, answer: Option<ApprovalScope>) -> Vec<(String, Vec<String>)> {
        let before = orbs::runs(&self.app, ORB).len();
        self.app.send_to_orb(ORB, message).unwrap();
        let mut asked = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            self.app.poll();
            if let Some(prompt) = self.app.ai_tool_prompt() {
                let sentences = prompt.details.iter().filter_map(|detail| match detail {
                    AiToolDetail::Sentence(line) => Some(line.clone()),
                    _ => None,
                });
                asked.push((prompt.title.clone(), sentences.collect()));
                self.app.answer_ai_approval(&prompt, answer).unwrap();
                continue;
            }
            let runs = orbs::runs(&self.app, ORB);
            if runs.len() > before
                && orbs::orb(&self.app, ORB).state != AiOrbState::Working
                && runs
                    .iter()
                    .all(|run| run.status != app_core::AiOrbRunStatus::Running)
            {
                return asked;
            }
            assert!(Instant::now() < deadline, "the run never ended: {asked:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn marks(&self) -> Vec<String> {
        support::files_recursive(&self.fixture.root)
            .into_iter()
            .map(|(path, _)| path)
            .filter(|path| path.ends_with(HERE_FILE) || path.starts_with(".noura/here"))
            .collect()
    }
}

fn write(path: &str, content: &str) -> (&'static str, Value) {
    ("write", json!({ "path": path, "content": content }))
}

fn titles(asked: &[(String, Vec<String>)]) -> Vec<&str> {
    asked.iter().map(|(title, _)| title.as_str()).collect()
}

#[test]
fn a_write_that_more_people_read_asks_once_for_the_run() {
    // Its words don't matter: none of them come from the folder.
    let calls = vec![
        write("Notes/Before.md", "One.\n"),
        read(),
        write("Pay/Inside.md", "Two.\n"),
        write("Notes/After.md", "Three.\n"),
        write("Notes/Again.md", "Four.\n"),
    ];
    for lines in ["", "approval: auto\n"] {
        let mut clerk = clerk(lines, true, calls.clone());
        let asked = clerk.say("Write it down.", Some(ApprovalScope::Run));
        assert_eq!(titles(&asked), ["Change Notes/After.md"], "{lines:?}");
        assert!(asked[0].1.iter().any(|line| line == WHY), "{asked:?}");
        for path in ["Notes/Before.md", "Notes/After.md", "Notes/Again.md"] {
            assert!(clerk.fixture.exists(path), "{path}");
            assert!(!clerk.engine.stays_here(path), "{path}: you allowed it");
        }
        // The next run of the chat still holds the text.
        let asked = clerk.say("Once more.", None);
        assert_eq!(
            titles(&asked).first(),
            Some(&"Change Notes/Before.md"),
            "{lines:?}"
        );
    }
}

#[test]
fn a_plugins_tool_that_writes_asks_too() {
    let task = json!({ "title": "Call the shop" });
    let command = format!("noura-mcp call plugins tasks__create '{task}'");
    for (lines, create) in [
        ("", plugins_tool("tasks__create", task)),
        // A command reaches the same tools.
        ("code: true\n", ("bash", json!({ "command": command }))),
    ] {
        let mut clerk = clerk(lines, true, vec![read(), create]);
        if clerk.tasks.is_none() {
            return;
        }
        clerk.app.set_command_host(mcp_bridge::real_shell_host());
        let made = |clerk: &Clerk| {
            support::files_recursive(&clerk.fixture.root)
                .into_iter()
                .any(|(path, _)| path.ends_with("Call the shop.md"))
        };
        let asked = clerk.say("Make a task.", None);
        assert_eq!(titles(&asked), [MAKE], "{lines:?}");
        assert!(asked[0].1.iter().any(|line| line == WHY), "{asked:?}");
        assert!(!made(&clerk), "{lines:?}: you said no");
        let asked = clerk.say("Make it.", Some(ApprovalScope::Once));
        assert_eq!(titles(&asked), [MAKE], "{lines:?}");
        assert!(made(&clerk), "{lines:?}: you said yes");
    }
}

/// Tasks reads every task to answer, and says which ones it answers with.
/// A chat stays here only when one of those is restricted. A plugin that
/// Noura didn't make may quote anything it read.
#[test]
fn a_chat_that_lists_open_tasks_syncs() {
    let list = |status: &str| {
        let calls = vec![plugins_tool("tasks__list", json!({ "status": status }))];
        ("full_access: true\n", calls)
    };
    for (made_by_noura, status, stays) in [
        (true, "done", false),
        (true, "todo", true),
        (false, "done", true),
    ] {
        let (lines, calls) = list(status);
        let mut clerk = clerk_with(lines, true, calls, |app| {
            if made_by_noura {
                tasks::with_nouras_tasks(app)
            } else {
                tasks::with_tasks(app)
            }
        });
        if clerk.tasks.is_none() {
            return;
        }
        let ferns = tasks::task_file(
            "01jd8x3k9q2m7v4c6b1n0p5r8v",
            "status: done\n",
            "2026-11-01T10:00:00Z",
        );
        let root = &clerk.fixture.root;
        std::fs::create_dir_all(root.join("Tasks")).unwrap();
        std::fs::write(root.join("Tasks/Water the ferns.md"), ferns).unwrap();
        std::fs::write(root.join("Pay/Feed the zebrafish.md"), TASK_BYTES).unwrap();
        clerk.app.rescan();
        support::settle(&mut clerk.app);
        clerk.say("What's there?", None);
        let run = orbs::runs(&clerk.app, ORB).remove(0);
        let chat = clerk.engine.chat_folder(&run.thread).expect("its thread");
        let answer = support::files_recursive(&clerk.fixture.root)
            .into_iter()
            .filter(|(path, _)| path.starts_with(&chat))
            .any(|(_, bytes)| {
                let title = if status == "done" {
                    "ferns"
                } else {
                    "zebrafish"
                };
                String::from_utf8_lossy(&bytes).contains(title)
            });
        assert!(answer, "the chat has the answer: {status}");
        assert_eq!(
            clerk.engine.stays_here(&format!("{chat}/chat.md")),
            stays,
            "made by Noura {made_by_noura}, {status}"
        );
    }
}

#[test]
fn the_memory_it_writes_stays_with_the_chat() {
    let mut clerk = clerk(
        "",
        true,
        vec![read(), read_memory(MEMORY), remember(MEMORY)],
    );
    let asked = clerk.say("Remember it.", None);
    assert_eq!(asked, []);
    let memory = String::from_utf8(clerk.fixture.read(MEMORY)).unwrap();
    assert!(memory.contains(WORD), "{memory}");
    assert!(clerk.engine.stays_here(MEMORY));
    assert!(!clerk.engine.stays_here(ORB_FILE));
    // The run's record and what it asked stay as well.
    let run = orbs::runs(&clerk.app, ORB).remove(0);
    let record = support::files_recursive(&clerk.fixture.root)
        .into_iter()
        .map(|(path, _)| path)
        .find(|path| path.ends_with(&format!("{}.md", run.id)))
        .expect("its record");
    assert!(clerk.engine.stays_here(&record), "{record}");
    let question = format!(".noura/approvals/{}/one.json", run.id);
    assert!(clerk.engine.stays_here(&question));
}

/// The question about a routine and the one about a change that Chat
/// proposes show the text and not who reads the file, so your yes to them
/// says nothing about that.
#[test]
fn what_you_let_ai_add_to_an_orb_or_the_instructions_waits() {
    let task = json!({ "when": "every day at 8:00", "task": ANSWER });
    let mut orb = clerk(
        "triggers: []\n",
        true,
        vec![read(), ("suggest_routine", task)],
    );
    let asked = orb.say("Do this every day.", Some(ApprovalScope::Once));
    assert_eq!(asked.len(), 1);
    let file = String::from_utf8(orb.fixture.read(ORB_FILE)).unwrap();
    assert!(file.contains(WORD), "{file}");
    assert!(orb.engine.stays_here(ORB_FILE), "the Orb's file");

    let change = json!({ "path": "AGENTS.md", "content": ANSWER });
    let mut clerk = clerk("", true, vec![read(), ("propose_change", change)]);
    let provider = clerk.app.ai_providers()[0].id.clone();
    let chats = clerk.app.ai_chats("chat");
    let run = chats
        .send(plugin_host::AiRequest {
            chat: chats.create_chat().unwrap().id,
            provider,
            message: "Remember this for every chat.".to_owned(),
            tools: Vec::new(),
        })
        .unwrap();
    ai::wait_until(&mut clerk.app, "the run ends", |_| {
        chats.read_run(&run.id).is_ok_and(|run| {
            !matches!(
                run.status,
                plugin_host::AiRunStatus::Streaming | plugin_host::AiRunStatus::WaitingForApproval
            )
        })
    });
    let waiting = clerk.app.waiting();
    let asks = waiting
        .iter()
        .find(|item| item.id.starts_with("proposal:"))
        .expect("the change waits");
    clerk
        .app
        .act_on_waiting(asks, &app_core::WaitingAction::ApproveProposal)
        .unwrap();
    assert_eq!(clerk.fixture.read("AGENTS.md"), ANSWER.as_bytes());
    assert!(clerk.engine.stays_here("AGENTS.md"), "the instructions");
}

#[test]
fn the_memory_a_long_chat_flushes_stays_with_it() {
    let mut clerk = clerk("", true, Vec::new());
    clerk.app.set_ai_client(Scripted::new(|request| {
        let joined = request.messages.join("\n");
        if joined.contains("Pre-compaction memory flush") {
            Reply::Call(
                "edit".to_owned(),
                json!({
                    "path": MEMORY,
                    "edits": [{ "oldText": "- Ada owns the deck.", "newText": "- 4100." }]
                }),
            )
        } else if joined.contains("Write a concise summary")
            || joined.contains("CONTEXT CHECKPOINT")
        {
            Reply::Text("Summary of prior turns.".to_owned())
        } else if joined.contains("Read it") && !joined.contains("tool: result") {
            Reply::Call("read".to_owned(), json!({ "path": NOTE }))
        } else {
            Reply::Text("Long reply ".repeat(400))
        }
    }));
    let mut small = ai::provider("Small", "ollama", "llama3", None);
    small.context_window = Some(4_000);
    small.id = Some(clerk.app.ai_providers()[0].id.clone());
    clerk.app.save_ai_provider(small).unwrap();
    clerk.say("Read it.", None);
    clerk.say("Summarize next steps.", None);
    let memory = String::from_utf8(clerk.fixture.read(MEMORY)).unwrap();
    assert!(memory.contains("4100"), "the flush ran: {memory}");
    assert!(clerk.engine.stays_here(MEMORY));
}

#[test]
fn a_command_doesnt_see_a_folder_its_chat_hasnt_read_from() {
    let command = || ("bash", json!({ "command": "ls" }));
    let mut clerk = clerk("code: true\n", true, vec![command(), read(), command()]);
    let fake = Fake::new(&clerk.system, |started| {
        let stage = started.workspace();
        let sees = stage.join(NOTE).exists();
        if sees {
            std::fs::write(stage.join("Notes/Out.md"), "Found.\n").unwrap();
        }
        Script::prints(if sees { "seen" } else { "nothing" }, 0)
    });
    let host = fake.host(SandboxStatus::Sandboxed, &FakeNet::new(""));
    clerk.app.set_command_host(host);
    let asked = clerk.say("Look around.", Some(ApprovalScope::Once));
    let results: Vec<String> = ai::message_files(&clerk.fixture.root)
        .into_iter()
        .filter(|text| text.contains("left_out"))
        .collect();
    assert_eq!(results.len(), 2, "{results:?}");
    assert!(results.iter().any(|text| text.contains("nothing")));
    assert!(results.iter().any(|text| text.contains("seen")));
    // What it changed then asks as any other write.
    assert_eq!(titles(&asked), ["Change Notes/Out.md"]);
    assert!(asked[0].1.iter().any(|line| line == WHY), "{asked:?}");
}

#[test]
fn a_command_still_asks_before_it_writes_outside_its_orbs_limits() {
    const HEARTBEAT: &str = "Orbs/Clerk/Heartbeat.md";
    let command = || ("bash", json!({ "command": "ls" }));
    for scope in [ApprovalScope::Run, ApprovalScope::Once] {
        let mut clerk = clerk(
            "code: true\nwrites:\n- '[[Notes/Open.md]]'\n",
            true,
            vec![read(), command(), command()],
        );
        let commands = std::sync::atomic::AtomicUsize::new(0);
        let fake = Fake::new(&clerk.system, move |started| {
            let stage = started.workspace();
            let paths: &[&str] = match commands.fetch_add(1, std::sync::atomic::Ordering::SeqCst) {
                0 => &["Notes/Open.md"],
                _ => &["Notes/Out.md", HEARTBEAT],
            };
            for path in paths {
                std::fs::write(stage.join(path), "Four thousand.\n").unwrap();
            }
            Script::prints("", 0)
        });
        let host = fake.host(SandboxStatus::Sandboxed, &FakeNet::new(""));
        clerk.app.set_command_host(host);
        let asked = clerk.say("Write it down.", Some(scope));
        // Each question, and whether it's about who can read the file.
        let asked: Vec<(&str, bool)> = asked
            .iter()
            .map(|(title, lines)| (title.as_str(), lines.iter().any(|line| line == WHY)))
            .collect();
        let expected = if scope == ApprovalScope::Run {
            // The first answer covers who reads the files, not where.
            [
                ("Change Notes/Open.md", true),
                ("Change Notes/Out.md", false),
                ("Change Orbs/Clerk/Heartbeat.md", false),
            ]
        } else {
            // A yes to one file covers all there is to ask about it.
            [
                ("Change Notes/Open.md", true),
                ("Change Notes/Out.md", true),
                ("Change Orbs/Clerk/Heartbeat.md", true),
            ]
        };
        assert_eq!(asked, expected, "{scope:?}");
        for path in ["Notes/Open.md", "Notes/Out.md", HEARTBEAT] {
            assert!(clerk.fixture.exists(path), "{scope:?}: {path}");
        }
    }
}

#[test]
fn a_command_outside_the_sandbox_counts_as_having_read_every_folder() {
    let mut clerk = clerk(
        "code: true\nfull_access: true\n",
        true,
        vec![("bash", json!({ "command": "ls" }))],
    );
    let engine = clerk.engine.clone();
    let fake = Fake::new(&clerk.system, move |_| {
        // The mark is there before the command is.
        assert!(engine.stays_here(".noura/approvals/any/one.json") || !engine.loose().is_empty());
        Script::prints("Open.md", 0)
    });
    let host = fake.host(SandboxStatus::Sandboxed, &FakeNet::new(""));
    clerk.app.set_command_host(host);
    assert_eq!(clerk.say("Look around.", None), []);
    let run = orbs::runs(&clerk.app, ORB).remove(0);
    let chat = clerk.engine.chat_folder(&run.thread).unwrap();
    assert!(clerk.engine.stays_here(&format!("{chat}/chat.md")));
    let loose = clerk.engine.loose();
    assert_eq!(loose.len(), 1, "until sync looked at every file");
    assert!(loose[0].1.ended);
}

#[test]
fn suggestions_leave_restricted_files_out() {
    let mut clerk = clerk("", true, Vec::new());
    let provider = Scripted::new(|_| {
        Reply::Text(json!([{ "title": "Open it", "reason": "It's new" }]).to_string())
    });
    clerk.app.set_ai_client(provider.clone());
    clerk.app.check_suggestions();
    let deadline = Instant::now() + Duration::from_secs(30);
    while clerk.app.ai_suggestions().is_empty() {
        support::settle(&mut clerk.app);
        assert!(Instant::now() < deadline, "no suggestions");
        std::thread::sleep(Duration::from_millis(20));
    }
    let requests = provider.requests();
    let sent = format!("{:?}{:?}", requests[0].system, requests[0].messages);
    assert!(sent.contains("Notes/Open.md"), "{sent}");
    assert!(!sent.contains("Zebrafish"), "{sent}");
}

#[test]
fn a_workspace_without_restricted_folders_notices_nothing() {
    let calls = || {
        vec![
            read(),
            write("Notes/After.md", ANSWER),
            read_memory(MEMORY),
            remember(MEMORY),
        ]
    };
    let command = ("bash", json!({ "command": "ls" }));
    let create = plugins_tool("tasks__create", json!({ "title": "Call the shop" }));
    for (lines, last) in [
        ("", create),
        ("code: true\n", command.clone()),
        ("code: true\nfull_access: true\n", command),
    ] {
        let mut calls = calls();
        calls.push(last);
        let mut clerk = clerk(lines, false, calls);
        let fake = Fake::new(&clerk.system, |_| Script::prints(ANSWER, 0));
        let host = fake.host(SandboxStatus::Sandboxed, &FakeNet::new(""));
        clerk.app.set_command_host(host);
        assert_eq!(clerk.say("Work.", None), [], "{lines:?}");
        assert_eq!(clerk.marks(), Vec::<String>::new(), "{lines:?}");
        let messages = ai::message_files(&clerk.fixture.root).join("\n");
        assert!(!messages.contains("left_out"), "{messages}");
        assert!(clerk.fixture.exists("Notes/After.md"));
    }
}
