//! Seam 1: tabs over a real workspace folder.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use app_core::{App, CommandSource, Key, KeyPress, OpenAs, TabPlace, ViewPlace, command_id};
use tempfile::TempDir;

/// Poll until background work finishes.
fn settle(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        app.poll();
        if !app.is_busy() {
            return;
        }
        assert!(Instant::now() < deadline, "background work never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn write(root: &Path, relative: &str, bytes: &[u8]) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A workspace holding `files`, opened in a fresh app.
fn opened(files: &[&str]) -> (TempDir, TempDir, App) {
    let app_data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    for file in files {
        write(folder.path(), file, b"x");
    }
    let mut app = App::launch(app_data.path());
    app.open_folder(folder.path().to_owned());
    settle(&mut app);
    (app_data, folder, app)
}

/// Each tab's title, in order.
fn titles(app: &App) -> Vec<String> {
    app.tabs()
        .iter()
        .map(|tab| tab.title().to_owned())
        .collect()
}

fn active(app: &App) -> Option<String> {
    app.active_tab().map(|tab| tab.title().to_owned())
}

#[test]
fn opening_a_file_opens_a_tab_and_opening_it_again_switches_to_it() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);

    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);
    assert_eq!(titles(&app), ["A", "B"]);
    assert_eq!(active(&app).as_deref(), Some("B"));

    app.open_file("A.md", OpenAs::Kept);

    assert_eq!(titles(&app), ["A", "B"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
    assert_eq!(app.document().unwrap().relative_path, "A.md");
}

fn tab_id(app: &App, title: &str) -> app_core::TabId {
    app.tabs()
        .iter()
        .find(|tab| tab.title() == title)
        .unwrap_or_else(|| panic!("no tab named {title}"))
        .id()
}

#[test]
fn closing_the_active_tab_activates_the_tab_that_takes_its_place() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md", "C.md"]);
    for file in ["A.md", "B.md", "C.md"] {
        app.open_file(file, OpenAs::Kept);
    }
    app.open_file("B.md", OpenAs::Kept);

    app.close_tab(tab_id(&app, "B"));
    assert_eq!(titles(&app), ["A", "C"]);
    assert_eq!(active(&app).as_deref(), Some("C"));

    app.close_tab(tab_id(&app, "C"));
    assert_eq!(titles(&app), ["A"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn closing_a_tab_in_the_background_keeps_the_active_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);

    app.close_tab(tab_id(&app, "A"));

    assert_eq!(titles(&app), ["B"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
}

#[test]
fn a_moved_tab_keeps_its_new_place_through_a_relaunch() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md", "C.md", "D.md"]);
    for file in ["A.md", "B.md", "C.md"] {
        app.open_file(file, OpenAs::Kept);
    }
    app.open_file("D.md", OpenAs::Preview);
    app.activate_tab(tab_id(&app, "B"));

    app.move_tab(tab_id(&app, "A"), 2);
    assert_eq!(shown(&app), ["B", "C", "A", "D (preview)"]);
    app.move_tab(tab_id(&app, "D"), 0);
    assert_eq!(shown(&app), ["D (preview)", "B", "C", "A"]);
    // Past the end puts the tab last.
    app.move_tab(tab_id(&app, "B"), 9);
    assert_eq!(shown(&app), ["D (preview)", "C", "A", "B"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
    // A closed tab's ID moves nothing.
    let gone = tab_id(&app, "C");
    app.close_tab(gone);
    app.move_tab(gone, 0);
    assert_eq!(shown(&app), ["D (preview)", "A", "B"]);

    let mut app = relaunch(app, app_data.path());
    assert_eq!(shown(&app), ["D (preview)", "A", "B"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
    // The preview, moved, is still the one the next preview replaces.
    app.open_file("C.md", OpenAs::Preview);
    assert_eq!(shown(&app), ["C (preview)", "A", "B"]);
}

/// Each tab's title, with "(preview)" after the preview tab's.
fn shown(app: &App) -> Vec<String> {
    app.tabs()
        .iter()
        .map(|tab| {
            if tab.is_preview() {
                format!("{} (preview)", tab.title())
            } else {
                tab.title().to_owned()
            }
        })
        .collect()
}

#[test]
fn a_preview_tab_is_replaced_by_the_next_preview_in_place() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md", "C.md"]);
    app.open_file("A.md", OpenAs::Preview);
    assert_eq!(shown(&app), ["A (preview)"]);
    app.open_file("C.md", OpenAs::Kept);

    app.activate_tab(tab_id(&app, "A"));
    app.open_file("B.md", OpenAs::Preview);

    assert_eq!(shown(&app), ["B (preview)", "C"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
}

#[test]
fn a_preview_of_a_file_with_a_tab_switches_to_that_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Preview);

    app.open_file("A.md", OpenAs::Preview);

    assert_eq!(shown(&app), ["A", "B (preview)"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn a_double_click_keeps_the_preview_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    // A double-click's first click opens the preview; the second keeps it.
    app.open_file("A.md", OpenAs::Preview);
    app.open_file("A.md", OpenAs::Kept);

    app.open_file("B.md", OpenAs::Preview);

    assert_eq!(shown(&app), ["A", "B (preview)"]);
}

#[test]
fn the_first_edit_keeps_the_preview_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    app.open_file("A.md", OpenAs::Preview);

    app.keep_tab(tab_id(&app, "A"));
    app.open_file("B.md", OpenAs::Preview);

    assert_eq!(shown(&app), ["A", "B (preview)"]);
}

#[test]
fn a_new_note_opens_as_a_kept_tab_beside_the_preview() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    app.open_file("A.md", OpenAs::Preview);

    app.new_note(None);

    assert!(folder.path().join("Untitled.md").is_file());
    assert_eq!(shown(&app), ["A (preview)", "Untitled"]);
    assert_eq!(active(&app).as_deref(), Some("Untitled"));

    // The next preview still replaces the first one, not the new note.
    app.open_file("A.md", OpenAs::Preview);
    app.new_note(None);
    assert_eq!(shown(&app), ["A (preview)", "Untitled", "Untitled 1"]);
}

#[test]
fn a_duplicate_opens_as_a_kept_tab_beside_the_preview() {
    let (_app_data, folder, mut app) = opened(&["A.md", "Plan.md"]);
    app.open_file("Plan.md", OpenAs::Preview);

    app.duplicate("Plan.md");

    assert!(folder.path().join("Plan 1.md").is_file());
    assert_eq!(shown(&app), ["Plan (preview)", "Plan 1"]);
    assert_eq!(active(&app).as_deref(), Some("Plan 1"));

    app.open_file("A.md", OpenAs::Preview);
    assert_eq!(shown(&app), ["A (preview)", "Plan 1"]);
}

/// Until the Inbox (ticket 16) and plugins (ticket 24) add pages, tests
/// register their own.
fn with_pages(app: &mut App) {
    app.register_page("test-alpha", "Alpha");
    app.register_page("test-beta", "Beta");
}

#[test]
fn a_rail_click_opens_a_page_in_the_preview_tab_and_reuses_its_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);

    app.open_page("test-alpha", OpenAs::Preview);
    assert_eq!(shown(&app), ["A", "Alpha (preview)"]);
    assert_eq!(app.current_page(), "test-alpha");
    assert!(app.document().is_none());

    app.activate_tab(tab_id(&app, "A"));
    app.open_page("test-alpha", OpenAs::Preview);
    assert_eq!(shown(&app), ["A", "Alpha (preview)"]);
    assert_eq!(active(&app).as_deref(), Some("Alpha"));

    app.open_page("test-beta", OpenAs::Preview);
    assert_eq!(shown(&app), ["A", "Beta (preview)"]);
}

#[test]
fn open_in_new_tab_on_a_page_keeps_the_current_tab_in_place() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Preview);

    app.open_page("test-alpha", OpenAs::Kept);

    assert_eq!(shown(&app), ["A (preview)", "Alpha"]);
    assert_eq!(active(&app).as_deref(), Some("Alpha"));
}

#[test]
fn closing_a_page_tab_does_not_reopen_it() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    with_pages(&mut app);
    app.open_page("test-alpha", OpenAs::Preview);

    app.close_tab(tab_id(&app, "Alpha"));

    assert_eq!(titles(&app), ["Files"]);
    assert_eq!(app.current_page(), app_core::FILES_PAGE);
}

