//! Seam 1: the tree operations reach the change stream as Noura's own
//! changes, never as changes from outside, while a watcher reports them as
//! it reports any change to the folder. The tests stand in for the
//! platform's watcher, which can hold its reports back for minutes while
//! the disk is busy. `outside_changes` waits for the platform's own.

use crate::support;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime},
};

use app_core::{App, Change, Origin, SearchQuery, WatchFault};
use local_core::WorkspaceEngine;
use support::{FakeSystem, Fixture, document, note, rows, select};

const PLAN_ID: &str = "01jbcdefghjkmnpqrstvwxyz00";
const SPEC_ID: &str = "01jbcdefghjkmnpqrstvwxyz01";

/// How long a test waits for the change stream before it fails.
const PATIENCE: Duration = Duration::from_secs(15);

/// What the disk shows at each path in the workspace.
type Sight = BTreeMap<PathBuf, (bool, u64, Option<SystemTime>)>;

fn look(folder: &Path, sight: &mut Sight) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let path = entry.path();
        if metadata.is_dir() {
            look(&path, sight);
        }
        let shows = (metadata.is_dir(), metadata.len(), metadata.modified().ok());
        sight.insert(path, shows);
    }
}

/// Stands in for the platform's watcher: it reports every path whose file
/// or folder changed, and the folder that holds it, as it finds them, so
/// also in the middle of a change.
struct Platform {
    engine: Arc<WorkspaceEngine>,
    /// What the disk showed last, and the paths reported since the last
    /// [`Self::report_again`].
    known: Mutex<(Sight, BTreeSet<PathBuf>)>,
}

impl Platform {
    fn new(engine: Arc<WorkspaceEngine>) -> Self {
        let mut sight = Sight::new();
        look(engine.root(), &mut sight);
        Self {
            engine,
            known: Mutex::new((sight, BTreeSet::new())),
        }
    }

    fn report_changes(&self) {
        let mut known = self.known.lock().unwrap();
        let mut now = Sight::new();
        look(self.engine.root(), &mut now);
        let paths: BTreeSet<&PathBuf> = known.0.keys().chain(now.keys()).collect();
        let changed: BTreeSet<PathBuf> = paths
            .into_iter()
            .filter(|path| known.0.get(*path) != now.get(*path))
            .flat_map(|path| [path.clone(), path.parent().unwrap().to_owned()])
            .collect();
        for path in &changed {
            self.engine.report_watch_event(vec![path.clone()]);
        }
        *known = (now, &known.1 | &changed);
    }

    /// Report everything that changed since the last time once more, path
    /// by path and then together, as a slow platform does.
    fn report_again(&self) {
        self.report_changes();
        let changed = std::mem::take(&mut self.known.lock().unwrap().1);
        assert!(!changed.is_empty(), "the change reached no file");
        for path in &changed {
            self.engine.report_watch_event(vec![path.clone()]);
        }
        self.published();
        self.engine
            .report_watch_event(changed.into_iter().collect());
        self.published();
    }

    /// Wait until the watch thread published what it was told so far. It
    /// publishes between two polls, so the second one starts after that.
    fn published(&self) {
        for _ in 0..2 {
            assert!(
                self.engine.wait_for_watch_poll(Duration::from_secs(60)),
                "the watch thread stopped"
            );
        }
    }
}

