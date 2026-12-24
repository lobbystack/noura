//! `watch <glob>` triggers: one change to a file starts one run, however
//! late, often or in pieces its reports come, and each later change starts
//! its own. The tests hand Noura the reports, so none waits for the
//! platform's.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{AiOrbState, App, OpenAs, TabId};
use serde_json::json;

use crate::support::{
    FakeSystem, Fixture, ai, hold_writes,
    orbs::{self, MEETINGS, Reply, Scripted},
    settle, settle_saves,
};

const LEAD: &str = "Inbox/Lead.md";

struct Watched {
    fixture: Fixture,
    system: Arc<FakeSystem>,
    app: App,
}

impl Watched {
    fn new(provider: Arc<Scripted>) -> Self {
        Self::with(&[], provider)
    }

    /// A workspace that holds `notes` when Noura opens it.
    fn with(notes: &[(&str, &str)], provider: Arc<Scripted>) -> Self {
        let files = orbs::meetings(
            &["read", "edit", "write"],
            &["watch Inbox/**"],
            "2026-11-16T06:00:00Z",
        );
        let files: Vec<(String, Vec<u8>)> = files
            .into_iter()
            .map(|(path, bytes)| {
                let text = String::from_utf8(bytes).unwrap();
                let text = text.replace("memory:", "writes:\n- '*'\nmemory:");
                (path, text.into_bytes())
            })
            .collect();
        let mut refs: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
        refs.extend(notes.iter().map(|(path, text)| (*path, text.as_bytes())));
        let fixture = Fixture::new(&refs);
        let system = FakeSystem::new();
        system.set_clock("2026-11-16T14:00:00Z", "America/Toronto");
        let app = open(&fixture, &system, provider);
        Self {
            fixture,
            system,
            app,
        }
    }

    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.fixture.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Report `paths` as changed, and check the triggers.
    fn report(&mut self, paths: &[&str]) {
        let paths: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        self.app.note_watched_files(&paths);
        self.app.check_orbs();
    }

    /// Let `seconds` go by.
    fn later(&self, seconds: u64) {
        self.system.advance(Duration::from_secs(seconds));
    }

    fn idle(&mut self) {
        crate::support::plugins::wait_until(&mut self.app, "the Orb is idle", |app| {
            app.orbs().is_ok_and(|orbs| {
                orbs.iter()
                    .all(|orb| orb.id != MEETINGS || orb.state != AiOrbState::Working)
            })
        });
    }

    /// Quit Noura and open it again.
    fn restart(self) -> Self {
        let Self {
            fixture,
            system,
            app,
        } = self;
        drop(app);
        let app = open(&fixture, &system, says_done());
        Self {
            fixture,
            system,
            app,
        }
    }

    /// Open the note at `path` in the editor.
    fn open(&mut self, path: &str) -> TabId {
        self.app.open_file(path, OpenAs::Kept);
        let tab = self.app.active_tab().expect("the note opened");
        assert_eq!(tab.file().unwrap().relative_path, path);
        tab.id()
    }

    /// Type `added` at the end of the note in `tab`, which then saves, and
    /// check the triggers.
    fn type_into(&mut self, tab: TabId, added: &str) {
        let text = format!("{}{added}", self.app.note(tab).unwrap().text());
        self.app.edit_note(tab, 1, &text, Instant::now());
        self.app.save_note_now(tab);
        settle_saves(&mut self.app);
        settle(&mut self.app);
        self.app.check_orbs();
    }

    /// How many runs the Orb has now.
    fn started(&self) -> usize {
        orbs::runs(&self.app, MEETINGS).len()
    }

    /// How many runs the Orb has once everything that waits had its turn.
    #[track_caller]
    fn runs(&mut self) -> usize {
        for _ in 0..4 {
            self.idle();
            self.later(6);
            self.app.check_orbs();
        }
        self.idle();
        orbs::runs(&self.app, MEETINGS).len()
    }
}