/// Files has a tab of its own, as every other page does, and it comes
/// back after a relaunch.
#[test]
fn files_opens_its_own_tab_like_any_page() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);
    app.activate_tab(tab_id(&app, "A"));

    app.open_page(app_core::FILES_PAGE, OpenAs::Preview);
    assert_eq!(shown(&app), ["A", "B", "Files (preview)"]);
    assert_eq!(active(&app).as_deref(), Some("Files"));
    assert_eq!(app.current_page(), app_core::FILES_PAGE);
    // A page's preview takes the next page's place.
    app.open_page("test-alpha", OpenAs::Preview);
    assert_eq!(shown(&app), ["A", "B", "Alpha (preview)"]);
    app.open_page(app_core::FILES_PAGE, OpenAs::Kept);
    assert_eq!(shown(&app), ["A", "B", "Alpha (preview)", "Files"]);

    let app = relaunch(app, app_data.path());
    assert_eq!(shown(&app), ["A", "B", "Alpha (preview)", "Files"]);
    assert_eq!(active(&app).as_deref(), Some("Files"));
}

/// Closing the last open file falls back to Files, which cannot itself be
/// closed when it is the only tab.
#[test]
fn closing_every_tab_falls_back_to_files() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    app.open_page(app_core::FILES_PAGE, OpenAs::Kept);
    app.close_tab(tab_id(&app, "Files"));
    app.close_tab(tab_id(&app, "A"));

    assert_eq!(active(&app).as_deref(), Some("Files"));
    assert_eq!(titles(&app), ["Files"]);
    assert_eq!(app.current_page(), app_core::FILES_PAGE);
    assert!(app.sidebar_shows_files(&app.plugin_frame()));

    // Closing the lone Files tab leaves it open.
    app.close_tab(tab_id(&app, "Files"));
    assert_eq!(titles(&app), ["Files"]);
}

