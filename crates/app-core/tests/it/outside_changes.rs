//! Seam 1: files that other apps change on disk reach the open workspace's
//! view state through `app-core`'s change stream, with no action from you.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant},
};

use app_core::{
    App, Change, DropSpot, NoSystem, OpenAs, Origin, Rescans, SPRING_OPEN_DELAY, Screen,
    SearchQuery, WatchFault, Workspace,
};

/// How long a test waits for the change stream before it fails.
const PATIENCE: Duration = Duration::from_secs(15);

/// An app with a workspace open and every change it announces.
struct Live {
    app: App,
    changes: Receiver<Change>,
    seen: Vec<Change>,
    folder: PathBuf,
    _app_data: tempfile::TempDir,
    _parent: tempfile::TempDir,
}

impl Live {
    /// Open `files` as a workspace with the default rescan intervals.
    fn open(files: &[(&str, &str)]) -> Self {
        Self::open_with(files, Rescans::default())
    }

    fn open_with(files: &[(&str, &str)], rescans: Rescans) -> Self {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        std::fs::create_dir(&folder).unwrap();
        for (relative, text) in files {
            write(&folder, relative, text);
        }
        let mut app = App::launch_with_rescans(app_data.path(), Arc::new(NoSystem), rescans);
        let (sender, changes) = channel();
        app.subscribe(move |change| {
            let _ = sender.send(change);
        });
        app.open_folder(folder.clone());
        let mut live = Self {
            app,
            changes,
            seen: Vec::new(),
            folder,
            _app_data: app_data,
            _parent: parent,
        };
        live.wait_until("the workspace opens", |app| {
            !app.is_busy() && app.screen() == &Screen::Workspace
        });
        live.seen.clear();
        live
    }

