//! The side panel across launches: its tabs come back with the window, and
//! it never comes back empty unless it was.

use crate::support::settle;
use std::path::Path;

use app_core::{App, OpenAs, Tab};
use tempfile::TempDir;

const PLAN: &[u8] = b"---\nid: note_01jbcdefghjkmnpqrstvwxyz0a\ntype: note\ncreated: 2026-08-01T00:00:00Z\nupdated: 2026-08-01T00:00:00Z\n---\nPlan\n";

/// A workspace holding two notes, opened in a fresh app.
fn opened() -> (TempDir, TempDir, App) {
    let app_data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("Main.md"), b"m").unwrap();
    std::fs::write(folder.path().join("Side.md"), b"s").unwrap();
    let mut app = App::launch(app_data.path());
    app.open_folder(folder.path().to_owned());
    settle(&mut app);
    (app_data, folder, app)
}

/// Launch on `app_data` and wait for the last workspace to reopen.
fn launch(app_data: &Path) -> App {
    let mut app = App::launch(app_data);
    settle(&mut app);
    app
}

fn side(app: &App) -> Vec<&str> {
    app.side_tabs().iter().map(Tab::title).collect()
}

fn active(app: &App) -> Option<&str> {
    app.active_side_tab().map(Tab::title)
}

fn shown(app: &App) -> bool {
    app.layout().side_panel_shown
}