/// The Files page lists one folder, folders first, then files, with the
/// folders above it; going into a folder makes it the tree's current row,
/// and a folder that becomes the tree's current row is the one listed.
#[test]
fn the_files_page_lists_a_folder_in_step_with_the_tree() {
    let (_app_data, folder, mut app) = opened(&["B.md", "a.txt", "Docs/C.md", "Docs/Old/D.md"]);
    let names = |app: &mut App| -> Vec<String> {
        app.files_listing()
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    };
    let listing = app.files_listing().unwrap().clone();
    assert_eq!(listing.folder, "");
    assert_eq!(names(&mut app), ["Docs", "a.txt", "B"]);
    assert_eq!(listing.path.len(), 1);
    assert!(listing.entries.iter().all(|entry| entry.modified.is_some()));

    app.show_files_folder("Docs");
    let listing = app.files_listing().unwrap().clone();
    assert_eq!(listing.folder, "Docs");
    assert_eq!(
        listing
            .path
            .iter()
            .map(|step| step.relative_path.as_str())
            .collect::<Vec<_>>(),
        ["", "Docs"]
    );
    assert_eq!(names(&mut app), ["Old", "C"]);
    let tree = app.tree().unwrap();
    assert_eq!(tree.focused_folder(), Some("Docs"));

    // A folder the tree moves to is the one listed; a file keeps the list.
    let tree = app.tree_mut().unwrap();
    tree.select("Docs/Old");
    assert_eq!(names(&mut app), ["D"]);
    let tree = app.tree_mut().unwrap();
    tree.select("Docs/C.md");
    assert_eq!(app.files_listing().unwrap().folder, "Docs/Old");

    // An empty folder lists nothing; going up reaches the top.
    std::fs::create_dir(folder.path().join("Empty")).unwrap();
    app.rescan();
    settle(&mut app);
    app.show_files_folder("Empty");
    assert!(app.files_listing().unwrap().entries.is_empty());
    app.show_files_folder("");
    assert_eq!(app.files_listing().unwrap().folder, "");
    assert_eq!(app.tree().unwrap().focused(), None);
    // A path that isn't a folder changes nothing.
    app.show_files_folder("B.md");
    assert_eq!(app.files_listing().unwrap().folder, "");
}

/// A file opened from the Files tab opens beside it: the Files tab, a
/// preview, is kept rather than replaced.
#[test]
fn a_file_opened_from_the_files_tab_keeps_it() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    app.open_page(app_core::FILES_PAGE, OpenAs::Preview);
    assert_eq!(shown(&app), ["Files (preview)"]);

    app.open_from_files("A.md", OpenAs::Preview);

    assert_eq!(shown(&app), ["Files", "A (preview)"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn switching_tabs_keeps_each_tab_s_place() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    let a = tab_id(&app, "A");
    // A test view reports a selection the way the editor (ticket 17) will.
    let place_a = TabPlace {
        scroll: [0.0, 480.0],
        view: Some(ViewPlace::Selection {
            anchor: 12,
            caret: 30,
        }),
    };
    app.set_tab_place(a, place_a.clone());
    app.open_page("test-alpha", OpenAs::Kept);
    let alpha = tab_id(&app, "Alpha");
    let place_alpha = TabPlace {
        scroll: [0.0, 64.0],
        view: None,
    };
    app.set_tab_place(alpha, place_alpha.clone());

    app.activate_tab(a);
    assert_eq!(app.tab_place(a), place_a);
    app.activate_tab(alpha);
    assert_eq!(app.tab_place(alpha), place_alpha);
}

#[test]
fn a_tab_that_opens_starts_at_the_top() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    app.open_file("A.md", OpenAs::Preview);
    let a = tab_id(&app, "A");
    app.set_tab_place(
        a,
        TabPlace {
            scroll: [0.0, 480.0],
            view: None,
        },
    );

    app.open_file("B.md", OpenAs::Preview);
    app.close_tab(tab_id(&app, "B"));
    app.open_file("A.md", OpenAs::Preview);

    assert_eq!(app.tab_place(tab_id(&app, "A")), TabPlace::default());
}

