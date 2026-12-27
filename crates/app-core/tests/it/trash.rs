//! Seam 1: moving files and folders to the trash, with a fake system
//! trash.

use crate::support;
use std::time::Duration;

use app_core::{NoticeKind, OpenAs};
use support::{Call, FakeSystem, Fixture, current, document, notice, rows};

/// The one folder in the workspace's trash folder, named for when the item
/// went there.
fn stamped_folder(fixture: &Fixture) -> std::path::PathBuf {
    let trash = fixture.root.join(".noura/trash");
    let folders: Vec<_> = std::fs::read_dir(&trash)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(folders.len(), 1, "{folders:?}");
    folders.into_iter().next().unwrap()
}

#[test]
fn move_to_trash_uses_the_system_trash_and_says_so() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"plan"), ("Readme.md", b"r")]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());

    app.trash("Docs/Plan.md");

    assert!(!fixture.exists("Docs/Plan.md"));
    assert_eq!(std::fs::read(system.in_bin("Plan.md")).unwrap(), b"plan");
    assert_eq!(
        system.calls(),
        [Call::Trash(fixture.root.join("Docs").join("Plan.md"))]
    );
    assert_eq!(
        notice(&app),
        Some((
            "Moved \u{201c}Plan\u{201d} to the trash".to_owned(),
            String::new()
        ))
    );
    assert_eq!(app.notice().unwrap().kind, NoticeKind::Done);
    assert_eq!(
        std::fs::read_dir(fixture.root.join(".noura/trash"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn when_the_system_trash_refuses_the_item_goes_to_the_workspace_trash_folder() {
    let fixture = Fixture::new(&[("Docs/Deep/Plan.md", b"plan")]);
    let system = FakeSystem::refusing_trash();
    let mut app = fixture.app_with(system.clone());

    app.trash("Docs/Deep/Plan.md");

    assert!(!fixture.exists("Docs/Deep/Plan.md"));
    let stamped = stamped_folder(&fixture);
    assert_eq!(
        std::fs::read(stamped.join("Docs/Deep/Plan.md")).unwrap(),
        b"plan"
    );
    assert_eq!(system.calls().len(), 1);
    assert_eq!(
        notice(&app),
        Some((
            "Moved \u{201c}Plan\u{201d} to .noura/trash".to_owned(),
            String::new()
        ))
    );
}

#[test]
fn without_a_system_trash_a_folder_goes_to_the_workspace_trash_folder() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"plan"), ("Docs/Deep/Inner.md", b"i")]);
    let system = FakeSystem::without_trash();
    let mut app = fixture.app_with(system.clone());

    app.trash("Docs");

    assert!(!fixture.exists("Docs"));
    let stamped = stamped_folder(&fixture);
    assert_eq!(
        std::fs::read(stamped.join("Docs/Plan.md")).unwrap(),
        b"plan"
    );
    assert_eq!(
        std::fs::read(stamped.join("Docs/Deep/Inner.md")).unwrap(),
        b"i"
    );
    assert!(system.calls().is_empty());
    assert_eq!(
        notice(&app).unwrap().0,
        "Moved \u{201c}Docs\u{201d} to .noura/trash"
    );
    assert!(rows(&app).is_empty());
}

#[test]
fn a_folder_asks_first_and_says_where_it_goes() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"plan"), ("Readme.md", b"r")]);

    let app = fixture.app_with(FakeSystem::new());
    let question = app.trash_question("Docs").unwrap();
    assert_eq!(question.title, "Move \u{201c}Docs\u{201d} to the trash?");
    assert_eq!(
        question.message,
        "Everything in it goes to your system's trash."
    );
    assert_eq!(app.trash_question("Readme.md"), None);
    drop(app);

    let app = fixture.app_with(FakeSystem::without_trash());
    assert_eq!(
        app.trash_question("Docs").unwrap().message,
        "Everything in it moves to .noura/trash."
    );
    assert!(fixture.exists("Docs/Plan.md"));
}