fn open(fixture: &Fixture, system: &Arc<FakeSystem>, provider: Arc<Scripted>) -> App {
    let mut app = fixture.app_with(system.clone());
    app.act_on_plugin("orbs", app_core::PluginAction::SetEnabled(true));
    app.set_ai_client(provider);
    app.save_ai_provider(ai::provider("Local", "ollama", "llama3", None))
        .unwrap();
    app
}

fn says_done() -> Arc<Scripted> {
    Scripted::new(|_| Reply::Text("Triaged.".to_owned()))
}

/// The same save, reported again seconds or a minute later, as a slow disk
/// or a full rescan does, is one change.
#[test]
fn one_save_reported_again_later_starts_one_run() {
    let mut watched = Watched::new(says_done());
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    watched.later(5);
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    watched.later(60);
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
}

/// A new file in a new folder comes as two reports, in any order and batch.
/// Only the file counts.
#[test]
fn a_new_folder_and_its_file_start_one_run() {
    for batches in [
        vec![vec!["Inbox", LEAD]],
        vec![vec![LEAD], vec!["Inbox"]],
        vec![vec!["Inbox"], vec![LEAD]],
    ] {
        let mut watched = Watched::new(says_done());
        watched.write(LEAD, "Hello\n");
        for batch in &batches {
            watched.report(batch);
            watched.idle();
            watched.later(5);
        }
        assert_eq!(watched.runs(), 1, "{batches:?}");
    }
}

/// A file still being written, reported before and after its last piece,
/// starts one run, once it holds still.
#[test]
fn a_file_saved_in_pieces_starts_one_run_with_all_of_it() {
    let mut watched = Watched::new(says_done());
    watched.write(LEAD, "Hel");
    watched.report(&[LEAD]);
    watched.later(3);
    watched.write(LEAD, "Hello, there\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
}

#[test]
fn each_later_edit_starts_a_run_of_its_own() {
    let mut watched = Watched::new(says_done());
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);

    watched.write(LEAD, "Hello again\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 2);

    // Back to what it said first is an edit too, reported twice or not.
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    watched.later(5);
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 3);
}

/// Files that aren't Markdown count by their content too.
#[test]
fn each_edit_of_another_kind_of_file_starts_one_run() {
    let mut watched = Watched::new(says_done());
    watched.write("Inbox/Scan.pdf", b"%PDF one\xff");
    watched.report(&["Inbox/Scan.pdf"]);
    watched.later(5);
    watched.report(&["Inbox/Scan.pdf"]);
    assert_eq!(watched.runs(), 1);
    watched.write("Inbox/Scan.pdf", b"%PDF two\xff");
    watched.report(&["Inbox/Scan.pdf"]);
    assert_eq!(watched.runs(), 2);
}

/// An edit while the Orb works on the one before waits for it to end.
#[test]
fn an_edit_while_the_orb_works_starts_a_run_after_it() {
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let mut watched = Watched::new(Scripted::new(move |request| {
        if !request.messages.join("\n").contains("Triaged.") {
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(60));
        }
        Reply::Text("Triaged.".to_owned())
    }));
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    watched.later(6);
    watched.app.check_orbs();
    assert_eq!(orbs::runs(&watched.app, MEETINGS).len(), 1);

    watched.write(LEAD, "Hello again\n");
    watched.report(&[LEAD]);
    watched.later(6);
    watched.app.check_orbs();
    assert_eq!(orbs::runs(&watched.app, MEETINGS).len(), 1);
    go.send(()).unwrap();
    assert_eq!(watched.runs(), 2);
}

/// What the Orb itself writes to a file it watches starts nothing, and your
/// next edit of it does.
#[test]
fn the_orbs_own_edit_starts_no_run() {
    let mut watched = Watched::new(Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Triaged.".to_owned())
        } else {
            Reply::Call(
                "write".to_owned(),
                json!({ "path": "Inbox/Done.md", "content": "Hello, triaged\n" }),
            )
        }
    }));
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    assert_eq!(watched.fixture.read("Inbox/Done.md"), b"Hello, triaged\n");
    watched.report(&["Inbox/Done.md"]);
    assert_eq!(watched.runs(), 1);

    watched.write("Inbox/Done.md", "My own words\n");
    watched.report(&["Inbox/Done.md"]);
    assert_eq!(watched.runs(), 2);
}