/// Every file under `root` with its bytes.
fn snapshot(root: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push((path.clone(), std::fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}

/// The JSON files in app data that mention `text`. The index mentions
/// file paths too, but it isn't where view state lives.
fn app_data_files_mentioning(app_data: &Path, text: &str) -> Vec<std::path::PathBuf> {
    snapshot(app_data)
        .into_iter()
        .filter(|(path, bytes)| {
            path.extension()
                .is_some_and(|extension| extension == "json")
                && String::from_utf8_lossy(bytes).contains(text)
        })
        .map(|(path, _)| path)
        .collect()
}

/// Quit by dropping `app`, then launch again on the same app data.
fn relaunch(app: App, app_data: &Path) -> App {
    drop(app);
    launch(app_data)
}

/// Launch on `app_data` with the test pages, and wait for the last
/// workspace to reopen.
fn launch(app_data: &Path) -> App {
    let mut app = App::launch(app_data);
    with_pages(&mut app);
    settle(&mut app);
    app
}

#[test]
fn tabs_come_back_with_the_last_workspace_at_launch() {
    let (app_data, folder, mut app) = opened(&["A.md", "B.md", "Docs/C.md"]);
    with_pages(&mut app);
    let before = snapshot(folder.path());
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("Docs/C.md", OpenAs::Preview);
    app.open_page("test-alpha", OpenAs::Kept);
    app.activate_tab(tab_id(&app, "C"));

    let app = relaunch(app, app_data.path());

    assert_eq!(shown(&app), ["A", "C (preview)", "Alpha"]);
    assert_eq!(active(&app).as_deref(), Some("C"));
    assert_eq!(app.document().unwrap().relative_path, "Docs/C.md");
    assert_eq!(snapshot(folder.path()), before, "the workspace changed");
    assert!(!app_data_files_mentioning(app_data.path(), "Docs/C.md").is_empty());
}

#[test]
fn reopening_the_app_shows_each_tab_s_note_text() {
    let (app_data, folder, mut app) = opened(&["Left.md", "Right.md"]);
    write(folder.path(), "Left.md", b"left text\n");
    write(folder.path(), "Right.md", b"right text\n");
    app.open_file("Left.md", OpenAs::Kept);
    app.open_file("Right.md", OpenAs::Kept);
    app.activate_tab(tab_id(&app, "Left"));

    let mut app = relaunch(app, app_data.path());

    let left = tab_id(&app, "Left");
    assert_eq!(active(&app).as_deref(), Some("Left"));
    assert_eq!(app.note(left).unwrap().text(), "left text\n");
    let right = tab_id(&app, "Right");
    app.activate_tab(right);
    assert_eq!(app.note(right).unwrap().text(), "right text\n");
}

#[test]
fn each_workspace_keeps_its_own_tabs() {
    let (_app_data, _first, mut app) = opened(&["A.md"]);
    let second = tempfile::tempdir().unwrap();
    write(second.path(), "Other.md", b"x");
    app.open_file("A.md", OpenAs::Kept);

    app.open_folder(second.path().to_owned());
    settle(&mut app);
    assert_eq!(titles(&app), ["Files"]);
    app.open_file("Other.md", OpenAs::Kept);
    let first_id = app.recents()[1].workspace_id.clone();
    app.open_recent(&first_id);
    settle(&mut app);

    assert_eq!(titles(&app), ["A"]);
}

#[test]
fn tabs_whose_file_is_gone_stay_closed_at_launch() {
    let (app_data, folder, mut app) = opened(&["A.md", "B.md", "C.md"]);
    for file in ["A.md", "B.md", "C.md"] {
        app.open_file(file, OpenAs::Kept);
    }
    app.activate_tab(tab_id(&app, "B"));
    drop(app);
    std::fs::remove_file(folder.path().join("B.md")).unwrap();

    let app = launch(app_data.path());

    assert_eq!(titles(&app), ["A", "C"]);
    assert_eq!(active(&app).as_deref(), Some("C"));
}

#[test]
fn stored_tabs_that_point_outside_the_workspace_are_dropped() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);
    drop(app);
    for path in app_data_files_mentioning(app_data.path(), "B.md") {
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace("B.md", "../B.md")).unwrap();
    }

    let app = launch(app_data.path());

    assert_eq!(titles(&app), ["A"]);
}

#[test]
fn unreadable_stored_tabs_are_dropped_without_blocking_the_launch() {
    let (app_data, _folder, mut app) = opened(&["A.md"]);
    app.open_file("A.md", OpenAs::Kept);
    drop(app);
    let stored = app_data_files_mentioning(app_data.path(), "A.md");
    assert!(!stored.is_empty());
    for path in stored {
        std::fs::write(&path, b"{ not json").unwrap();
    }

    let app = launch(app_data.path());

    assert_eq!(app.screen(), &app_core::Screen::Workspace);
    assert_eq!(titles(&app), ["Files"]);
}

/// A managed note's bytes with the stable ID `id`.
fn managed_note(id: &str) -> Vec<u8> {
    format!(
        "---\nid: {id}\ntype: note\ncreated: 2026-08-01T00:00:00Z\nupdated: \
         2026-08-01T00:00:00Z\n---\n\n# Plan\n\nThe plan.\n"
    )
    .into_bytes()
}

/// Each tab's workspace-relative path, or its page.
fn paths(app: &App) -> Vec<String> {
    app.tabs()
        .iter()
        .map(|tab| match tab.file() {
            Some(file) => file.relative_path.clone(),
            None => format!("page:{}", tab.page_id().unwrap()),
        })
        .collect()
}

fn rename(folder: &Path, from: &str, to: &str) {
    let to = folder.join(to);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::rename(folder.join(from), to).unwrap();
}

/// Rename the item at `relative_path` in the tree, as typing a name in
/// its row does.
fn rename_in_tree(app: &mut App, relative_path: &str, name: &str) {
    app.start_rename(relative_path);
    assert!(
        app.commit_rename(name),
        "the rename of {relative_path} failed"
    );
}

#[test]
fn tabs_follow_files_the_tree_renames_and_moves() {
    let (_app_data, folder, mut app) = opened(&[
        "Docs/Guide.md",
        "Docs/Deep/Notes.md",
        "B.md",
        "Archive/Old.md",
    ]);
    write(
        folder.path(),
        "Docs/Plan.md",
        &managed_note("note_01k00000000000000000000040"),
    );
    app.rescan();
    for file in [
        "Docs/Guide.md",
        "Docs/Deep/Notes.md",
        "Docs/Plan.md",
        "B.md",
    ] {
        app.open_file(file, OpenAs::Kept);
    }
    app.activate_tab(tab_id(&app, "Plan"));

    rename_in_tree(&mut app, "Docs", "Guides");
    app.move_into("Guides", "Archive");
    rename_in_tree(&mut app, "B.md", "Brief");
    app.move_into("Brief.md", "Archive");

    assert_eq!(
        paths(&app),
        [
            "Archive/Guides/Guide.md",
            "Archive/Guides/Deep/Notes.md",
            "Archive/Guides/Plan.md",
            "Archive/Brief.md",
        ]
    );
    assert_eq!(titles(&app), ["Guide", "Notes", "Plan", "Brief"]);
    assert_eq!(active(&app).as_deref(), Some("Plan"));
    assert_eq!(
        app.document().unwrap().relative_path,
        "Archive/Guides/Plan.md"
    );

    // The tabs come back where their files went.
    let app_data = _app_data.path().to_owned();
    let app = relaunch(app, &app_data);
    assert_eq!(
        paths(&app),
        [
            "Archive/Guides/Guide.md",
            "Archive/Guides/Deep/Notes.md",
            "Archive/Guides/Plan.md",
            "Archive/Brief.md",
        ]
    );
    assert_eq!(active(&app).as_deref(), Some("Plan"));
}

