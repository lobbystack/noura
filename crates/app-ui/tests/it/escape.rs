//! Escape through the window, as one press at a time closes things: a
//! menu before the Settings it shows over, search before the Settings
//! under it, and the file tree's rename field without renaming.

use crate::support;
use app_core::{Platform, SearchScope};
use egui::{Event, Key, accesskit::Role};
use egui_kittest::kittest::Queryable;
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::{Ui, press, run},
    settle,
};

/// A workspace with one note, open with the file tree showing.
fn opened(app_data: &std::path::Path, folder: &std::path::Path) -> Ui {
    create_workspace(app_data, folder);
    std::fs::write(folder.join("Todo.md"), b"x").unwrap();
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_on(app_data, FakePicker::default(), system, |_| {});
    settle(&mut harness);
    harness
}

fn shows(harness: &Ui, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

#[test]
fn escape_while_renaming_in_the_tree_keeps_the_old_name_and_the_row_keeps_the_keyboard() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    let mut harness = opened(app_data.path(), &folder);
    harness
        .get_by_role_and_label(Role::TreeItem, "Todo")
        .focus();
    run(&mut harness);
    press(&mut harness, Key::Enter);
    assert!(shows(&harness, Role::TextInput, "New name for Todo"));
    harness.event(Event::Text("Done".to_owned()));
    run(&mut harness);

    press(&mut harness, Key::Escape);

    assert!(!shows(&harness, Role::TextInput, "New name for Todo"));
    assert!(harness.state().app().renaming().is_none());
    assert!(folder.join("Todo.md").exists());
    assert!(!folder.join("Done.md").exists());
    assert!(
        harness
            .get_by_role_and_label(Role::TreeItem, "Todo")
            .is_focused(),
        "the row has the keyboard again"
    );
}

#[test]
fn escape_closes_search_then_the_settings_under_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.state_mut().app_mut().open_settings();
    harness.state_mut().app_mut().open_palette(SearchScope::All);
    run(&mut harness);
    assert!(shows(&harness, Role::Dialog, "Search"));
    assert!(shows(&harness, Role::Dialog, "Settings"));

    press(&mut harness, Key::Escape);
    assert!(!shows(&harness, Role::Dialog, "Search"));
    assert!(shows(&harness, Role::Dialog, "Settings"));

    press(&mut harness, Key::Escape);
    assert!(!shows(&harness, Role::Dialog, "Settings"));
}

#[test]
fn escape_closes_a_menu_in_settings_before_settings() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.state_mut().app_mut().open_settings_at("speech");
    run(&mut harness);
    harness.get_by_label("Language").click();
    run(&mut harness);
    assert!(egui::Popup::is_any_open(&harness.ctx), "the menu opens");

    press(&mut harness, Key::Escape);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert!(shows(&harness, Role::Dialog, "Settings"));

    press(&mut harness, Key::Escape);
    assert!(!shows(&harness, Role::Dialog, "Settings"));
}