/// A renamed file is reported at both its names.
#[test]
fn a_rename_starts_one_run() {
    let mut watched = Watched::new(says_done());
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    std::fs::rename(
        watched.fixture.root.join(LEAD),
        watched.fixture.root.join("Inbox/Won.md"),
    )
    .unwrap();
    watched.report(&[LEAD, "Inbox/Won.md"]);
    assert_eq!(watched.runs(), 2);
    // The platform names the old path once more.
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 2);

    // Deleting the file is a change of its own.
    std::fs::remove_file(watched.fixture.root.join("Inbox/Won.md")).unwrap();
    watched.report(&["Inbox/Won.md"]);
    assert_eq!(watched.runs(), 3);
    watched.report(&["Inbox/Won.md"]);
    assert_eq!(watched.runs(), 3);
}

/// After a restart the run records still say which change had its run.
#[test]
fn a_report_after_a_restart_starts_no_second_run() {
    let mut watched = Watched::new(says_done());
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    let mut watched = watched.restart();
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    watched.write(LEAD, "Hello again\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 2);
}

/// Files dropped in together start one run each, one after the other.
#[test]
fn files_added_together_start_one_run_each() {
    let mut watched = Watched::new(says_done());
    for name in ["One", "Two", "Three"] {
        watched.write(&format!("Inbox/{name}.md"), name);
    }
    watched.report(&["Inbox/One.md", "Inbox/Two.md", "Inbox/Three.md", "Inbox"]);
    assert_eq!(watched.runs(), 3);
}

/// Undo run puts a file back, which is no change of yours.
#[test]
fn undoing_the_orbs_edit_starts_no_run() {
    let mut watched = Watched::new(Scripted::new(|request| {
        if orbs::has_result(request) {
            Reply::Text("Triaged.".to_owned())
        } else {
            Reply::Call(
                "write".to_owned(),
                json!({ "path": "Inbox/Done.md", "content": "Hello, triaged\n" }),
            )
        }
    }));
    watched.write(LEAD, "Hello\n");
    watched.report(&[LEAD]);
    assert_eq!(watched.runs(), 1);
    let run = orbs::runs(&watched.app, MEETINGS)[0].id.clone();
    watched.app.undo_ai_run(&run).unwrap();
    crate::support::plugins::wait_until(&mut watched.app, "the undo is done", |_| {
        !watched.fixture.exists("Inbox/Done.md")
    });
    watched.report(&["Inbox/Done.md"]);
    assert_eq!(watched.runs(), 1);
}

/// Someone who writes in a note for more than an hour, with pauses, makes
/// one change: it starts one run, with the last version, once they stop.
#[test]
fn writing_in_a_note_starts_one_run_once_you_stop() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    for line in 0..80 {
        watched.type_into(note, &format!("Line {line}\n"));
        watched.later(6);
        watched.app.check_orbs();
        watched.later(54);
        watched.app.check_orbs();
        assert_eq!(watched.started(), 0, "after line {line}");
    }
    watched.later(59);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 0, "2 minutes haven't gone by");
    watched.later(1);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 1);
    assert_eq!(watched.runs(), 1);

    // The next time they write is a change of its own.
    watched.type_into(note, "Later\n");
    assert_eq!(watched.runs(), 1);
    watched.later(120);
    assert_eq!(watched.runs(), 2);
}

/// Closing the note says you're done.
#[test]
fn closing_a_note_starts_its_run() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    watched.type_into(note, "More\n");
    assert_eq!(watched.runs(), 0);
    watched.app.close_tab(note);
    settle(&mut watched.app);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 1);
    assert_eq!(watched.runs(), 1);
}