#[test]
fn trashing_the_open_file_closes_it_and_the_next_row_becomes_current() {
    let fixture = Fixture::new(&[("A.md", b"a"), ("B.md", b"b"), ("C.md", b"c")]);
    let mut app = fixture.app();
    support::select(&mut app, "B.md");
    app.open_file("B.md", OpenAs::Preview);

    app.trash("B.md");

    assert_eq!(document(&app), None);
    assert_eq!(current(&app).as_deref(), Some("C.md"));
    assert_eq!(rows(&app), ["A", "C"]);

    support::select(&mut app, "C.md");
    app.trash("C.md");
    assert_eq!(current(&app).as_deref(), Some("A.md"));
}

#[test]
fn trashing_a_folder_closes_a_file_open_inside_it() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"plan"), ("Readme.md", b"r")]);
    let mut app = fixture.app();
    app.open_file("Docs/Plan.md", OpenAs::Preview);

    app.trash("Docs");

    assert_eq!(document(&app), None);
}

#[test]
fn trash_refuses_items_outside_the_workspace_and_says_when_one_left() {
    let fixture = Fixture::new(&[("Plan.md", b"plan")]);
    let outside = fixture.outside();
    std::fs::write(outside.join("Keep.md"), b"keep").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.join("Keep.md"), fixture.root.join("Link.md")).unwrap();
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let before = fixture.snapshot();

    for path in ["", "..", "../Outside/Keep.md", "/tmp", ".noura", "Link.md"] {
        app.trash(path);
        assert!(app.notice().is_some(), "{path}");
        assert_eq!(app.notice().unwrap().kind, NoticeKind::Problem, "{path}");
    }
    assert_eq!(fixture.snapshot(), before);
    assert_eq!(std::fs::read(outside.join("Keep.md")).unwrap(), b"keep");
    assert!(system.calls().is_empty());

    std::fs::remove_file(fixture.root.join("Plan.md")).unwrap();
    app.trash("Plan.md");
    assert_eq!(
        notice(&app),
        Some((
            "Couldn't move \u{201c}Plan\u{201d} to the trash".to_owned(),
            "Plan.md isn't in the workspace anymore.".to_owned()
        ))
    );
}

#[test]
fn the_next_action_replaces_the_trash_notice() {
    let fixture = Fixture::new(&[("A.md", b"a"), ("B.md", b"b")]);
    let mut app = fixture.app();
    app.trash("A.md");
    assert!(app.notice().is_some());

    app.start_rename("B.md");
    assert!(app.commit_rename("C"));

    assert_eq!(app.notice(), None);
}

/// Whether every folder from `.noura/trash` down to the item at `place`
/// in the workspace's trash folder was synced, so the item can be found
/// there after a crash.
fn assert_trash_path_synced(fixture: &Fixture, synced: &[std::path::PathBuf], place: &str) {
    let mut folder = fixture.root.join(".noura");
    let mut chain = vec![folder.clone()];
    let inside = place.strip_prefix(".noura/").unwrap();
    let parts: Vec<_> = inside.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        folder = folder.join(part);
        chain.push(folder.clone());
    }
    for folder in chain {
        assert!(
            synced.contains(&folder),
            "{} wasn't synced; synced: {synced:?}",
            folder.display()
        );
    }
}

#[test]
fn the_workspace_trash_folder_holds_the_item_on_disk_when_the_trash_returns() {
    let fixture = Fixture::new(&[("Docs/Deep/Plan.md", b"plan"), ("Notes/A.md", b"a")]);
    std::fs::remove_dir_all(fixture.root.join(".noura/trash")).unwrap();
    let mut app = fixture.app_with(FakeSystem::refusing_trash());

    let ((), synced) = local_core::durability_probe::record(|| app.trash("Docs/Deep/Plan.md"));
    let stamp = stamped_folder(&fixture);
    let stamp = stamp.file_name().unwrap().to_str().unwrap();
    assert_trash_path_synced(
        &fixture,
        &synced,
        &format!(".noura/trash/{stamp}/Docs/Deep/Plan.md"),
    );
    // The item left its folder for good, too.
    assert!(synced.contains(&fixture.root.join("Docs/Deep")));
    std::fs::remove_dir_all(fixture.root.join(".noura/trash")).unwrap();
    drop(app);

    let mut app = fixture.app_with(FakeSystem::without_trash());
    let ((), synced) = local_core::durability_probe::record(|| app.trash("Notes"));
    let stamp = stamped_folder(&fixture);
    let stamp = stamp.file_name().unwrap().to_str().unwrap();
    assert_trash_path_synced(&fixture, &synced, &format!(".noura/trash/{stamp}/Notes"));
    assert!(synced.contains(&fixture.root));
}