#[test]
fn a_managed_note_another_app_moves_keeps_its_tab() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    write(
        folder.path(),
        "Notes/Plan.md",
        &managed_note("note_01k00000000000000000000020"),
    );
    app.rescan();
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("Notes/Plan.md", OpenAs::Kept);

    rename(folder.path(), "Notes/Plan.md", "Archive/Old plan.md");
    app.rescan();

    assert_eq!(paths(&app), ["A.md", "Archive/Old plan.md"]);
    assert_eq!(titles(&app), ["A", "Old plan"]);
    assert_eq!(active(&app).as_deref(), Some("Old plan"));
}

#[test]
fn a_managed_note_follows_its_id_when_another_file_takes_its_old_path() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000031"),
    );
    app.rescan();
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app moves the note away, then writes a different file where
    // it was.
    rename(folder.path(), "Plan.md", "Archive/Plan.md");
    write(folder.path(), "Plan.md", b"Someone else's plan");
    app.rescan();

    assert_eq!(paths(&app), ["A.md", "Archive/Plan.md"]);
    assert_eq!(app.document().unwrap().relative_path, "Archive/Plan.md");
}

#[test]
fn a_note_that_loses_its_id_keeps_its_tab() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000034"),
    );
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app strips the note's front matter.
    write(folder.path(), "Plan.md", b"# Plan");
    app.rescan();

    assert_eq!(paths(&app), ["Plan.md"]);
}

#[test]
fn a_note_read_half_written_follows_its_id_when_it_moves() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    let note = managed_note("note_01k00000000000000000000035");
    write(folder.path(), "Plan.md", &note);
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app rewrites the note in place, and Noura reads it empty.
    write(folder.path(), "Plan.md", b"");
    app.rescan();
    assert_eq!(paths(&app), ["Plan.md"]);

    // The rest of the write lands, and the note moves before Noura reads
    // it whole.
    write(folder.path(), "Plan.md", &note);
    rename(folder.path(), "Plan.md", "Archive/Plan.md");
    app.rescan();

    assert_eq!(paths(&app), ["Archive/Plan.md"]);
}

#[test]
fn a_note_whose_id_another_file_shares_stays_on_its_path_while_read_half_written() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    let note = managed_note("note_01k00000000000000000000036");
    write(folder.path(), "Plan.md", &note);
    write(folder.path(), "Plan copy.md", &note);
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app rewrites the note in place, and Noura reads it empty
    // while the copy still holds the ID.
    write(folder.path(), "Plan.md", b"");
    app.rescan();
    assert_eq!(paths(&app), ["Plan.md"]);

    write(folder.path(), "Plan.md", &note);
    app.rescan();
    assert_eq!(paths(&app), ["Plan.md"]);
}

#[test]
fn a_note_copied_after_it_opened_stays_on_its_path_while_read_half_written() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    let note = managed_note("note_01k00000000000000000000037");
    write(folder.path(), "Plan.md", &note);
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app copies the note, then rewrites the original in place,
    // and Noura reads it empty.
    write(folder.path(), "Plan copy.md", &note);
    app.rescan();
    write(folder.path(), "Plan.md", b"");
    app.rescan();

    assert_eq!(paths(&app), ["Plan.md"]);
}

#[test]
fn two_tabs_that_end_up_on_one_file_become_one() {
    let (_app_data, folder, mut app) = opened(&["A.md", "C.md"]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000023"),
    );
    app.rescan();
    app.open_file("A.md", OpenAs::Preview);
    app.open_file("Plan.md", OpenAs::Kept);
    app.open_file("C.md", OpenAs::Kept);
    app.activate_tab(tab_id(&app, "Plan"));

    // Another app replaces A.md with the note you're reading.
    std::fs::remove_file(folder.path().join("A.md")).unwrap();
    rename(folder.path(), "Plan.md", "A.md");
    app.rescan();

    // The first tab stays, kept like the tab that merged into it, and
    // still shows the note.
    assert_eq!(paths(&app), ["A.md", "C.md"]);
    assert_eq!(shown(&app), ["A", "C"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
    assert_eq!(app.document().unwrap().relative_path, "A.md");
}

#[test]
fn a_moved_note_whose_id_two_files_share_closes_its_tab() {
    let (_app_data, folder, mut app) = opened(&["A.md"]);
    let note = managed_note("note_01k00000000000000000000024");
    write(folder.path(), "Plan.md", &note);
    app.rescan();
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("Plan.md", OpenAs::Kept);

    // Another app copies the note, then moves it: Noura can't tell which
    // file the tab showed.
    write(folder.path(), "Plan copy.md", &note);
    rename(folder.path(), "Plan.md", "Moved.md");
    app.rescan();

    assert_eq!(paths(&app), ["A.md"]);
}

#[test]
fn tabs_come_back_after_the_index_is_deleted() {
    let (app_data, folder, mut app) = opened(&["A.md"]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000025"),
    );
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);
    app.open_file("A.md", OpenAs::Preview);
    drop(app);
    let indexes: Vec<_> = snapshot(app_data.path())
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("index.sqlite"))
        })
        .collect();
    assert!(!indexes.is_empty());
    for index in indexes {
        std::fs::remove_file(index).unwrap();
    }

    let app = launch(app_data.path());

    assert_eq!(shown(&app), ["Plan", "A (preview)"]);
}

