//! Escape through the window, as one press at a time closes what shows on
//! top: a menu before the Settings it shows over, search before the
//! Settings under it, search before a menu it covers, and the file tree's
//! rename field without renaming.

use crate::support;
use app_core::{Platform, SearchScope};
use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::Queryable;
use support::{
    FakePicker, FakeSystem, create_workspace, harness_on, kit::Ui, press, press_with, settle,
};

/// A workspace with one note, open with the file tree showing.
fn opened(app_data: &std::path::Path, folder: &std::path::Path) -> Ui {
    opened_on(app_data, folder, Platform::current())
}

/// [`opened`] with `platform`'s keys.
fn opened_on(app_data: &std::path::Path, folder: &std::path::Path, platform: Platform) -> Ui {
    create_workspace(app_data, folder);
    std::fs::write(folder.join("Todo.md"), b"x").unwrap();
    let system = FakeSystem::new(platform);
    let mut harness = harness_on(app_data, FakePicker::default(), system, |_| {});
    settle(&mut harness);
    harness
}

fn shows(harness: &Ui, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

/// The tree renames on Return on macOS, as in Finder, and on F2 on
/// Windows and Linux, where Enter opens the row.
#[test]
fn escape_while_renaming_in_the_tree_keeps_the_old_name_and_the_row_keeps_the_keyboard() {
    for (platform, rename) in [
        (Platform::MacOs, Key::Enter),
        (Platform::Windows, Key::F2),
        (Platform::Linux, Key::F2),
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("Garden");
        let mut harness = opened_on(app_data.path(), &folder, platform);
        harness
            .get_by_role_and_label(Role::TreeItem, "Todo")
            .focus();
        settle(&mut harness);
        press(&mut harness, rename);
        assert!(
            shows(&harness, Role::TextInput, "New name for Todo"),
            "{rename:?} starts a rename on {platform:?}"
        );
        harness.event(Event::Text("Done".to_owned()));
        settle(&mut harness);

        press(&mut harness, Key::Escape);

        assert!(
            !shows(&harness, Role::TextInput, "New name for Todo"),
            "{platform:?}"
        );
        assert!(harness.state().app().renaming().is_none(), "{platform:?}");
        assert!(folder.join("Todo.md").exists(), "{platform:?}");
        assert!(!folder.join("Done.md").exists(), "{platform:?}");
        assert!(
            harness
                .get_by_role_and_label(Role::TreeItem, "Todo")
                .is_focused(),
            "the row has the keyboard again on {platform:?}"
        );
    }
}

#[test]
fn escape_closes_search_then_the_settings_under_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.state_mut().app_mut().open_settings();
    harness.state_mut().app_mut().open_palette(SearchScope::All);
    settle(&mut harness);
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
    settle(&mut harness);
    harness.get_by_label("Language").click();
    settle(&mut harness);
    assert!(egui::Popup::is_any_open(&harness.ctx), "the menu opens");

    press(&mut harness, Key::Escape);
    assert!(!egui::Popup::is_any_open(&harness.ctx));
    assert!(shows(&harness, Role::Dialog, "Settings"));

    press(&mut harness, Key::Escape);
    assert!(!shows(&harness, Role::Dialog, "Settings"));
}

/// Search draws over a menu that was open when it opened, so the menu
/// closes, and Escape closes search, then nothing is left open.
#[test]
fn search_opened_over_a_menu_closes_on_the_first_escape() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness
        .get_by_role_and_label(Role::Button, "New tab")
        .click();
    settle(&mut harness);
    assert!(shows(&harness, Role::MenuItem, "Files"), "the menu opens");

    press_with(&mut harness, Modifiers::COMMAND, Key::K);
    assert!(shows(&harness, Role::Dialog, "Search"));
    assert!(
        !egui::Popup::is_any_open(&harness.ctx),
        "the menu under search closes"
    );

    press(&mut harness, Key::Escape);
    assert!(!shows(&harness, Role::Dialog, "Search"));
    assert!(!shows(&harness, Role::MenuItem, "Files"));
    assert_eq!(harness.state().app().tabs().len(), 1);
}