#[test]
fn trashing_an_item_that_left_closes_it_and_drops_its_row() {
    let fixture = Fixture::new(&[("Plan.md", b"plan"), ("Readme.md", b"r")]);
    let mut app = fixture.app();
    app.open_file("Plan.md", OpenAs::Preview);
    std::fs::remove_file(fixture.root.join("Plan.md")).unwrap();

    app.trash("Plan.md");

    assert_eq!(
        notice(&app).unwrap().1,
        "Plan.md isn't in the workspace anymore."
    );
    assert_eq!(document(&app), None);
    assert_eq!(rows(&app), ["Readme"]);
}

/// An app that just moved `Plan.md` to the trash, with its notice up.
fn trashed(system: std::sync::Arc<FakeSystem>) -> (Fixture, app_core::App) {
    let fixture = Fixture::new(&[("Plan.md", b"plan"), ("Old.md", b"old")]);
    let mut app = fixture.app_with(system);
    app.trash("Plan.md");
    assert!(app.notice().is_some());
    (fixture, app)
}

const fn at(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

#[test]
fn a_notice_that_an_action_worked_goes_by_itself() {
    let (_fixture, mut app) = trashed(FakeSystem::new());

    // Its time starts when the window first draws it.
    let left = app.tick_notice(at(100), false).unwrap();
    assert!(left >= at(5) && left <= at(12), "{left:?}");
    assert_eq!(app.tick_notice(at(103), false), left.checked_sub(at(3)));
    assert_eq!(app.tick_notice(at(100) + left, false), None);
    assert_eq!(app.notice(), None);
}

#[test]
fn a_held_notice_waits_and_keeps_the_time_it_had_left() {
    let (_fixture, mut app) = trashed(FakeSystem::new());
    let left = app.tick_notice(at(0), false).unwrap();

    // You point at it after 2 seconds and stay for a minute, during which
    // the window may draw nothing.
    assert_eq!(app.tick_notice(at(2), true), None);
    assert!(app.notice().is_some());
    assert_eq!(app.tick_notice(at(62), false), left.checked_sub(at(2)));
    assert_eq!(app.tick_notice(at(60) + left, false), None);
    assert_eq!(app.notice(), None);
}

#[test]
fn a_new_notice_gets_all_its_time_even_when_it_says_the_same() {
    let (fixture, mut app) = trashed(FakeSystem::new());
    let left = app.tick_notice(at(0), false).unwrap();
    app.tick_notice(at(4), false);

    std::fs::write(fixture.root.join("Plan.md"), "again").unwrap();
    app.trash("Plan.md");
    assert_eq!(app.tick_notice(at(4), false), Some(left));
}

#[test]
fn a_notice_with_something_to_look_up_or_fix_stays() {
    // Where the file went, when the system trash wasn't available.
    let (_fixture, mut app) = trashed(FakeSystem::refusing_trash());
    assert_eq!(app.notice().unwrap().kind, NoticeKind::Done);
    app.tick_notice(at(0), false);
    assert_eq!(app.tick_notice(at(3600), false), None);
    assert!(app.notice().is_some());

    // A failure.
    app.trash("Missing.md");
    assert_eq!(app.notice().unwrap().kind, NoticeKind::Problem);
    app.tick_notice(at(3600), false);
    assert_eq!(app.tick_notice(at(7200), false), None);
    assert!(app.notice().is_some());
    app.dismiss_notice();
    assert_eq!(app.notice(), None);
}

/// A note with a stable ID, and its bytes.
const PLAN: &str = "---\nid: note_01jd8x3k9q2m7v4c6b1n0p5r8s\ntype: note\n---\nPlan.\n";

/// Where another program that opens the workspace finds the note, by its ID.
fn plan_at(fixture: &Fixture) -> Option<String> {
    let app_data = tempfile::tempdir().unwrap();
    local_core::WorkspaceEngine::open_with_app_data(&fixture.root, app_data.path())
        .unwrap()
        .read_object("note_01jd8x3k9q2m7v4c6b1n0p5r8s")
        .ok()
        .map(|object| object.relative_path)
}

#[test]
fn undo_brings_a_file_back_from_either_trash() {
    for system in [
        FakeSystem::new(),
        FakeSystem::refusing_trash(),
        FakeSystem::without_trash(),
    ] {
        let fixture = Fixture::new(&[("Docs/Plan.md", PLAN.as_bytes()), ("Old.pdf", b"old")]);
        let mut app = fixture.app_with(system);
        support::select(&mut app, "Docs");
        assert!(!app.can_undo());
        assert_eq!(plan_at(&fixture).as_deref(), Some("Docs/Plan.md"));

        app.trash("Docs/Plan.md");
        assert!(!fixture.exists("Docs/Plan.md"));
        assert_eq!(plan_at(&fixture), None);
        assert!(app.notice_undoes() && app.can_undo());

        // Its folder can go meanwhile.
        std::fs::remove_dir(fixture.root.join("Docs")).unwrap();
        app.undo();
        support::settle(&mut app);
        assert_eq!(fixture.read("Docs/Plan.md"), PLAN.as_bytes());
        assert_eq!(plan_at(&fixture).as_deref(), Some("Docs/Plan.md"));
        assert_eq!(notice(&app), None);
        assert!(!app.can_undo());
        assert_eq!(current(&app).as_deref(), Some("Docs/Plan.md"));

        // Any file comes back, the last one first, with its notice gone too.
        app.trash("Old.pdf");
        app.trash("Docs/Plan.md");
        app.dismiss_notice();
        app.undo();
        support::settle(&mut app);
        assert!(fixture.exists("Docs/Plan.md") && !fixture.exists("Old.pdf"));
        app.undo();
        support::settle(&mut app);
        assert_eq!(std::fs::read(fixture.root.join("Old.pdf")).unwrap(), b"old");
    }
}

/// Undo never reaches past something that can't be undone.
#[test]
fn something_that_cant_be_undone_ends_every_undo_before_it() {
    type Next = fn(&mut app_core::App);
    let next: [(&str, Next); 5] = [
        ("trash a folder", |app| app.trash("Docs")),
        ("rename", |app| {
            app.start_rename("Plan.md");
            assert!(app.commit_rename("Next.md"));
        }),
        ("rename from its name", |app| {
            app.open_file("Plan.md", OpenAs::Kept);
            let tab = app.active_tab().unwrap().id();
            app.rename_note(tab, "Next");
        }),
        ("move", |app| app.move_into("Plan.md", "Docs")),
        ("a new folder", |app| app.new_folder(None)),
    ];
    for (what, next) in next {
        let files: [(&str, &[u8]); 3] = [
            ("Old.md", b"old"),
            ("Plan.md", b"plan"),
            ("Docs/In.md", b"in"),
        ];
        let fixture = Fixture::new(&files);
        let mut app = fixture.app_with(FakeSystem::new());
        app.trash("Old.md");
        assert!(app.notice_undoes() && app.can_undo());
        next(&mut app);
        assert!(!app.notice_undoes() && !app.can_undo(), "{what}");
        let shows = notice(&app);
        app.undo();
        support::settle(&mut app);
        assert!(!fixture.exists("Old.md"), "{what}");
        assert_eq!(notice(&app), shows, "{what}");
    }
}

#[test]
fn undo_never_overwrites_a_file_that_took_the_place() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes())]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.trash("Plan.md");
    std::fs::write(fixture.root.join("Plan.md"), "Theirs.\n").unwrap();

    app.undo();
    support::settle(&mut app);
    assert_eq!(fixture.read("Plan.md"), b"Theirs.\n");
    assert_eq!(
        std::fs::read(system.in_bin("Plan.md")).unwrap(),
        PLAN.as_bytes()
    );
    assert_eq!(
        notice(&app),
        Some((
            "Couldn't undo it".to_owned(),
            "Another file has its name now.".to_owned()
        ))
    );

    // Once the name is free, the same notice brings the file back.
    std::fs::rename(fixture.root.join("Plan.md"), fixture.root.join("Theirs.md")).unwrap();
    assert!(app.notice_undoes());
    app.undo();
    support::settle(&mut app);
    assert_eq!(fixture.read("Plan.md"), PLAN.as_bytes());
    assert_eq!(fixture.read("Theirs.md"), b"Theirs.\n");
    assert_eq!(notice(&app), None);
}