#[test]
fn a_file_without_an_id_that_another_app_moves_closes_its_tab() {
    let (_app_data, folder, mut app) = opened(&["A.md", "Loose.md"]);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("Loose.md", OpenAs::Kept);

    rename(folder.path(), "Loose.md", "Elsewhere/Loose.md");
    app.rescan();

    assert_eq!(paths(&app), ["A.md"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn moving_a_folder_to_the_trash_from_the_tree_closes_its_tabs() {
    let (_app_data, folder, mut app) = opened(&[
        "A.md",
        "Docs/One.md",
        "Docs/Deep/Two.md",
        "Docs copy/Three.md",
    ]);
    write(
        folder.path(),
        "Docs/Plan.md",
        &managed_note("note_01k00000000000000000000041"),
    );
    app.rescan();
    for file in [
        "Docs/One.md",
        "A.md",
        "Docs/Plan.md",
        "Docs copy/Three.md",
        "Docs/Deep/Two.md",
    ] {
        app.open_file(file, OpenAs::Kept);
    }

    app.request_trash("Docs");
    assert!(app.pending_trash().is_some());
    assert_eq!(paths(&app).len(), 5, "the folder waits for the answer");
    app.confirm_trash();

    assert!(!folder.path().join("Docs").exists());
    assert_eq!(paths(&app), ["A.md", "Docs copy/Three.md"]);
    assert_eq!(active(&app).as_deref(), Some("Three"));
}

#[test]
fn moving_a_file_to_the_trash_from_the_tree_closes_its_tab() {
    let (_app_data, folder, mut app) = opened(&["A.md", "B.md", "C.md"]);
    for file in ["A.md", "B.md", "C.md"] {
        app.open_file(file, OpenAs::Kept);
    }
    app.activate_tab(tab_id(&app, "B"));

    app.request_trash("B.md");

    assert!(!folder.path().join("B.md").exists());
    assert_eq!(paths(&app), ["A.md", "C.md"]);
    assert_eq!(active(&app).as_deref(), Some("C"));
}

#[test]
fn a_file_that_ignored_files_hides_closes_its_tab() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "scratch.log"]);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("scratch.log", OpenAs::Kept);
    assert_eq!(paths(&app), ["A.md", "scratch.log"]);

    app.open_ignored_files();
    assert!(app.add_ignored("*.log"));

    assert_eq!(paths(&app), ["A.md"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn a_folder_another_app_moves_out_of_the_workspace_closes_its_tabs() {
    let (_app_data, folder, mut app) = opened(&["A.md", "Docs/One.md", "Docs/Two.md"]);
    write(
        folder.path(),
        "Docs/Plan.md",
        &managed_note("note_01k00000000000000000000021"),
    );
    app.rescan();
    for file in ["Docs/One.md", "A.md", "Docs/Plan.md", "Docs/Two.md"] {
        app.open_file(file, OpenAs::Kept);
    }

    // A trash moves the folder out of the workspace.
    let trash = tempfile::tempdir().unwrap();
    std::fs::rename(folder.path().join("Docs"), trash.path().join("Docs")).unwrap();
    app.rescan();

    assert_eq!(paths(&app), ["A.md"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn a_managed_note_moved_while_noura_was_closed_comes_back_at_its_new_path() {
    let (app_data, folder, mut app) = opened(&[]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000022"),
    );
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);
    drop(app);

    rename(folder.path(), "Plan.md", "Done/Plan.md");
    let app = launch(app_data.path());

    assert_eq!(paths(&app), ["Done/Plan.md"]);
}

#[test]
fn a_managed_note_moved_while_noura_was_closed_follows_its_id_past_a_new_file_at_its_path() {
    let (app_data, folder, mut app) = opened(&[]);
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000032"),
    );
    app.rescan();
    app.open_file("Plan.md", OpenAs::Kept);
    drop(app);

    rename(folder.path(), "Plan.md", "Done/Plan.md");
    write(
        folder.path(),
        "Plan.md",
        &managed_note("note_01k00000000000000000000033"),
    );
    let app = launch(app_data.path());

    assert_eq!(paths(&app), ["Done/Plan.md"]);
}

/// Launch on `app_data` before any test page registers, and wait for the
/// last workspace to reopen, as when a plugin's page registers late.
fn launch_without_pages(app_data: &Path) -> App {
    let mut app = App::launch(app_data);
    settle(&mut app);
    app
}

#[test]
fn a_page_tab_comes_back_when_its_page_registers_after_launch() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    app.open_page("test-alpha", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);
    app.activate_tab(tab_id(&app, "Alpha"));
    drop(app);

    let mut app = launch_without_pages(app_data.path());
    assert_eq!(shown(&app), ["A", "B"]);
    app.register_page("test-alpha", "Alpha");

    assert_eq!(shown(&app), ["A", "Alpha", "B"]);
    assert_eq!(active(&app).as_deref(), Some("Alpha"));
}

#[test]
fn a_page_tab_stays_saved_through_a_launch_without_its_page() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_page("test-alpha", OpenAs::Kept);
    app.open_file("A.md", OpenAs::Kept);
    drop(app);

    // The page's plugin is off for one launch, and you keep working.
    let mut app = launch_without_pages(app_data.path());
    assert_eq!(shown(&app), ["A"]);
    app.open_file("B.md", OpenAs::Kept);
    let app = relaunch(app, app_data.path());

    assert_eq!(shown(&app), ["Alpha", "A", "B"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
}

#[test]
fn a_tab_you_pick_before_a_late_page_registers_stays_active() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    app.open_file("B.md", OpenAs::Kept);
    app.open_page("test-alpha", OpenAs::Kept);
    drop(app);

    let mut app = launch_without_pages(app_data.path());
    assert_eq!(active(&app).as_deref(), Some("B"));
    app.activate_tab(tab_id(&app, "A"));
    app.register_page("test-alpha", "Alpha");

    assert_eq!(shown(&app), ["A", "B", "Alpha"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
}

#[test]
fn a_new_preview_replaces_a_page_tab_waiting_as_the_preview() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);
    app.open_file("A.md", OpenAs::Kept);
    app.open_page("test-alpha", OpenAs::Preview);
    drop(app);

    let mut app = launch_without_pages(app_data.path());
    app.open_file("B.md", OpenAs::Preview);
    app.register_page("test-alpha", "Alpha");

    assert_eq!(shown(&app), ["A", "B (preview)"]);
}

#[test]
fn closing_the_last_tab_falls_back_to_files() {
    let (_app_data, _folder, mut app) = opened(&["A.md"]);
    app.open_file("A.md", OpenAs::Kept);

    app.close_tab(tab_id(&app, "A"));

    assert_eq!(titles(&app), ["Files"]);
    assert_eq!(active(&app).as_deref(), Some("Files"));
    assert!(app.document().is_none());
}

#[test]
fn reopen_closed_tab_brings_back_closed_tabs_newest_first_in_their_places() {
    let (_app_data, folder, mut app) = opened(&["A.md", "B.md", "C.md", "D.md", "Gone.md"]);
    for path in ["A.md", "B.md", "C.md", "D.md", "Gone.md"] {
        app.open_file(path, OpenAs::Kept);
    }
    let place = TabPlace {
        scroll: [0.0, 120.0],
        view: Some(ViewPlace::Selection {
            anchor: 3,
            caret: 3,
        }),
    };
    app.set_tab_place(tab_id(&app, "B"), place.clone());
    app.close_tab(tab_id(&app, "Gone"));
    app.close_tab(tab_id(&app, "B"));
    app.close_tab(tab_id(&app, "D"));
    app.close_tab(tab_id(&app, "A"));
    assert_eq!(titles(&app), ["C"]);
    std::fs::remove_file(folder.path().join("Gone.md")).unwrap();
    app.rescan();

    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "C"]);
    assert_eq!(active(&app).as_deref(), Some("A"));
    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "C", "D"]);
    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "B", "C", "D"]);
    assert_eq!(active(&app).as_deref(), Some("B"));
    // B comes back where you were in it, as a kept tab.
    assert_eq!(app.tab_place(tab_id(&app, "B")), place);
    assert!(app.tabs().iter().all(|tab| !tab.is_preview()));
    // Gone.md's file went to the trash meanwhile: it's skipped, and then
    // nothing is left to reopen.
    assert!(app.can_reopen_closed_tab());
    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "B", "C", "D"]);
    assert!(!app.can_reopen_closed_tab());
}