/// Keeps a [`Platform`] reporting until the test ends.
struct Reporting {
    platform: Arc<Platform>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Reporting {
    fn start(engine: Arc<WorkspaceEngine>) -> Self {
        let platform = Arc::new(Platform::new(engine));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (platform, stop) = (platform.clone(), stop.clone());
            move || {
                while !stop.load(Ordering::SeqCst) {
                    platform.report_changes();
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        });
        Self {
            platform,
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Reporting {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

/// An app with a workspace open and every change it announces.
struct Live {
    reporting: Reporting,
    fixture: Fixture,
    app: App,
    changes: Receiver<Change>,
    seen: Vec<Change>,
}

impl Live {
    fn open(files: &[(&str, &[u8])]) -> Self {
        Self::open_with(files, FakeSystem::new())
    }

    fn open_with(files: &[(&str, &[u8])], system: Arc<FakeSystem>) -> Self {
        let fixture = Fixture::new(files);
        let app = fixture.app_with(system);
        let (sender, changes) = channel();
        app.subscribe(move |change| {
            let _ = sender.send(change);
        });
        // The platform's own reports, also late ones of the files the
        // fixture wrote, belong to no test.
        app.workspace()
            .unwrap()
            .force_watch_fault(WatchFault::Silent);
        let reporting = Reporting::start(app.workspace_engine().unwrap());
        reporting.platform.published();
        let mut live = Self {
            reporting,
            fixture,
            app,
            changes,
            seen: Vec::new(),
        };
        live.hear();
        live.seen.clear();
        live
    }

    /// Wait on the change stream, polling after each change, until Noura's
    /// change arrives and `done` holds for the view state. Then report the
    /// change again and check that nothing came from outside.
    fn expect_own_change(&mut self, what: &str, done: impl Fn(&mut App) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.app.poll();
            self.seen.extend(self.changes.try_iter());
            if self.seen.contains(&Change::Files(Origin::Noura)) && done(&mut self.app) {
                break;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "timed out waiting for {what} as Noura's own change: {:?}",
                self.seen
            );
            if let Ok(change) = self.changes.recv_timeout(left) {
                self.seen.push(change);
            }
        }
        self.reporting.platform.report_again();
        self.hear();
        assert!(
            !self.seen.contains(&Change::Files(Origin::Outside)),
            "{what} read as a change from outside: {:?}",
            self.seen
        );
        assert!(done(&mut self.app), "{what} no longer shows after settling");
        assert_eq!(self.app.problems(), [], "after {what}");
        self.seen.clear();
    }

    /// Record the changes the watch thread published.
    fn hear(&mut self) {
        self.app.poll();
        self.seen.extend(self.changes.try_iter());
    }
}

/// Whether the tree holds the item at `relative_path`. It opens the
/// folders above the item.
fn shows(app: &mut App, relative_path: &str) -> bool {
    app.tree_mut().unwrap().select(relative_path)
}

#[test]
fn a_new_folder_is_noura_s_own_change() {
    let mut live = Live::open(&[("Plan.md", &note(PLAN_ID, "Plan\n"))]);

    live.app.new_folder(Some(""));

    live.expect_own_change("the new folder", |app| rows(app) == ["Untitled", "Plan"]);
}

#[test]
fn renaming_a_note_a_picture_and_a_folder_is_noura_s_own_change() {
    let mut live = Live::open(&[
        ("Plan.md", &note(PLAN_ID, "Plan\n")),
        ("cat.jpg", b"jpg"),
        ("Docs/Spec.md", &note(SPEC_ID, "Spec\n")),
    ]);

    live.app.start_rename("Plan.md");
    live.app.commit_rename("Roadmap");
    live.expect_own_change("the renamed note", |app| shows(app, "Roadmap.md"));
    live.app.start_rename("cat.jpg");
    live.app.commit_rename("kitten.jpg");
    live.expect_own_change("the renamed picture", |app| shows(app, "kitten.jpg"));
    live.app.start_rename("Docs");
    live.app.commit_rename("Notes");
    live.expect_own_change("the renamed folder", |app| shows(app, "Notes/Spec.md"));
}

/// On a case-insensitive volume the old and new names name one file.
#[test]
fn a_case_only_rename_is_noura_s_own_change() {
    let mut live = Live::open(&[
        ("Plan.md", &note(PLAN_ID, "Plan\n")),
        ("Docs/Spec.md", &note(SPEC_ID, "Spec\n")),
    ]);

    live.app.start_rename("Plan.md");
    live.app.commit_rename("plan");
    live.expect_own_change("the renamed note", |app| shows(app, "plan.md"));
    live.app.start_rename("Docs");
    live.app.commit_rename("docs");
    live.expect_own_change("the renamed folder", |app| shows(app, "docs/Spec.md"));
}

#[test]
fn moving_files_and_a_folder_into_another_folder_is_noura_s_own_change() {
    let mut live = Live::open(&[
        ("Plan.md", &note(PLAN_ID, "Plan\n")),
        ("scan.pdf", b"%PDF-1.7\n"),
        ("Photos/cat.jpg", b"jpg"),
        ("Docs/Spec.md", &note(SPEC_ID, "Spec\n")),
    ]);

    live.app.move_into("Plan.md", "Docs");
    live.expect_own_change("the moved note", |app| shows(app, "Docs/Plan.md"));
    live.app.move_into("scan.pdf", "Docs");
    live.expect_own_change("the moved PDF", |app| shows(app, "Docs/scan.pdf"));
    live.app.move_into("Photos", "Docs");
    live.expect_own_change("the moved folder", |app| shows(app, "Docs/Photos/cat.jpg"));
}

#[test]
fn trashing_a_file_and_a_folder_is_noura_s_own_change() {
    for system in [FakeSystem::new(), FakeSystem::without_trash()] {
        let mut live = Live::open_with(
            &[
                ("Plan.md", &note(PLAN_ID, "Plan\n")),
                ("Docs/Spec.md", &note(SPEC_ID, "Spec\n")),
                ("Docs/cat.jpg", b"jpg"),
            ],
            system,
        );

        live.app.trash("Plan.md");
        live.expect_own_change("the trashed note", |app| rows(app) == ["Docs"]);
        live.app.request_trash("Docs");
        live.app.confirm_trash();
        live.expect_own_change("the trashed folder", |app| rows(app).is_empty());
    }
}

#[test]
fn duplicating_a_note_and_a_picture_is_noura_s_own_change() {
    let mut live = Live::open(&[("Plan.md", &note(PLAN_ID, "Plan\n")), ("cat.jpg", b"jpg")]);

    live.app.duplicate("Plan.md");
    live.expect_own_change("the note's copy", |app| shows(app, "Plan 1.md"));
    live.app.duplicate("cat.jpg");
    live.expect_own_change("the picture's copy", |app| shows(app, "cat 1.jpg"));
}

#[test]
fn importing_files_and_folders_is_noura_s_own_change() {
    let mut live = Live::open(&[("Docs/Spec.md", &note(SPEC_ID, "Spec\n"))]);
    let outside = live.fixture.outside();
    std::fs::write(outside.join("scan.pdf"), b"%PDF-1.7\n").unwrap();
    std::fs::create_dir(outside.join("Album")).unwrap();
    std::fs::write(outside.join("Album/dog.jpg"), b"dog").unwrap();
    std::fs::write(outside.join("Album/Idea.md"), b"# Idea\n").unwrap();
    // A copy of a note the workspace holds gets a new ID.
    std::fs::write(outside.join("Spec.md"), note(SPEC_ID, "Spec\n")).unwrap();
    select(&mut live.app, "Docs/Spec.md");

    live.app
        .workspace()
        .unwrap()
        .import(
            &[
                outside.join("scan.pdf"),
                outside.join("Album"),
                outside.join("Spec.md"),
            ],
            "Docs",
        )
        .unwrap();

    live.expect_own_change("the imported files", |app| {
        [
            "Docs/scan.pdf",
            "Docs/Album/dog.jpg",
            "Docs/Album/Idea.md",
            "Docs/Spec 1.md",
        ]
        .iter()
        .all(|path| shows(app, path))
    });
}

/// The workspace paths that search finds for `query`.
fn found(app: &App, query: &str) -> Vec<String> {
    app.workspace()
        .unwrap()
        .search(&SearchQuery {
            text: query.to_owned(),
            ..SearchQuery::default()
        })
        .unwrap()
        .into_iter()
        .map(|hit| hit.relative_path)
        .collect()
}

/// A new ignore pattern takes an indexed note out of the tree and search,
/// and Noura indexes the workspace again for it.
#[test]
fn editing_the_ignored_files_list_is_noura_s_own_change() {
    let mut live = Live::open(&[
        ("Plan.md", &note(PLAN_ID, "Plan\n\nzucchini\n")),
        ("drafts/Idea.md", &note(SPEC_ID, "Idea\n\nzucchini\n")),
    ]);
    live.app.open_ignored_files();

    assert!(live.app.add_ignored("drafts/"));
    live.expect_own_change("the new pattern", |app| {
        rows(app) == ["Plan"] && found(app, "zucchini") == ["Plan.md"]
    });
    assert!(live.app.remove_ignored("drafts/"));
    live.expect_own_change("the removed pattern", |app| {
        shows(app, "drafts/Idea.md") && found(app, "zucchini").len() == 2
    });
}

/// The watch thread lists the workspace after each change. A listing that
/// arrives after a later change already shows must not undo it.
#[test]
fn a_listing_from_before_the_last_change_never_undoes_it() {
    let mut live = Live::open(&[]);

    live.app.new_note(Some(""));
    // The watch thread lists the new note before the app looks.
    live.reporting.platform.published();
    live.app.start_rename("Untitled.md");
    live.app.commit_rename("Roadmap");
    live.app.poll();

    assert_eq!(rows(&live.app), ["Roadmap"]);
    assert_eq!(document(&live.app).as_deref(), Some("Roadmap.md"));
    live.expect_own_change("the renamed note", |app| {
        rows(app) == ["Roadmap"] && document(app).as_deref() == Some("Roadmap.md")
    });
}