/// A file that can't come back yet says where it is only while it's there.
#[cfg(unix)]
#[test]
fn a_file_that_cant_come_back_yet_can_be_tried_again() {
    for emptied in [false, true] {
        let fixture = Fixture::new(&[("Docs/Old.pdf", b"old")]);
        let system = FakeSystem::new();
        let mut app = fixture.app_with(system.clone());
        app.trash("Docs/Old.pdf");
        if emptied {
            std::fs::remove_file(system.in_bin("Old.pdf")).unwrap();
        }
        let docs = fixture.root.join("Docs");
        std::fs::remove_dir(&docs).unwrap();
        std::fs::write(&docs, "A file.\n").unwrap();
        app.undo();
        support::settle(&mut app);
        let (title, message) = notice(&app).unwrap();
        assert_eq!(title, "Couldn't undo it");
        let there = "The file is still in the trash.";
        assert_eq!(message, if emptied { "" } else { there });

        std::fs::remove_file(&docs).unwrap();
        assert!(app.notice_undoes());
        app.undo();
        support::settle(&mut app);
        assert_eq!(fixture.read("Docs/Old.pdf"), b"old");
        assert_eq!(notice(&app), None);
    }
}

/// A large file comes back on another thread while the window goes on.
#[test]
fn a_large_file_comes_back_without_holding_the_window() {
    let large = vec![7; 64 * 1024 * 1024];
    let fixture = Fixture::new(&[("Film.mov", &large)]);
    let mut app = fixture.app_with(FakeSystem::new());
    app.trash("Film.mov");
    app.undo();
    // It's back only once the window polls.
    assert!(app.is_listing());
    assert!(support::rows(&app).is_empty());
    support::settle(&mut app);
    assert_eq!(support::rows(&app), ["Film.mov"]);
    assert!(fixture.read("Film.mov") == large);
}