#[test]
fn a_closed_tab_that_is_open_again_is_skipped_and_one_that_moved_follows_its_file() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md", "C.md", "Folder/X.md"]);
    for path in ["A.md", "B.md", "C.md"] {
        app.open_file(path, OpenAs::Kept);
    }
    app.close_tab(tab_id(&app, "A"));
    app.close_tab(tab_id(&app, "B"));
    app.open_file("B.md", OpenAs::Kept);
    app.move_into("A.md", "Folder");
    assert_eq!(titles(&app), ["C", "B"]);

    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "C", "B"]);
    assert_eq!(
        app.document()
            .map(|file| file.relative_path.clone())
            .as_deref(),
        Some("Folder/A.md")
    );
}

#[test]
fn closed_tabs_come_back_with_the_window_at_launch() {
    let (app_data, _folder, mut app) = opened(&["A.md", "B.md", "C.md"]);
    for path in ["A.md", "B.md", "C.md"] {
        app.open_file(path, OpenAs::Kept);
    }
    app.close_tab(tab_id(&app, "A"));
    app.close_tab(tab_id(&app, "C"));

    let mut app = relaunch(app, app_data.path());
    assert_eq!(titles(&app), ["B"]);
    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["B", "C"]);
    app.reopen_closed_tab();
    assert_eq!(titles(&app), ["A", "B", "C"]);
    assert!(!app.can_reopen_closed_tab());
}