    /// Wait on the change stream, polling after each change, until `done`
    /// holds for the view state. Only a change wakes the wait, so a view
    /// that updates without announcing it fails the test.
    fn wait_until(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.app.poll();
            self.seen.extend(self.changes.try_iter());
            if done(&self.app) {
                return;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "timed out waiting until {what}");
            if let Ok(change) = self.changes.recv_timeout(left) {
                self.seen.push(change);
            }
        }
    }

    /// Wait on the change stream until `change` arrives, or has.
    fn wait_for(&mut self, change: Change) {
        let deadline = Instant::now() + PATIENCE;
        while !self.seen.contains(&change) {
            self.seen.extend(self.changes.try_iter());
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "timed out waiting for {change:?}");
            if let Ok(heard) = self.changes.recv_timeout(left) {
                self.seen.push(heard);
            }
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.folder.join(relative)
    }

    fn workspace(&self) -> &Workspace {
        self.app.workspace().unwrap()
    }
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The relative paths of the visible rows.
fn rows(app: &App) -> Vec<String> {
    app.tree()
        .map(|tree| {
            tree.rows()
                .iter()
                .map(|row| row.relative_path.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Expand the folder shown at `relative_path`.
fn expand(app: &mut App, relative_path: &str) {
    let tree = app.tree_mut().unwrap();
    let row = tree.find_row(relative_path).unwrap();
    if tree.rows()[row].expanded == Some(false) {
        tree.toggle(row);
    }
}

/// A managed note with a fixed ID.
fn note(id: &str, body: &str) -> String {
    format!("---\nid: {id}\ntype: note\n---\n\n{body}\n")
}

const PLAN_ID: &str = "note_01k00000000000000000000001";
const TASK_ID: &str = "task_01k00000000000000000000002";
const PROJECT_ID: &str = "project_01k00000000000000000000003";

fn task() -> String {
    format!("---\nid: {TASK_ID}\ntype: task\nstatus: todo\n---\n\nShip it.\n")
}

fn project() -> String {
    format!("---\nid: {PROJECT_ID}\ntype: project\nstatus: active\n---\n\nLaunch.\n")
}

/// The path of each object the workspace knows, by ID.
fn objects(app: &App) -> Vec<(String, String)> {
    let mut objects: Vec<(String, String)> = app
        .workspace()
        .unwrap()
        .objects()
        .unwrap()
        .into_iter()
        .map(|object| (object.id, object.relative_path))
        .collect();
    objects.sort();
    objects
}

#[test]
fn a_file_another_app_creates_appears_in_the_tree_marked_as_from_outside() {
    let mut live = Live::open(&[("Existing.md", "# Existing\n")]);

    write(&live.folder, "Fresh.md", "# Fresh\n");

    live.wait_until("the new file shows", |app| {
        rows(app) == ["Existing.md", "Fresh.md"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
    assert!(!live.seen.contains(&Change::Files(Origin::Noura)));
    assert!(live.seen.contains(&Change::Tree));
}

/// Wait on `changes`, polling `app` after each change, until `done` holds
/// for its view state and the changes heard.
fn wait_for(
    app: &mut App,
    changes: &Receiver<Change>,
    what: &str,
    done: impl Fn(&App, &[Change]) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    let mut seen = Vec::new();
    loop {
        app.poll();
        seen.extend(changes.try_iter());
        if done(app, &seen) {
            return;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(!left.is_zero(), "timed out waiting until {what}");
        if let Ok(change) = changes.recv_timeout(left) {
            seen.push(change);
        }
    }
}

/// The windows share one watch thread: every window shows another app's
/// change and hears that it came from outside, and the windows left keep
/// showing changes once the window that opened the workspace is gone.
#[test]
fn every_window_shows_outside_changes_after_the_first_window_goes() {
    let mut live = Live::open(&[("Existing.md", "# Existing\n")]);
    let mut second = live.app.new_window().unwrap();
    let (sender, changes) = channel();
    second.subscribe(move |change| {
        let _ = sender.send(change);
    });

    write(&live.folder, "Fresh.md", "# Fresh\n");
    live.wait_until("the first window shows the new file", |app| {
        rows(app) == ["Existing.md", "Fresh.md"]
    });
    // The session shows a listing a moment before it tells the windows
    // who made it, so a window can show the row first.
    wait_for(
        &mut second,
        &changes,
        "the second window shows the new file and hears it came from outside",
        |app, heard| {
            rows(app) == ["Existing.md", "Fresh.md"]
                && heard.contains(&Change::Files(Origin::Outside))
        },
    );

    let Live {
        app: first,
        folder,
        _app_data,
        _parent,
        ..
    } = live;
    drop(first);
    write(&folder, "Later.md", "# Later\n");
    wait_for(
        &mut second,
        &changes,
        "the second window shows the later file and hears it came from outside",
        |app, heard| {
            rows(app) == ["Existing.md", "Fresh.md", "Later.md"]
                && heard.contains(&Change::Files(Origin::Outside))
        },
    );
}

/// Another app's change reaches the tree while you name a new folder, and
/// the name field stays open.
#[test]
fn an_outside_change_leaves_a_new_folder_s_name_field_open() {
    let mut live = Live::open(&[("Existing.md", "# Existing\n")]);
    live.app.new_folder(Some(""));
    let renaming = |app: &App| app.renaming().map(|rename| rename.relative_path.clone());
    assert_eq!(renaming(&live.app).as_deref(), Some("Untitled"));

    write(&live.folder, "Fresh.md", "# Fresh\n");
    live.wait_until("the new file shows", |app| {
        rows(app) == ["Untitled", "Existing.md", "Fresh.md"]
    });

    assert_eq!(renaming(&live.app).as_deref(), Some("Untitled"));
}

#[test]
fn renames_moves_and_deletes_by_another_app_reach_the_tree_and_keep_open_folders_open() {
    let mut live = Live::open(&[
        ("A.md", "# A\n"),
        ("B.md", "# B\n"),
        ("Old.md", "# Old\n"),
        ("Docs/C.md", "# C\n"),
    ]);
    expand(&mut live.app, "Docs");

    std::fs::rename(live.path("A.md"), live.path("Renamed.md")).unwrap();
    std::fs::rename(live.path("B.md"), live.path("Docs/B.md")).unwrap();
    std::fs::remove_file(live.path("Old.md")).unwrap();

    live.wait_until("the tree shows the moves", |app| {
        rows(app) == ["Docs", "Docs/B.md", "Docs/C.md", "Renamed.md"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
}

#[test]
fn the_open_document_follows_a_note_another_app_moves_and_closes_once_it_is_deleted() {
    let mut live = Live::open(&[("Plan.md", &note(PLAN_ID, "The plan."))]);
    live.app.open_file("Plan.md", OpenAs::Kept);

    std::fs::create_dir(live.path("Archive")).unwrap();
    std::fs::rename(live.path("Plan.md"), live.path("Archive/Plan 2026.md")).unwrap();

    live.wait_until("the document follows the note", |app| {
        app.document()
            .is_some_and(|file| file.relative_path == "Archive/Plan 2026.md")
    });
    assert_eq!(live.app.document().unwrap().name, "Plan 2026");
    assert!(live.seen.contains(&Change::Document));

    std::fs::remove_file(live.path("Archive/Plan 2026.md")).unwrap();

    live.wait_until("the document closes", |app| app.document().is_none());
}

#[test]
fn a_plain_file_that_another_app_renames_closes_in_the_document_area() {
    let mut live = Live::open(&[("Loose.md", "# Loose\n")]);
    live.app.open_file("Loose.md", OpenAs::Kept);

    std::fs::rename(live.path("Loose.md"), live.path("Elsewhere.md")).unwrap();

    live.wait_until("the document closes", |app| app.document().is_none());
    assert_eq!(rows(&live.app), ["Elsewhere.md"]);
}

/// Whether the folder at `relative_path` shows its contents.
fn is_open(app: &App, relative_path: &str) -> bool {
    let tree = app.tree().unwrap();
    let row = tree.find_row(relative_path).unwrap();
    tree.rows()[row].expanded == Some(true)
}

/// Rest a drag of `dragged` on the closed folder `folder` until it opens.
fn drag_until_open(app: &mut App, dragged: &str, folder: &str) {
    let row = |app: &App, path: &str| app.tree().unwrap().find_row(path).unwrap();
    app.start_tree_drag(row(app, dragged));
    let start = Instant::now();
    let over = DropSpot::Row(row(app, folder));
    app.drag_tree_over(over, start);
    app.drag_tree_over(over, start + SPRING_OPEN_DELAY);
    assert!(is_open(app, folder));
}

#[test]
fn a_drag_goes_on_while_another_app_changes_files() {
    let mut live = Live::open(&[
        ("Plan.md", "# Plan\n"),
        ("Docs/Spec.md", "# Spec\n"),
        ("Archive/Old.md", "# Old\n"),
    ]);
    drag_until_open(&mut live.app, "Plan.md", "Docs");
    let archive = live.app.tree().unwrap().find_row("Archive").unwrap();
    let resting = Instant::now();
    live.app.drag_tree_over(DropSpot::Row(archive), resting);

    // A new folder at the top moves every row down one.
    write(&live.folder, "About/Team.md", "# Team\n");
    live.wait_until("the new folder shows", |app| {
        rows(app).contains(&"About".to_owned())
    });

    let tree = live.app.tree().unwrap();
    assert_eq!(tree.dragging(), Some("Plan.md"));
    assert_eq!(tree.drop_target(), Some("Archive"));
    assert_eq!(tree.spring_open_at(), Some(resting + SPRING_OPEN_DELAY));
    assert!(is_open(&live.app, "Docs"));
    let archive = tree.find_row("Archive").unwrap();
    assert_eq!(archive, 1);
    live.app
        .drag_tree_over(DropSpot::Row(archive), Instant::now());
    live.app.finish_tree_drag();
    assert!(live.path("Archive/Plan.md").is_file());
    assert!(!live.path("Plan.md").exists());
    // The folder the drag opened closes again.
    assert!(!is_open(&live.app, "Docs"));
}

#[test]
fn a_drag_stops_when_another_app_deletes_the_dragged_file() {
    let mut live = Live::open(&[("Plan.md", "# Plan\n"), ("Docs/Spec.md", "# Spec\n")]);
    drag_until_open(&mut live.app, "Plan.md", "Docs");

    std::fs::remove_file(live.path("Plan.md")).unwrap();
    live.wait_until("the file leaves the tree", |app| {
        !rows(app).contains(&"Plan.md".to_owned())
    });

    assert_eq!(live.app.tree().unwrap().dragging(), None);
    assert!(!is_open(&live.app, "Docs"));
    live.app.finish_tree_drag();
    assert_eq!(rows(&live.app), ["Docs"]);
}

/// Intervals so long that no rescan runs during a test unless the test
/// shortens one of them.
const NO_RESCANS: Rescans = Rescans {
    periodic: Duration::from_secs(3600),
    without_watcher: Duration::from_secs(3600),
};

#[test]
fn without_the_native_watcher_full_rescans_find_outside_changes() {
    let mut live = Live::open_with(
        &[("A.md", "# A\n")],
        Rescans {
            without_watcher: Duration::from_millis(50),
            ..NO_RESCANS
        },
    );
    live.workspace().force_watch_fault(WatchFault::Unavailable);

    write(&live.folder, "Fresh.md", "# Fresh\n");
    write(&live.folder, "Scan.pdf", "%PDF-1.7\n");
    std::fs::remove_file(live.path("A.md")).unwrap();

    live.wait_until("a rescan finds the changes", |app| {
        rows(app) == ["Fresh.md", "Scan.pdf"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
}

#[test]
fn after_the_watcher_overflows_a_full_rescan_finds_the_lost_changes() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Overflow);

    write(&live.folder, "Fresh.md", "# Fresh\n");
    write(&live.folder, "Scan.pdf", "%PDF-1.7\n");
    std::fs::remove_file(live.path("A.md")).unwrap();

    live.wait_until("a rescan finds the changes", |app| {
        rows(app) == ["Fresh.md", "Scan.pdf"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
}

/// A folder or a picture has no index entry, so the rescan after lost
/// events changes nothing in the index, and the view lists the files again
/// all the same.
#[test]
fn after_the_watcher_overflows_a_new_folder_and_picture_show_up() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Overflow);

    std::fs::create_dir(live.path("Photos")).unwrap();
    write(&live.folder, "Photos/cat.jpg", "jpg");

    live.wait_until("a rescan finds the changes", |app| {
        rows(app) == ["Photos", "A.md"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
}

#[test]
fn when_the_platform_asks_for_a_rescan_a_full_rescan_finds_the_changes() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    // The watcher reports nothing on its own, as when the platform dropped
    // its events and only says to rescan.
    live.workspace().force_watch_fault(WatchFault::Silent);

    write(&live.folder, "Fresh.md", "# Fresh\n");
    write(&live.folder, "Scan.pdf", "%PDF-1.7\n");
    std::fs::remove_file(live.path("A.md")).unwrap();
    live.workspace().inject_watch_rescan_request();

    live.wait_until("a rescan finds the changes", |app| {
        rows(app) == ["Fresh.md", "Scan.pdf"]
    });
    assert!(live.seen.contains(&Change::Files(Origin::Outside)));
}

#[test]
fn the_periodic_rescan_finds_a_change_the_watcher_missed() {
    let periodic = Duration::from_secs(3);
    let mut live = Live::open_with(
        &[("A.md", "# A\n")],
        Rescans {
            periodic,
            ..NO_RESCANS
        },
    );
    live.workspace().force_watch_fault(WatchFault::Silent);
    let written = Instant::now();

    write(&live.folder, "Missed.md", "# Missed\n");
    std::thread::sleep(Duration::from_millis(300));
    live.app.poll();
    assert_eq!(rows(&live.app), ["A.md"], "the silent watcher reported it");

    live.wait_until("the periodic rescan finds it", |app| {
        rows(app) == ["A.md", "Missed.md"]
    });
    assert!(written.elapsed() < periodic + PATIENCE);
}

/// The platform can report a change a moment late, after a test silenced
/// the watcher. Silencing it applies that report first, so its walk can't
/// find what the test changes next.
#[test]
fn a_report_the_watcher_heard_before_it_went_silent_finds_nothing_after() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    write(&live.folder, "Late.md", "# Late\n");
    live.workspace().inject_watch_event(&["Late.md"]);
    live.workspace().force_watch_fault(WatchFault::Silent);

    write(&live.folder, "Missed.md", "# Missed\n");
    std::thread::sleep(Duration::from_millis(300));
    live.app.poll();

    assert_eq!(rows(&live.app), ["A.md", "Late.md"]);
}

#[test]
fn another_app_undoing_a_rename_noura_just_made_reaches_the_tree() {
    let mut live = Live::open_with(
        &[("Photo.png", "png")],
        Rescans {
            periodic: Duration::from_millis(300),
            ..NO_RESCANS
        },
    );
    // Only the periodic rescan finds what the other app does.
    live.workspace().force_watch_fault(WatchFault::Silent);

    live.app.start_rename("Photo.png");
    assert!(live.app.commit_rename("Picture.png"));
    assert_eq!(rows(&live.app), ["Picture.png"]);
    // Another app puts the old name back before the watch thread lists the
    // files, so its next listing matches the one before the rename.
    std::fs::rename(live.path("Picture.png"), live.path("Photo.png")).unwrap();

    // The window's own listing after the rename can already show the old
    // name, and then nothing new reaches the views from another app.
    live.wait_until("the tree shows the old name again", |app| {
        rows(app) == ["Photo.png"]
    });
    // Later rescans leave the view as it is.
    std::thread::sleep(Duration::from_millis(700));
    live.app.poll();
    assert_eq!(rows(&live.app), ["Photo.png"]);
}

#[test]
fn a_note_task_or_project_another_app_moves_keeps_its_id_whatever_order_the_events_arrive_in() {
    let mut live = Live::open_with(
        &[
            ("Plan.md", &note(PLAN_ID, "The plan.")),
            ("Ship.md", &task()),
            ("Launch.md", &project()),
        ],
        NO_RESCANS,
    );
    // The test delivers each move's events itself, in the order it chooses.
    live.workspace().force_watch_fault(WatchFault::Silent);
    // (ID, from, to, batches of "old" and "new" events)
    let moves: [(&str, &str, &str, &[&[&str]]); 4] = [
        (PLAN_ID, "Plan.md", "Notes/Plan.md", &[&["new"], &["old"]]),
        (
            TASK_ID,
            "Ship.md",
            "Tasks/Ship it.md",
            &[&["old"], &["new"]],
        ),
        (
            PROJECT_ID,
            "Launch.md",
            "Projects/Launch.md",
            &[&["new", "old"]],
        ),
        (
            PLAN_ID,
            "Notes/Plan.md",
            "Plan again.md",
            &[&["old", "new"]],
        ),
    ];
    let mut expected = vec![
        (PLAN_ID.to_owned(), "Plan.md".to_owned()),
        (PROJECT_ID.to_owned(), "Launch.md".to_owned()),
        (TASK_ID.to_owned(), "Ship.md".to_owned()),
    ];
    let mut batch_number = 0;
    for (id, from, to, batches) in moves {
        let destination = live.path(to);
        std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
        std::fs::rename(live.path(from), destination).unwrap();
        for batch in batches {
            // A new file in each batch shows when the batch has landed.
            batch_number += 1;
            let marker = format!("Marker {batch_number}.txt");
            write(&live.folder, &marker, "");
            let mut paths: Vec<&str> = batch
                .iter()
                .map(|event| if *event == "old" { from } else { to })
                .collect();
            paths.push(&marker);
            live.workspace().inject_watch_event(&paths);
            live.wait_until("the batch lands", |app| rows(app).contains(&marker));
            for (known, path) in &mut expected {
                if known == id {
                    *path = to.to_owned();
                }
            }
            assert_eq!(objects(&live.app), expected, "after {batch:?} for {from}");
            let found = live.workspace().find_object(id).unwrap().unwrap();
            assert_eq!(found.relative_path, to);
        }
    }
}

fn identity_problems(app: &App) -> Vec<(Vec<String>, Option<String>)> {
    app.problems()
        .iter()
        .filter(|problem| problem.code == "identity_conflict")
        .map(|problem| (problem.paths.clone(), problem.object_id.clone()))
        .collect()
}

#[test]
fn two_files_that_share_an_id_stay_untouched_and_block_the_id_until_one_loses_it() {
    let original = note(PLAN_ID, "The plan.");
    let mut live = Live::open(&[("Plan.md", &original)]);

    // Another app copies the note, ID and all.
    write(&live.folder, "Plan copy.md", &original);

    live.wait_until("the problem shows", |app| {
        !identity_problems(app).is_empty()
    });
    assert_eq!(
        identity_problems(&live.app),
        [(
            vec!["Plan copy.md".to_owned(), "Plan.md".to_owned()],
            Some(PLAN_ID.to_owned())
        )]
    );
    assert!(live.seen.contains(&Change::Problems));
    let error = live.workspace().find_object(PLAN_ID).unwrap_err();
    assert_eq!(error.code, "identity_conflict");
    assert!(objects(&live.app).is_empty(), "neither copy may win");
    for path in ["Plan.md", "Plan copy.md"] {
        assert_eq!(std::fs::read_to_string(live.path(path)).unwrap(), original);
    }

    // You remove the ID from the copy in another app.
    write(&live.folder, "Plan copy.md", "The plan.\n");

    live.wait_until("the problem goes", |app| identity_problems(app).is_empty());
    let found = live.workspace().find_object(PLAN_ID).unwrap().unwrap();
    assert_eq!(found.relative_path, "Plan.md");
    assert_eq!(
        std::fs::read_to_string(live.path("Plan.md")).unwrap(),
        original
    );
}

/// Whether the tree row at `relative_path` exists and is marked not
/// downloaded.
fn not_downloaded(app: &App, relative_path: &str) -> Option<bool> {
    let tree = app.tree()?;
    let row = tree.find_row(relative_path)?;
    Some(tree.rows()[row].not_downloaded)
}

fn hit_paths(app: &App, query: &str) -> Vec<String> {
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

#[test]
fn a_note_the_cloud_drive_evicts_keeps_its_entry_and_id_until_it_downloads_again() {
    let mut live = Live::open(&[("Journal/today.md", &note(PLAN_ID, "Morning pages."))]);
    expand(&mut live.app, "Journal");

    // iCloud swaps the file for a placeholder named after it. The placeholder
    // comes first, so a rescan never meets a plainly deleted file.
    write(&live.folder, "Journal/.today.md.icloud", "bplist00");
    std::fs::remove_file(live.path("Journal/today.md")).unwrap();

    live.wait_until("the row shows as not downloaded", |app| {
        not_downloaded(app, "Journal/today.md") == Some(true)
    });
    assert_eq!(rows(&live.app), ["Journal", "Journal/today.md"]);
    let found = live.workspace().find_object(PLAN_ID).unwrap().unwrap();
    assert_eq!(found.relative_path, "Journal/today.md");
    assert_eq!(hit_paths(&live.app, "morning"), ["Journal/today.md"]);
    assert!(live.app.problems().is_empty(), "{:?}", live.app.problems());

    live.app.open_file("Journal/today.md", OpenAs::Kept);
    assert_eq!(live.app.document(), None);
    assert_eq!(
        live.app.notice().unwrap().message,
        "This file isn't downloaded yet. Try again once it is."
    );
    // A copy would need the file's content.
    live.app.duplicate("Journal/today.md");
    assert_eq!(
        live.app.notice().unwrap().message,
        "This file isn't downloaded yet. Try again once it is."
    );
    assert!(!live.path("Journal/today 1.md").exists());

    // The download replaces the placeholder with the file.
    write(
        &live.folder,
        "Journal/today.md",
        &note(PLAN_ID, "Evening pages."),
    );
    std::fs::remove_file(live.path("Journal/.today.md.icloud")).unwrap();

    live.wait_until("the downloaded file shows", |app| {
        not_downloaded(app, "Journal/today.md") == Some(false)
            && hit_paths(app, "evening") == ["Journal/today.md"]
    });
    let found = live.workspace().find_object(PLAN_ID).unwrap().unwrap();
    assert_eq!(found.relative_path, "Journal/today.md");
    live.app.open_file("Journal/today.md", OpenAs::Kept);
    assert_eq!(
        live.app.document().map(|file| file.relative_path.as_str()),
        Some("Journal/today.md")
    );
}

#[test]
fn any_file_the_cloud_drive_has_not_downloaded_shows_marked() {
    let mut live = Live::open(&[("Notes.md", "# Notes\n")]);

    write(&live.folder, ".Scan.pdf.icloud", "bplist00");

    live.wait_until("the placeholder shows as its file", |app| {
        not_downloaded(app, "Scan.pdf") == Some(true)
    });
    assert_eq!(rows(&live.app), ["Notes.md", "Scan.pdf"]);

    live.app.duplicate("Scan.pdf");
    assert_eq!(
        live.app.notice().unwrap().message,
        "This file isn't downloaded yet. Try again once it is."
    );
    assert!(!live.path("Scan 1.pdf").exists());
}

#[test]
fn renaming_moving_or_trashing_a_file_that_is_not_downloaded_leaves_it_alone() {
    let mut live = Live::open(&[("Notes.md", "# Notes\n"), ("Docs/A.md", "# A\n")]);
    write(&live.folder, ".Scan.pdf.icloud", "bplist00");
    live.wait_until("the placeholder shows as its file", |app| {
        not_downloaded(app, "Scan.pdf") == Some(true)
    });
    let not_yet = "This file isn't downloaded yet. Try again once it is.";

    live.app.start_rename("Scan.pdf");
    live.app.finish_rename("Scanned");
    assert_eq!(live.app.notice().unwrap().message, not_yet);
    live.app.move_into("Scan.pdf", "Docs");
    assert_eq!(live.app.notice().unwrap().message, not_yet);
    live.app.request_trash("Scan.pdf");
    assert_eq!(live.app.notice().unwrap().message, not_yet);

    assert_eq!(
        std::fs::read(live.path(".Scan.pdf.icloud")).unwrap(),
        b"bplist00"
    );
    for gone in ["Scanned.pdf", ".Scanned.pdf.icloud", "Docs/Scan.pdf"] {
        assert!(!live.path(gone).exists(), "{gone}");
    }
    assert!(!live.path("Docs/.Scan.pdf.icloud").exists());
    let trashed = std::fs::read_dir(live.path(".noura/trash"))
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(trashed, 0);
    assert_eq!(rows(&live.app), ["Docs", "Notes.md", "Scan.pdf"]);
}

#[test]
fn a_listing_after_a_move_the_watcher_missed_keeps_one_object_at_the_new_path() {
    let mut live = Live::open_with(&[("Plan.md", &note(PLAN_ID, "The plan."))], NO_RESCANS);
    // Neither the watcher nor a rescan reports the move.
    live.workspace().force_watch_fault(WatchFault::Silent);
    std::fs::create_dir(live.path("Notes")).unwrap();
    std::fs::rename(live.path("Plan.md"), live.path("Notes/Plan.md")).unwrap();

    // Noura's own change lists the files again, and that listing finds
    // the note at its new path.
    live.app.new_folder(Some(""));
    crate::support::settle(&mut live.app);

    assert!(live.app.problems().is_empty(), "{:?}", live.app.problems());
    let found = live.workspace().find_object(PLAN_ID).unwrap().unwrap();
    assert_eq!(found.relative_path, "Notes/Plan.md");
    assert_eq!(
        objects(&live.app),
        [(PLAN_ID.to_owned(), "Notes/Plan.md".to_owned())]
    );
}

/// Set or clear the attribute a cloud provider gives a file whose content
/// lives only online.
#[cfg(windows)]
fn set_online_only(path: &Path, online_only: bool) {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, SetFileAttributesW,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated path that outlives both calls.
    unsafe {
        let attributes = GetFileAttributesW(wide.as_ptr());
        assert_ne!(attributes, INVALID_FILE_ATTRIBUTES);
        let attributes = if online_only {
            attributes | FILE_ATTRIBUTE_OFFLINE
        } else {
            attributes & !FILE_ATTRIBUTE_OFFLINE
        };
        assert_ne!(SetFileAttributesW(wide.as_ptr(), attributes), 0);
    }
}

#[cfg(windows)]
#[test]
fn a_file_the_cloud_provider_marks_online_only_shows_marked_and_noura_never_reads_it() {
    let mut live = Live::open_with(
        &[
            ("Online.md", &note(PLAN_ID, "Morning pages.")),
            ("Scan.pdf", "%PDF-1.7\n"),
        ],
        NO_RESCANS,
    );
    // The test delivers the watcher's events itself, so nothing reads the
    // new text before the file goes online-only.
    live.workspace().force_watch_fault(WatchFault::Silent);
    write(&live.folder, "Online.md", &note(PLAN_ID, "Evening pages."));
    set_online_only(&live.path("Online.md"), true);
    set_online_only(&live.path("Scan.pdf"), true);
    live.workspace()
        .inject_watch_event(&["Online.md", "Scan.pdf"]);

    live.wait_until("both files show as not downloaded", |app| {
        not_downloaded(app, "Online.md") == Some(true)
            && not_downloaded(app, "Scan.pdf") == Some(true)
    });
    // The index keeps the last text Noura read, and the new text stays unread.
    assert_eq!(hit_paths(&live.app, "morning"), ["Online.md"]);
    assert!(hit_paths(&live.app, "evening").is_empty());
    let found = live.workspace().find_object(PLAN_ID).unwrap().unwrap();
    assert_eq!(found.relative_path, "Online.md");
    live.app.open_file("Online.md", OpenAs::Kept);
    assert_eq!(live.app.document(), None);
    assert_eq!(
        live.app.notice().unwrap().message,
        "This file isn't downloaded yet. Try again once it is."
    );
    // Windows would let Noura read these files, so a copy would show that
    // Noura read them.
    for (file, copy) in [("Online.md", "Online 1.md"), ("Scan.pdf", "Scan 1.pdf")] {
        live.app.duplicate(file);
        assert_eq!(
            live.app.notice().unwrap().message,
            "This file isn't downloaded yet. Try again once it is.",
            "{file}"
        );
        assert!(!live.path(copy).exists(), "{copy}");
    }

    // The provider downloads both files.
    set_online_only(&live.path("Online.md"), false);
    set_online_only(&live.path("Scan.pdf"), false);
    live.workspace()
        .inject_watch_event(&["Online.md", "Scan.pdf"]);

    live.wait_until("the downloaded files show", |app| {
        not_downloaded(app, "Online.md") == Some(false)
            && not_downloaded(app, "Scan.pdf") == Some(false)
            && hit_paths(app, "evening") == ["Online.md"]
    });
}

#[test]
fn an_edit_another_app_makes_reaches_search() {
    let mut live = Live::open(&[("Plan.md", &note(PLAN_ID, "Morning pages."))]);

    write(&live.folder, "Plan.md", &note(PLAN_ID, "Evening pages."));

    live.wait_until("search finds the new words", |app| {
        hit_paths(app, "evening") == ["Plan.md"] && hit_paths(app, "morning").is_empty()
    });
    // Search reads the index, so it can find the edit just before the
    // watch thread announces it.
    live.wait_for(Change::Files(Origin::Outside));
}

#[test]
fn properties_another_app_breaks_show_as_a_problem_until_they_are_fixed() {
    let original = note(PLAN_ID, "The plan.");
    let mut live = Live::open(&[("Plan.md", &original)]);
    let parse_problems = |app: &App| -> Vec<Vec<String>> {
        app.problems()
            .iter()
            .filter(|problem| problem.code == "parse_error")
            .map(|problem| problem.paths.clone())
            .collect()
    };

    let broken = format!("---\nid: {PLAN_ID}\ntype: [note\n---\n\nThe plan.\n");
    write(&live.folder, "Plan.md", &broken);

    live.wait_until("the problem shows", |app| {
        parse_problems(app) == [vec!["Plan.md".to_owned()]]
    });
    assert_eq!(rows(&live.app), ["Plan.md"]);
    assert_eq!(
        std::fs::read_to_string(live.path("Plan.md")).unwrap(),
        broken
    );

    write(&live.folder, "Plan.md", &original);

    // `write` truncates the file before it writes the text, so the watcher
    // can report the empty file first: no problem and no note yet.
    live.wait_until("the problem goes and the note is back", |app| {
        parse_problems(app).is_empty()
            && app
                .workspace()
                .unwrap()
                .find_object(PLAN_ID)
                .unwrap()
                .is_some_and(|found| found.relative_path == "Plan.md")
    });
}

#[test]
fn a_watcher_event_for_a_path_outside_the_workspace_changes_nothing() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Silent);
    let outside = live.folder.parent().unwrap().join("Outside.md");
    std::fs::write(&outside, "# Outside\n").unwrap();
    write(&live.folder, "Fresh.md", "# Fresh\n");

    live.workspace().inject_watch_event(&[
        outside.as_path(),
        Path::new("../Outside.md"),
        Path::new("Fresh.md"),
    ]);

    live.wait_until("the batch lands", |app| rows(app) == ["A.md", "Fresh.md"]);
    assert!(hit_paths(&live.app, "outside").is_empty());
}

#[test]
fn opening_a_path_that_climbs_out_of_the_workspace_reads_nothing() {
    let mut live = Live::open(&[("A.md", "# A\n")]);
    std::fs::write(
        live.folder.parent().unwrap().join("Secret.md"),
        "# Secret\n",
    )
    .unwrap();

    live.app.open_file("../Secret.md", OpenAs::Kept);

    assert_eq!(live.app.document(), None);
    assert!(live.app.notice().is_some());
}

#[cfg(unix)]
#[test]
fn a_link_another_app_adds_to_a_folder_outside_the_workspace_brings_nothing_in() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("Secret.md"), "# Secret\n\nSaffron.\n").unwrap();
    let mut live = Live::open(&[("A.md", "# A\n")]);

    std::os::unix::fs::symlink(outside.path(), live.path("Linked")).unwrap();
    write(&live.folder, "Fresh.md", "# Fresh\n\nSaffron.\n");

    // The row can show while the write is still under way, and the index
    // takes the text in with the write's next event.
    live.wait_until("search finds the new note", |app| {
        rows(app).contains(&"Fresh.md".to_owned())
            && hit_paths(app, "saffron").contains(&"Fresh.md".to_owned())
    });
    assert!(!rows(&live.app).iter().any(|row| row.starts_with("Linked")));
    assert_eq!(hit_paths(&live.app, "saffron"), ["Fresh.md"]);
}

#[test]
fn a_workspace_that_opens_with_a_shared_id_reports_both_files() {
    let original = note(PLAN_ID, "The plan.");
    let live = Live::open(&[("A/Plan.md", &original), ("B/Plan.md", &original)]);

    assert_eq!(
        identity_problems(&live.app),
        [(
            vec!["A/Plan.md".to_owned(), "B/Plan.md".to_owned()],
            Some(PLAN_ID.to_owned())
        )]
    );
}

/// `{stem}�.md`, a name that has no UTF-8 form: an invalid byte on Unix,
/// an unpaired surrogate on Windows. macOS refuses to create such names, so
/// only Linux and Windows can put one on disk.
#[cfg(unix)]
fn unrepresentable(stem: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec([stem.as_bytes(), b"\xe9.md"].concat())
}

#[cfg(windows)]
fn unrepresentable(stem: &str) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let mut wide: Vec<u16> = stem.encode_utf16().collect();
    wide.push(0xD800);
    wide.extend(".md".encode_utf16());
    std::ffi::OsString::from_wide(&wide)
}

#[cfg(any(target_os = "linux", windows))]
fn unsupported_problems(app: &App) -> Vec<Vec<String>> {
    app.problems()
        .iter()
        .filter(|problem| problem.code == "unsupported_path")
        .map(|problem| problem.paths.clone())
        .collect()
}

#[test]
fn a_watcher_event_for_a_name_noura_cannot_represent_leaves_the_rest_of_the_batch_working() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Silent);
    write(&live.folder, "Fresh.md", "# Fresh\n");
    let ghost = unrepresentable("Ghost");

    live.workspace()
        .inject_watch_event(&[Path::new(&ghost), Path::new("Fresh.md")]);

    live.wait_until("the rest of the batch lands", |app| {
        rows(app) == ["A.md", "Fresh.md"]
    });
}

#[cfg(any(target_os = "linux", windows))]
#[test]
fn names_noura_cannot_represent_stay_as_they_are_and_show_as_problems() {
    let mut live = Live::open(&[
        ("Good.md", "# Good\n\nSaffron buns.\n"),
        ("Notes/Kept.md", "# Kept\n"),
    ]);
    expand(&mut live.app, "Notes");
    let file = live.folder.join(unrepresentable("Caf"));
    let folder = live.folder.join("Notes").join(unrepresentable("D"));

    // Another app adds a file and a folder whose names have no UTF-8 form,
    // and a file Noura can show.
    std::fs::write(&file, "# Odd\n\nSaffron tea.\n").unwrap();
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("inside.md"), "# Inside\n").unwrap();
    write(&live.folder, "Fresh.md", "# Fresh\n");

    live.wait_until("the problems show", |app| {
        rows(app).contains(&"Fresh.md".to_owned()) && unsupported_problems(app).len() == 2
    });
    assert_eq!(
        rows(&live.app),
        ["Notes", "Notes/Kept.md", "Fresh.md", "Good.md"]
    );
    assert_eq!(
        unsupported_problems(&live.app),
        [Vec::<String>::new(), vec!["Notes".to_owned()]]
    );
    assert_eq!(hit_paths(&live.app, "saffron"), ["Good.md"]);
    // The names and their contents stay exactly as the other app left them.
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "# Odd\n\nSaffron tea.\n"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("inside.md")).unwrap(),
        "# Inside\n"
    );
}

/// Noura's operations take names it can show, so none can name these
/// directly. Those that reach them through the folder holding them carry
/// them over byte for byte, and an import leaves them where they are.
#[cfg(any(target_os = "linux", windows))]
#[test]
fn operations_that_reach_names_noura_cannot_represent_keep_them_as_they_are() {
    let mut live = Live::open(&[("Notes/Kept.md", "# Kept\n"), ("Archive/Old.md", "# Old\n")]);
    let file = unrepresentable("Caf");
    let folder = unrepresentable("D");
    // Another app adds a file and a folder whose names have no UTF-8 form.
    let notes = live.path("Notes");
    std::fs::write(notes.join(&file), "# Odd\n").unwrap();
    std::fs::create_dir(notes.join(&folder)).unwrap();
    std::fs::write(notes.join(&folder).join("inside.md"), "# Inside\n").unwrap();
    live.wait_until("the problem shows", |app| {
        unsupported_problems(app) == [vec!["Notes".to_owned()]]
    });
    let unchanged_in = |place: &Path| {
        assert_eq!(
            std::fs::read_to_string(place.join(&file)).unwrap(),
            "# Odd\n"
        );
        assert_eq!(
            std::fs::read_to_string(place.join(&folder).join("inside.md")).unwrap(),
            "# Inside\n"
        );
    };

    // Renaming and moving the folder that holds them.
    live.app.start_rename("Notes");
    assert!(live.app.commit_rename("Journal"));
    unchanged_in(&live.path("Journal"));
    live.wait_until("the problem follows the renamed folder", |app| {
        unsupported_problems(app) == [vec!["Journal".to_owned()]]
    });
    live.app.move_into("Journal", "Archive");
    unchanged_in(&live.path("Archive/Journal"));
    live.wait_until("the problem follows the moved folder", |app| {
        unsupported_problems(app) == [vec!["Archive/Journal".to_owned()]]
    });
    assert!(
        live.app
            .tree_mut()
            .unwrap()
            .select("Archive/Journal/Kept.md")
    );

    // Moving it to the trash, which is .noura/trash without a system trash.
    live.app.request_trash("Archive/Journal");
    live.app.confirm_trash();
    let trashed: Vec<PathBuf> = std::fs::read_dir(live.path(".noura/trash"))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("Archive/Journal"))
        .collect();
    assert_eq!(trashed.len(), 1);
    unchanged_in(&trashed[0]);
    live.wait_until("the problem leaves with the folder", |app| {
        unsupported_problems(app).is_empty()
    });

    // Importing a folder that holds one copies the rest and leaves that
    // name where it is.
    let album = live.folder.parent().unwrap().join("Album");
    std::fs::create_dir(&album).unwrap();
    std::fs::write(album.join("Shown.md"), "# Shown\n").unwrap();
    std::fs::write(album.join(&file), "# Odd\n").unwrap();
    let imported = live
        .workspace()
        .import(std::slice::from_ref(&album), "")
        .unwrap();
    assert_eq!(imported.paths, ["Album"]);
    assert_eq!(imported.skipped, 1);
    let copied: Vec<_> = std::fs::read_dir(live.path("Album"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(copied, ["Shown.md"]);
    assert_eq!(
        std::fs::read_to_string(album.join(&file)).unwrap(),
        "# Odd\n"
    );
    live.wait_until("the copy shows with no problem", |app| {
        rows(app).contains(&"Album".to_owned()) && unsupported_problems(app).is_empty()
    });
}

/// Tasks keeps what it read while Noura says nothing changed, so a file
/// the watcher missed shows there once the rescan finds it, as in the tree.
#[test]
fn a_task_the_watcher_missed_shows_on_the_tasks_page_after_the_rescan() {
    use crate::support::{plugins, tasks};

    let mut live = Live::open_with(
        &[("A.md", "# A\n")],
        Rescans {
            periodic: Duration::from_secs(1),
            ..NO_RESCANS
        },
    );
    let Some(_plugin) = tasks::with_tasks(&mut live.app) else {
        return;
    };
    tasks::choose(&mut live.app, "views", "view:all");
    live.workspace().force_watch_fault(WatchFault::Silent);
    let rake = tasks::task_file(tasks::A, "status: todo\n", "2026-10-01T10:00:00Z");
    write(
        &live.folder,
        "Tasks/Rake.md",
        std::str::from_utf8(&rake).unwrap(),
    );
    plugins::wait_until(&mut live.app, "the page shows the task", |app| {
        tasks::labels(app).contains(&"Rake".to_owned())
    });
}

/// You edit a file in another app and come back. The system lost the
/// events, so only the check on coming back finds the edit.
#[test]
fn coming_back_to_the_window_finds_what_the_watcher_missed() {
    let mut live = Live::open_with(&[("A.md", "# A\n")], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Silent);
    let before = live.app.work_counts_for_testing();
    write(&live.folder, "Notes/B.md", "# B\n");
    live.app.window_came_forward();
    live.wait_until("the tree shows the note", |app| {
        rows(app).iter().any(|row| row.contains("Notes"))
    });

    // Coming back again and again right after checks once more at most.
    for _ in 0..20 {
        live.app.window_came_forward();
        std::thread::sleep(Duration::from_millis(20));
    }
    let checks = live.app.work_counts_for_testing().since(before).checks;
    assert!((1..=2).contains(&checks), "{checks} checks");
}

/// Another app renames a task's file. Whichever name the system reports
/// first, the next report the app takes shows the rename in the tree and in
/// Tasks. The task keeps its ID, and at no moment is it missing.
#[test]
fn a_rename_reported_one_name_at_a_time_never_loses_the_task() {
    use crate::support::{plugins, tasks};

    for reports in [
        &["Tasks/Weed.md"] as &[&str],
        &["Tasks/Rake.md"],
        &["Tasks/Weed.md", "Tasks/Rake.md"],
        &["Tasks/Rake.md", "Tasks/Weed.md"],
    ] {
        let mut live = Live::open_with(&[("Tasks/Weed.md", "")], NO_RESCANS);
        live.workspace().force_watch_fault(WatchFault::Silent);
        write(
            &live.folder,
            "Tasks/Weed.md",
            std::str::from_utf8(&tasks::task_file(
                tasks::A,
                "status: todo\n",
                "2026-10-01T10:00:00Z",
            ))
            .unwrap(),
        );
        live.workspace().inject_watch_event(&["Tasks/Weed.md"]);
        let Some(_plugin) = tasks::with_tasks(&mut live.app) else {
            return;
        };
        expand(&mut live.app, "Tasks");
        tasks::choose(&mut live.app, "views", "view:all");
        plugins::wait_until(&mut live.app, "the page shows the task", |app| {
            tasks::labels(app) == ["Weed"]
        });

        std::fs::rename(live.path("Tasks/Weed.md"), live.path("Tasks/Rake.md")).unwrap();
        for name in reports {
            live.workspace().inject_watch_event(&[name]);
        }
        plugins::wait_until(&mut live.app, "the page follows the rename", |app| {
            let shown = tasks::labels(app);
            assert_eq!(shown.len(), 1, "{reports:?}: {shown:?}");
            shown == ["Rake"]
        });
        live.wait_until("the tree follows the rename", |app| {
            rows(app) == ["Tasks", "Tasks/Rake.md"]
        });
        assert_eq!(
            objects(&live.app),
            [(format!("task_{}", tasks::A), "Tasks/Rake.md".to_owned())]
        );
    }
}

/// A changed file redraws only the plugins that read something it changes.
/// The Graph reads every link, so it draws after each change and shows that
/// the change arrived.
#[test]
fn a_changed_file_redraws_only_the_plugins_it_concerns() {
    use crate::support::{ai, plugins, projects, tasks};
    const GRAPH: &str = "plugin:graph:graph";

    let note = |text: &str| format!("---\nid: note_{}\ntype: note\n---\n{text}\n", tasks::B);
    let task = |status: &str| {
        let properties = format!("status: {status}\n");
        String::from_utf8(tasks::task_file(
            tasks::A,
            &properties,
            "2026-10-01T10:00:00Z",
        ))
        .unwrap()
    };
    let mut live = Live::open_with(
        &[
            ("Notes/Plan.md", &note("One")),
            ("Tasks/Weed.md", &task("todo")),
            (
                "Projects/Garden/Garden.md",
                std::str::from_utf8(&tasks::project_file(tasks::C)).unwrap(),
            ),
        ],
        NO_RESCANS,
    );
    live.workspace().force_watch_fault(WatchFault::Silent);
    let provider = ai::FakeProvider::new();
    let (Some(_tasks), Some(_projects), Some(_ai), Some(graph)) = (
        tasks::with_tasks(&mut live.app),
        projects::with_projects(&mut live.app),
        ai::with_ai(&mut live.app, &provider),
        plugins::built("graph_plugin"),
    ) else {
        return;
    };
    let graph = plugins::PluginFolder::new(
        include_str!("../../../plugins/graph/plugin.toml"),
        "graph_plugin.wasm",
        &graph,
    );
    plugins::install_and_enable(&mut live.app, graph.path(), "graph");
    plugins::wait_until(&mut live.app, "the Graph page shows", |app| {
        app.plugin_frame().page(GRAPH).cloned().is_some()
    });
    crate::support::settle(&mut live.app);

    let pages = [tasks::PAGE, projects::PAGE, ai::PAGE, ai::ORBS_PAGE, GRAPH];
    let mut change = |what: &str, paths: &[&str], apply: &dyn Fn(&Path)| -> Vec<&str> {
        let drawn = |app: &App| pages.map(|page| app.plugin_work_for_testing(page).redraws);
        let before = drawn(&live.app);
        apply(&live.folder);
        live.workspace().inject_watch_event(paths);
        plugins::wait_until(&mut live.app, what, |app| {
            drawn(app)[4] > before[4] && !app.is_plugin_work_pending()
        });
        let after = drawn(&live.app);
        (0..4)
            .filter(|&at| after[at] > before[at])
            .map(|at| pages[at].rsplit(':').next().unwrap())
            .collect()
    };
    let put = |path: &'static str, text: String| {
        move |root: &Path| std::fs::write(root.join(path), &text).unwrap()
    };

    // The first change after a plugin starts has nothing to compare with.
    change(
        "the first edit",
        &["Notes/Plan.md"],
        &put("Notes/Plan.md", note("Two")),
    );
    for (what, path, text, concerned) in [
        (
            "a note's text",
            "Notes/Plan.md",
            note("Three"),
            &[] as &[&str],
        ),
        (
            "a task's text",
            "Tasks/Weed.md",
            task("done"),
            &["tasks", "projects"],
        ),
        (
            "a new note",
            "Notes/New.md",
            "New\n".to_owned(),
            &["tasks", "projects", "chat", "orbs"],
        ),
        (
            "a plain note's text",
            "Notes/New.md",
            "Newer\n".to_owned(),
            &[],
        ),
    ] {
        assert_eq!(change(what, &[path], &put(path, text)), concerned, "{what}");
    }
    let renamed = change("a rename", &["Notes/Plan.md", "Notes/Idea.md"], &|root| {
        std::fs::rename(root.join("Notes/Plan.md"), root.join("Notes/Idea.md")).unwrap();
    });
    assert!(renamed.contains(&"tasks"), "{renamed:?}");
}

/// A page nobody looks at waits its turn after something you did elsewhere
/// in the plugin. A file that changes meanwhile doesn't cost it that turn,
/// whether or not the change concerns the plugin.
#[test]
fn a_hidden_page_keeps_its_turn_when_a_file_changes_meanwhile() {
    use crate::support::{settle, tasks};

    let task = tasks::task_file(tasks::A, "status: todo\n", "2026-10-01T10:00:00Z");
    let task = String::from_utf8(task).unwrap();
    let mut live = Live::open_with(
        &[
            ("Tasks/Weed.md", &task),
            ("Plan.md", &note(PLAN_ID, "One.")),
        ],
        NO_RESCANS,
    );
    live.workspace().force_watch_fault(WatchFault::Silent);
    let Some(_plugin) = tasks::with_tasks(&mut live.app) else {
        return;
    };
    let mut change = |path: &str, text: &str| {
        live.app.pause_plugin_for_testing(tasks::PAGE, true);
        let before = live.app.plugin_work_for_testing(tasks::PAGE).draws;
        live.app.send_plugin_event(
            &app_core::PluginPlace::Inbox {
                plugin: "tasks".to_owned(),
                section: tasks::SECTION.to_owned(),
            },
            &app_core::PluginEvent::Pressed("nothing".to_owned()),
        );
        live.seen.clear();
        write(&live.folder, path, text);
        live.workspace().inject_watch_event(&[path]);
        live.wait_until("the change arrives", |_| true);
        while !live.seen.contains(&Change::Files(Origin::Outside)) {
            live.wait_for(Change::Files(Origin::Outside));
            live.app.poll();
        }
        live.app.poll();
        live.app.pause_plugin_for_testing(tasks::PAGE, false);
        settle(&mut live.app);
        live.app.plugin_work_for_testing(tasks::PAGE).draws - before
    };
    // The first change has nothing to compare with, so it always concerns.
    change("Plan.md", &note(PLAN_ID, "Two."));
    assert_eq!(change("Plan.md", &note(PLAN_ID, "Three.")), 1);
    assert_eq!(change("Tasks/Weed.md", &task.replace("todo", "done")), 1);
}

/// A plugin that was just added, or that you just allowed something, draws
/// what the files hold by then, and again when they change after that. A
/// file may change while the plugin still loads.
#[test]
fn a_plugin_you_just_added_or_allowed_shows_each_change_from_then_on() {
    use crate::support::{plugins, settle, tasks};
    use app_core::{Grant, PluginAction};

    let task = |suffix| {
        String::from_utf8(tasks::task_file(
            suffix,
            "status: todo\n",
            "2026-10-01T10:00:00Z",
        ))
        .unwrap()
    };
    let mut live = Live::open_with(&[("Tasks/Weed.md", &task(tasks::A))], NO_RESCANS);
    live.workspace().force_watch_fault(WatchFault::Silent);
    let Some(component) = plugins::built("tasks_plugin") else {
        return;
    };
    let folder = plugins::PluginFolder::new(tasks::MANIFEST, "tasks_plugin.wasm", &component);
    let add = |live: &Live, path: &str, suffix| {
        write(&live.folder, path, &task(suffix));
        live.workspace().inject_watch_event(&[path]);
    };
    let shows = |live: &mut Live, names: &[&str]| {
        plugins::wait_until(&mut live.app, &format!("{names:?} show"), |app| {
            let mut shown = if app.plugin_frame().page(tasks::PAGE).is_some() {
                tasks::labels(app)
            } else {
                Vec::new()
            };
            shown.sort();
            shown == names
        });
    };

    plugins::install(&mut live.app, folder.path());
    let held = live.app.hold_prepared_plugins_for_testing();
    assert!(
        live.app
            .act_on_plugin("tasks", PluginAction::SetEnabled(true))
    );
    add(&live, "Tasks/Rake.md", tasks::B);
    live.app.poll();
    drop(held);
    settle(&mut live.app);
    tasks::choose(&mut live.app, "views", "view:all");
    shows(&mut live, &["Rake", "Weed"]);
    add(&live, "Tasks/Prune.md", tasks::C);
    shows(&mut live, &["Prune", "Rake", "Weed"]);

    let types = Grant::Capability("object-types".into());
    assert!(
        live.app
            .act_on_plugin("tasks", PluginAction::Revoke(types.clone()))
    );
    shows(&mut live, &[]);
    std::fs::remove_file(live.folder.join("Tasks/Rake.md")).unwrap();
    live.workspace().inject_watch_event(&["Tasks/Rake.md"]);
    assert!(live.app.act_on_plugin("tasks", PluginAction::Allow(types)));
    shows(&mut live, &["Prune", "Weed"]);
    add(&live, "Tasks/Rake.md", tasks::B);
    shows(&mut live, &["Prune", "Rake", "Weed"]);
}
