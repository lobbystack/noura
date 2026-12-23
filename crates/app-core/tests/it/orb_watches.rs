//! `watch <glob>` triggers: one change to a file starts one run, however
//! late, often or in pieces its reports come, and each later change starts
//! its own. The tests hand Noura the reports, so none waits for the
//! platform's.

use std::{sync::Arc, time::Duration};

use app_core::{AiOrbState, App};
use serde_json::json;

use crate::support::{
    FakeSystem, Fixture, ai,
    orbs::{self, MEETINGS, Reply, Scripted},
};

const LEAD: &str = "Inbox/Lead.md";

struct Watched {
    fixture: Fixture,
    system: Arc<FakeSystem>,
    app: App,
}

impl Watched {
    fn new(provider: Arc<Scripted>) -> Self {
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
        let refs: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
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
    let Watched {
        fixture,
        system,
        app,
    } = watched;
    drop(app);
    let app = open(&fixture, &system, says_done());
    let mut watched = Watched {
        fixture,
        system,
        app,
    };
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