/// The saved view of the app's one workspace, changed by `change`.
fn edit_view(app_data: &Path, change: impl FnOnce(&mut serde_json::Value)) {
    let workspace = std::fs::read_dir(app_data.join("workspaces"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let path = workspace.path().join("view-state.json");
    let mut view = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    change(&mut view);
    std::fs::write(path, view.to_string()).unwrap();
}

#[test]
fn the_side_panel_s_tabs_come_back_at_launch() {
    let (app_data, _folder, mut app) = opened();
    app.open_file("Main.md", OpenAs::Kept);
    app.open_file_in_side_panel("Side.md");
    app.open_file_in_side_panel("Main.md");
    app.open_page_in_side_panel("files");
    app.activate_side_tab(app.side_tabs()[0].id());
    drop(app);

    let app = launch(app_data.path());

    assert!(shown(&app));
    assert_eq!(side(&app), ["Side", "Main", "Files"]);
    assert_eq!(active(&app), Some("Side"));
    let tab = app.active_side_tab().unwrap().id();
    assert_eq!(app.note(tab).unwrap().text(), "s");
    assert_eq!(app.active_tab().map(Tab::title), Some("Main"));
}

#[test]
fn a_hidden_or_an_empty_side_panel_comes_back_as_it_was() {
    let (app_data, _folder, mut app) = opened();
    app.open_file_in_side_panel("Side.md");
    app.toggle_side_panel();
    drop(app);

    let mut app = launch(app_data.path());
    assert!(!shown(&app));
    assert_eq!(side(&app), ["Side"]);

    app.toggle_side_panel();
    app.close_side_tab(app.side_tabs()[0].id());
    drop(app);

    let app = launch(app_data.path());
    assert!(shown(&app), "it was open and empty");
    assert!(side(&app).is_empty());
}

#[test]
fn a_side_note_moved_while_noura_was_closed_comes_back_where_it_is() {
    let (app_data, folder, mut app) = opened();
    std::fs::write(folder.path().join("Plan.md"), PLAN).unwrap();
    app.rescan();
    app.open_file_in_side_panel("Plan.md");
    app.open_file_in_side_panel("Side.md");
    drop(app);
    std::fs::create_dir(folder.path().join("Done")).unwrap();
    std::fs::rename(
        folder.path().join("Plan.md"),
        folder.path().join("Done/Plan 2.md"),
    )
    .unwrap();
    std::fs::remove_file(folder.path().join("Side.md")).unwrap();

    let app = launch(app_data.path());

    assert!(shown(&app));
    assert_eq!(side(&app), ["Plan 2"]);
    let file = app.active_side_tab().and_then(Tab::file).unwrap();
    assert_eq!(file.relative_path, "Done/Plan 2.md");
}

#[test]
fn the_side_panel_stays_closed_when_its_only_file_is_gone() {
    let (app_data, folder, mut app) = opened();
    app.open_file_in_side_panel("Side.md");
    drop(app);
    std::fs::remove_file(folder.path().join("Side.md")).unwrap();

    let app = launch(app_data.path());
    assert!(!shown(&app));
    drop(app);

    // And at every launch after that.
    assert!(!shown(&launch(app_data.path())));
}

#[test]
fn a_plugin_s_page_brings_the_side_panel_back_once_it_registers() {
    let (app_data, _folder, mut app) = opened();
    app.register_page("test-alpha", "Alpha");
    app.register_page("test-beta", "Beta");
    app.open_page_in_side_panel("test-alpha");
    app.open_page_in_side_panel("test-beta");
    drop(app);

    // A launch without the plugin keeps the panel for later.
    let app = launch(app_data.path());
    assert!(!shown(&app), "nothing to show yet");
    drop(app);

    let mut app = launch(app_data.path());
    app.register_page("test-alpha", "Alpha");
    assert!(shown(&app));
    assert_eq!(active(&app), Some("Alpha"));
    app.register_page("test-beta", "Beta");
    assert_eq!(side(&app), ["Alpha", "Beta"]);
    assert_eq!(active(&app), Some("Beta"), "the tab you left on");
}

#[test]
fn a_view_saved_without_a_side_panel_or_with_one_noura_cant_read_opens_without_it() {
    let (app_data, _folder, mut app) = opened();
    app.open_file("Main.md", OpenAs::Kept);
    app.open_file_in_side_panel("Side.md");
    drop(app);
    let layout = app_data.path().join("layout.json");
    // As 0.8.0 left it: open in the layout, and no tabs anywhere.
    std::fs::write(&layout, br#"{"sidePanelShown":true}"#).unwrap();
    edit_view(app_data.path(), |view| {
        let window = view["windows"][0].as_object_mut().unwrap();
        assert!(window.remove("sidePanel").is_some());
    });

    let mut app = launch(app_data.path());
    assert!(!shown(&app));
    assert_eq!(app.active_tab().map(Tab::title), Some("Main"));
    app.open_file_in_side_panel("Side.md");
    drop(app);

    edit_view(app_data.path(), |view| {
        view["windows"][0]["sidePanel"]["tabs"] = serde_json::json!([7]);
    });
    assert!(!shown(&launch(app_data.path())));
    edit_view(app_data.path(), |view| {
        view["windows"][0]["sidePanel"] = serde_json::json!("open");
    });
    let app = launch(app_data.path());
    assert!(!shown(&app));
    assert_eq!(app.active_tab().map(Tab::title), Some("Main"));
}

#[test]
fn each_workspace_and_window_keeps_its_own_side_panel() {
    let (app_data, _folder, mut app) = opened();
    app.open_file_in_side_panel("Side.md");
    let mut second = app.new_window().unwrap();
    assert!(!shown(&second), "a new window has nothing in it");
    second.open_file("Main.md", OpenAs::Kept);
    drop(app);
    drop(second);

    let mut app = launch(app_data.path());
    let others = app.take_opened_windows();
    assert_eq!((shown(&app), side(&app)), (true, vec!["Side"]));
    assert_eq!(others.len(), 1);
    assert!(!shown(&others[0]));
    drop(others);

    let elsewhere = tempfile::tempdir().unwrap();
    app.open_folder(elsewhere.path().to_owned());
    settle(&mut app);
    assert!(!shown(&app));
    let first = app.recents()[1].workspace_id.clone();
    app.open_recent(&first);
    settle(&mut app);
    assert_eq!((shown(&app), side(&app)), (true, vec!["Side"]));
}

/// On macOS the last window closed hides, and its tabs close.
#[test]
fn the_last_window_s_side_panel_closes_with_its_tabs() {
    let (app_data, _folder, mut app) = opened();
    app.hide_when_last_closes(true);
    app.open_file_in_side_panel("Side.md");

    app.close_window();
    settle(&mut app);

    assert!(side(&app).is_empty());
    assert!(!shown(&app));
    drop(app);
    assert!(!shown(&launch(app_data.path())));
}