/// What another app writes counts after 5 seconds, also while you write in
/// another note, and also in a note that's open but that you left alone.
#[test]
fn another_apps_file_starts_its_run_while_you_write() {
    let notes = [(LEAD, "Hello\n"), ("Inbox/Open.md", "Open\n")];
    let mut watched = Watched::with(&notes, says_done());
    // The platform may still report the notes the fixture made, so they
    // get their runs first.
    watched.report(&[LEAD, "Inbox/Open.md"]);
    assert_eq!(watched.runs(), 2);
    watched.open("Inbox/Open.md");
    let note = watched.open(LEAD);
    watched.type_into(note, "More\n");
    watched.write("Inbox/Transcript.md", "Said\n");
    watched.report(&["Inbox/Transcript.md"]);
    watched.later(5);
    watched.app.check_orbs();
    assert_eq!(watched.runs(), 3);

    watched.write("Inbox/Open.md", "Another app's\n");
    watched.report(&["Inbox/Open.md"]);
    assert_eq!(watched.runs(), 4);
}

/// A new note gets its name while you write in it.
#[test]
fn renaming_the_note_you_write_in_starts_one_run() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    watched.type_into(note, "More\n");
    watched.app.rename_note(note, "Won");
    settle(&mut watched.app);
    assert!(watched.fixture.exists("Inbox/Won.md"));
    watched.report(&[LEAD, "Inbox/Won.md"]);
    assert_eq!(watched.runs(), 0);
    watched.app.close_tab(note);
    settle(&mut watched.app);
    assert_eq!(watched.runs(), 1);
    watched.later(120);
    assert_eq!(watched.runs(), 1);
}

/// Quitting right after you write closes the note too: the run starts at
/// the next launch.
#[test]
fn quitting_right_after_you_write_keeps_the_run() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    let text = "Hello\nMore\n";
    watched.app.edit_note(note, 1, text, Instant::now());
    watched.app.save_note_now(note);
    settle(&mut watched.app);
    let mut watched = watched.restart();
    assert_eq!(watched.runs(), 1);
    // Once is enough, however often Noura opens.
    let mut watched = watched.restart();
    assert_eq!(watched.runs(), 1);
}

/// Another process can hold up the last save until after Noura noted what
/// waits. Its change still starts the run.
#[test]
fn quitting_before_the_save_lands_keeps_the_run() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    let writes = hold_writes(&watched.fixture, &watched.app);
    watched
        .app
        .edit_note(note, 1, "Hello\nMore\n", Instant::now());
    watched.app.save_note_now(note);
    let other = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        drop(writes);
    });
    let mut watched = watched.restart();
    other.join().unwrap();
    assert_eq!(watched.fixture.read(LEAD), b"Hello\nMore\n");
    assert_eq!(watched.runs(), 1);
}

/// A computer that sleeps between your last word and the 2 minutes keeps
/// the change, however long it sleeps.
#[test]
fn a_change_outlasts_a_night_asleep() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let note = watched.open(LEAD);
    watched.type_into(note, "More\n");
    watched.later(10 * 60 * 60);
    assert_eq!(watched.runs(), 1);
}

/// Another person's typing in a note in live editing reaches this device
/// as one file change after another. It's one change too, once they stop.
#[test]
fn another_devices_typing_starts_one_run_once_it_stops() {
    let mut watched = Watched::new(says_done());
    for line in 0..5 {
        watched.write(LEAD, format!("Line {line}\n"));
        let engine = watched.app.workspace_engine().unwrap();
        engine.note_synced_typing(LEAD).unwrap();
        watched.report(&[LEAD]);
        watched.later(60);
        watched.app.check_orbs();
        assert_eq!(watched.started(), 0);
    }
    watched.later(60);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 1);
    assert_eq!(watched.runs(), 1);

    // A file it sends whole, such as a transcript, waits 5 seconds.
    watched.write("Inbox/Transcript.md", "Said\n");
    watched.report(&["Inbox/Transcript.md"]);
    assert_eq!(watched.runs(), 2);
}

/// A plugin saves the notes it makes itself, such as a transcript, so
/// nobody types in them, and they wait 5 seconds.
#[test]
fn a_file_noura_writes_itself_waits_5_seconds() {
    let mut watched = Watched::new(says_done());
    let engine = watched.app.workspace_engine().unwrap();
    engine.create_file("Inbox/Standup.wav", b"RIFF").unwrap();
    watched.app.check_orbs();
    watched.later(4);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 0);
    watched.later(1);
    watched.app.check_orbs();
    assert_eq!(watched.started(), 1);
    assert_eq!(watched.runs(), 1);
}