#[test]
fn a_window_remembers_its_last_twenty_closed_tabs() {
    let names: Vec<String> = (0..25).map(|n| format!("N{n:02}.md")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_app_data, _folder, mut app) = opened(&files);
    for name in &files {
        app.open_file(name, OpenAs::Kept);
        app.close_tab(app.active_tab().unwrap().id());
    }
    let mut reopened = 0;
    while app.can_reopen_closed_tab() {
        app.reopen_closed_tab();
        reopened += 1;
    }
    assert_eq!(reopened, 20);
    assert_eq!(app.tabs().first().map(|tab| tab.title()), Some("N05"));
}

#[test]
fn new_tab_always_opens_a_fresh_tab_and_navigates_in_place() {
    let (_app_data, _folder, mut app) = opened(&["A.md", "B.md"]);
    with_pages(&mut app);

    // Clicking `+` on the initial Files tab opens a second Files tab.
    app.new_tab();
    assert_eq!(shown(&app), ["Files", "Files"]);
    let second_id = app.tabs()[1].id();
    assert_eq!(app.active_tab().map(|tab| tab.id()), Some(second_id));

    // Opening a page while the fresh tab is active navigates that tab in place.
    app.open_page("test-alpha", OpenAs::Preview);
    assert_eq!(shown(&app), ["Files", "Alpha (preview)"]);

    // Clicking `+` while Files is already open appends a third tab rather than
    // jumping back to the existing Files tab.
    app.new_tab();
    assert_eq!(shown(&app), ["Files", "Alpha (preview)", "Files"]);
    let third_id = app.tabs()[2].id();
    assert_eq!(app.active_tab().map(|tab| tab.id()), Some(third_id));

    // Picking another page navigates the third tab in place and keeps Alpha.
    app.open_page("test-beta", OpenAs::Preview);
    assert_eq!(shown(&app), ["Files", "Alpha", "Beta (preview)"]);

    // Clicking `+` again and opening a file navigates that fourth tab in place.
    app.new_tab();
    app.open_file("A.md", OpenAs::Preview);
    assert_eq!(shown(&app), ["Files", "Alpha", "Beta", "A (preview)"]);
}

#[test]
fn tab_history_goes_back_and_forward_per_tab_and_follows_renames_and_deletes() {
    let (_app_data, folder, mut app) = opened(&["A.md", "B.md", "C.md", "D.md"]);
    assert!(!app.can_go_back());
    assert!(!app.can_go_forward());

    app.open_file("A.md", OpenAs::Preview);
    app.open_file("B.md", OpenAs::Preview);
    app.open_file("C.md", OpenAs::Preview);
    assert_eq!(shown(&app), ["C (preview)"]);
    assert!(app.can_go_back());
    assert!(!app.can_go_forward());

    app.go_back();
    assert_eq!(active(&app).as_deref(), Some("B"));
    assert!(app.can_go_back());
    assert!(app.can_go_forward());

    app.go_back();
    assert_eq!(active(&app).as_deref(), Some("A"));
    app.go_back();
    assert_eq!(active(&app).as_deref(), Some("Files"));
    assert!(!app.can_go_back());
    assert!(app.can_go_forward());

    app.go_forward();
    assert_eq!(active(&app).as_deref(), Some("A"));
    app.go_forward();
    assert_eq!(active(&app).as_deref(), Some("B"));

    // Navigating to a new destination clears forward history.
    app.open_file("D.md", OpenAs::Preview);
    assert_eq!(active(&app).as_deref(), Some("D"));
    assert!(app.can_go_back());
    assert!(!app.can_go_forward());

    // History is per-tab: a second tab starts empty, while switching back
    // restores the first tab's history.
    let first = app.tabs()[0].id();
    app.new_tab();
    assert!(!app.can_go_back());
    assert!(!app.can_go_forward());
    app.activate_tab(first);
    assert!(app.can_go_back());

    // Renames in history follow the file; deletions skip the deleted entry.
    app.go_back();
    assert_eq!(active(&app).as_deref(), Some("B"));
    rename_in_tree(&mut app, "A.md", "Renamed");
    app.go_back();
    assert_eq!(active(&app).as_deref(), Some("Renamed"));

    // Delete B.md externally, then step forward from Renamed -> skips B and lands on D.
    std::fs::remove_file(folder.path().join("B.md")).unwrap();
    settle(&mut app);
    assert!(app.run_command(
        command_id::GO_FORWARD,
        CommandSource::Palette,
        Instant::now()
    ));
    assert_eq!(active(&app).as_deref(), Some("D"));

    // Keyboard shortcuts (Cmd+[ / Cmd+] on macOS, Ctrl+[ / Ctrl+] elsewhere).
    let platform = app.platform();
    let mod_key = |key| match platform {
        app_core::Platform::MacOs => KeyPress::new(key).with_cmd(),
        app_core::Platform::Windows | app_core::Platform::Linux => KeyPress::new(key).with_ctrl(),
    };
    assert!(app.press_key(&mod_key(Key::OpenBracket), None, Instant::now()));
    assert_eq!(active(&app).as_deref(), Some("Renamed"));
    assert!(app.press_key(&mod_key(Key::CloseBracket), None, Instant::now()));
    assert_eq!(active(&app).as_deref(), Some("D"));
}
