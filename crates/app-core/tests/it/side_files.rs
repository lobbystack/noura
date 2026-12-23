//! The side panel's file list: its own open folders, its filter, and rows
//! that follow the workspace's listing.

use crate::support;
use app_core::{App, EntryKind};
use support::Fixture;

fn listed(app: &mut App) -> Vec<(String, usize, bool)> {
    app.side_files()
        .iter()
        .map(|row| (row.relative_path.clone(), row.depth, row.expanded))
        .collect()
}

#[test]
fn folders_open_in_the_side_panel_apart_from_the_sidebar() {
    let fixture = Fixture::new(&[
        ("Plans/Garden.md", b"g"),
        ("Plans/Old/Shed.md", b"s"),
        ("Inbox.md", b"i"),
        ("Scan.PDF", b"%PDF"),
    ]);
    let mut app = fixture.app();
    assert_eq!(
        listed(&mut app),
        [
            ("Plans".to_owned(), 0, false),
            ("Inbox.md".to_owned(), 0, false),
            ("Scan.PDF".to_owned(), 0, false),
        ]
    );
    let scan = app.side_files()[2].clone();
    assert!(scan.pdf);
    assert_eq!(scan.kind, EntryKind::File);

    app.toggle_side_folder("Plans");
    assert_eq!(
        listed(&mut app)[..3],
        [
            ("Plans".to_owned(), 0, true),
            ("Plans/Old".to_owned(), 1, false),
            ("Plans/Garden.md".to_owned(), 1, false),
        ]
    );
    // The sidebar's tree keeps its folders closed.
    assert!(app.tree().unwrap().rows().iter().all(|row| row.depth == 0));

    app.toggle_side_folder("Plans");
    assert_eq!(listed(&mut app).len(), 3);
}

#[test]
fn a_filter_lists_the_matching_files_flat() {
    let fixture = Fixture::new(&[
        ("Plans/Garden.md", b"g"),
        ("Plans/Old/Shed.md", b"s"),
        ("Inbox.md", b"i"),
    ]);
    let mut app = fixture.app();
    app.set_side_files_filter("  OLD ");
    assert_eq!(
        listed(&mut app),
        [("Plans/Old/Shed.md".to_owned(), 0, false)]
    );
    app.set_side_files_filter("garden");
    assert_eq!(listed(&mut app), [("Plans/Garden.md".to_owned(), 0, false)]);
    app.set_side_files_filter("nothing like it");
    assert!(app.side_files().is_empty());
    assert_eq!(app.side_files_filter(), "nothing like it");
}

/// The rows follow a new listing of the workspace.
#[test]
fn a_new_file_joins_the_list() {
    let fixture = Fixture::new(&[("Inbox.md", b"i")]);
    let mut app = fixture.app();
    assert_eq!(listed(&mut app).len(), 1);

    std::fs::write(fixture.root.join("New.md"), b"n").unwrap();
    // While the disk is busy, macOS can hold its own report of the file back
    // for minutes, so the test reports it.
    app.workspace().unwrap().inject_watch_event(&["New.md"]);
    support::wait_until(&mut app, "the listing has the new file", |app| {
        support::rows(app).len() == 2
    });
    assert_eq!(listed(&mut app).len(), 2, "a new file joins the list");
}