/// What changes while the Orbs plugin is off is no news once it's back.
#[test]
fn a_change_while_orbs_are_off_starts_no_run_later() {
    let mut watched = Watched::new(says_done());
    let orbs = |on| app_core::PluginAction::SetEnabled(on);
    watched.app.act_on_plugin("orbs", orbs(false));
    let engine = watched.app.workspace_engine().unwrap();
    engine.create_file("Inbox/Off.txt", b"Off").unwrap();
    watched.app.check_orbs();
    watched.app.act_on_plugin("orbs", orbs(true));
    assert_eq!(watched.runs(), 0);
    engine.create_file("Inbox/On.txt", b"On").unwrap();
    assert_eq!(watched.runs(), 1);
}

/// The same while Noura holds the Orbs because you were away.
#[test]
fn a_change_while_orbs_are_held_starts_no_run_later() {
    let mut watched = Watched::new(says_done());
    watched.later(8 * 24 * 60 * 60);
    watched.app.check_orbs();
    assert!(watched.app.orbs_held());
    let engine = watched.app.workspace_engine().unwrap();
    engine.create_file("Inbox/Held.txt", b"Held").unwrap();
    watched.app.check_orbs();
    watched.app.keep_orbs_running(true).unwrap();
    assert_eq!(watched.runs(), 0);
    engine.create_file("Inbox/Back.txt", b"Back").unwrap();
    assert_eq!(watched.runs(), 1);
}

/// A change that waits when you open another workspace has its run once
/// you come back, and starts nothing in the other one.
#[test]
fn a_change_waits_while_another_workspace_is_open() {
    let mut watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let home = watched.fixture.root.clone();
    let note = watched.open(LEAD);
    watched.type_into(note, "More\n");
    let other = watched.fixture.outside().join("Other");
    std::fs::create_dir_all(other.join("Inbox")).unwrap();
    std::fs::write(other.join(LEAD), "Another workspace's\n").unwrap();
    watched.app.create_workspace(other.clone());
    settle(&mut watched.app);
    watched.app.check_orbs();
    let shown = watched.app.workspace_engine().unwrap().root().to_owned();
    assert_eq!(
        shown,
        other.canonicalize().unwrap(),
        "notice {:?}, still leaving: {}",
        watched.app.notice().map(|notice| &notice.message),
        watched.app.is_leaving()
    );
    assert!(
        watched
            .app
            .orbs()
            .is_ok_and(|orbs| orbs.iter().all(|orb| orb.id != MEETINGS))
    );

    watched.app.open_folder(home);
    settle(&mut watched.app);
    assert_eq!(watched.runs(), 1);
}

/// Quitting from the first-run dialog has nothing to keep, and leaves the
/// changes that wait in a workspace alone.
#[test]
fn quitting_with_no_workspace_open_keeps_what_waits_elsewhere() {
    let watched = Watched::with(&[(LEAD, "Hello\n")], says_done());
    let Watched {
        fixture,
        system,
        mut app,
    } = watched;
    app.note_watched_files(&[LEAD.to_owned()]);
    drop(app);
    let app_data = fixture.app_data.path();
    let waiting = app_data.join("ai/orb-watches.json");
    // The workspaces where the note waits. A check still under way as Noura
    // quits may drop other files from the list, which no Orb watches, such
    // as a folder the platform reported late.
    let note_waits_in = || -> Vec<String> {
        let bytes = std::fs::read(&waiting).unwrap();
        let lists: std::collections::BTreeMap<String, Vec<String>> =
            serde_json::from_slice(&bytes).unwrap();
        for paths in lists.values() {
            assert!(paths.iter().any(|path| path == LEAD), "{lists:?}");
        }
        lists.into_keys().collect()
    };
    let before = note_waits_in();
    assert_eq!(before.len(), 1);
    std::fs::remove_file(app_data.join("recent-workspaces.json")).unwrap();
    app = App::launch_with(app_data, system);
    settle(&mut app);
    assert!(app.workspace_engine().is_none());
    drop(app);
    assert_eq!(note_waits_in(), before);
}