#[test]
fn undo_never_makes_a_second_file_with_the_same_id() {
    let fixture = Fixture::new(&[("Plan.md", PLAN.as_bytes())]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    app.trash("Plan.md");
    // You took it out of the trash yourself, to another place.
    std::fs::rename(system.in_bin("Plan.md"), fixture.root.join("Back.md")).unwrap();

    app.undo();
    support::settle(&mut app);
    assert!(!fixture.exists("Plan.md"));
    assert_eq!(plan_at(&fixture).as_deref(), Some("Back.md"));
    assert_eq!(
        notice(&app).unwrap().1,
        "It's already back in the workspace."
    );
    assert!(!app.notice_undoes());
}

#[test]
fn a_folder_in_the_trash_offers_no_undo() {
    let fixture = Fixture::new(&[("Docs/Plan.md", b"plan")]);
    let mut app = fixture.app();
    app.trash("Docs");
    assert!(app.notice().is_some());
    assert!(!app.notice_undoes() && !app.can_undo());
}

#[cfg(unix)]
#[test]
fn a_file_back_from_the_trash_keeps_its_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new(&[("run.sh", b"echo")]);
    let path = fixture.root.join("run.sh");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o750)).unwrap();
    let mut app = fixture.app();
    app.trash("run.sh");
    app.undo();
    support::settle(&mut app);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o750);
}
