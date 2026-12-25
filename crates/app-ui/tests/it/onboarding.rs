//! The dialog that opens before any workspace, through AccessKit: from
//! its first button to typing in the new workspace.

use std::sync::Arc;

use crate::support;
use app_core::{Platform, settings_section};
use app_ui::NouraUi;
use egui::{Event, Key, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable},
};
use support::{FakePicker, FakeSystem, harness, harness_with, settle, wait_until};

fn press(harness: &mut Harness<'static, NouraUi>, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    settle(harness);
}

/// A computer whose Documents folder is `documents`.
fn computer(documents: &std::path::Path) -> Arc<FakeSystem> {
    let system = FakeSystem::new(Platform::current());
    *system.documents.lock().unwrap() = Some(documents.to_owned());
    system
}

#[test]
fn enter_alone_makes_a_workspace_with_a_note_ready_to_type_in() {
    let app_data = tempfile::tempdir().unwrap();
    let documents = tempfile::tempdir().unwrap();
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        computer(documents.path()),
    );
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Dialog, "Welcome to Noura");
    assert!(harness.unnamed_widgets().is_empty());
    for step in ["New workspace", "Choose your plugins"] {
        harness.key_press(Key::Enter);
        settle(&mut harness);
        harness.get_by_role_and_label(Role::Dialog, step);
        assert!(harness.unnamed_widgets().is_empty(), "{step}");
        assert_eq!(std::fs::read_dir(documents.path()).unwrap().count(), 0);
    }
    harness.key_press(Key::Enter);
    settle(&mut harness);

    assert!(harness.query_by_role(Role::Dialog).is_none());
    harness.get_by_role_and_label(Role::Button, "Workspace: My workspace");
    harness.event(Event::Text("Milk and bread".into()));
    harness.run();
    let app = harness.state().app();
    let tab = app.active_tab().unwrap().id();
    assert_eq!(app.note(tab).unwrap().text().trim(), "Milk and bread");
}

/// Click where `label`'s button is, as a mouse does.
fn click(harness: &mut Harness<'static, NouraUi>, label: &str) {
    let button = harness.get_by_role_and_label(Role::Button, label);
    let pos = button.rect().center();
    harness.event(Event::PointerMoved(pos));
    harness.step();
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    settle(harness);
}

#[test]
fn a_mouse_alone_makes_a_workspace() {
    let app_data = tempfile::tempdir().unwrap();
    let documents = tempfile::tempdir().unwrap();
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        computer(documents.path()),
    );
    settle(&mut harness);
    click(&mut harness, "New workspace");
    click(&mut harness, "Continue");
    click(&mut harness, "Create workspace");
    harness.get_by_role_and_label(Role::Button, "Workspace: My workspace");
}

#[test]
fn a_plain_folder_opens_with_the_plugins_left_on_and_shows_its_files() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("Plants.md"), b"x").unwrap();
    let picker = FakePicker::default();
    picker.answer(Some(&folder));
    let mut harness = harness(app_data.path(), picker.clone());
    settle(&mut harness);

    press(&mut harness, "Open a folder");
    assert_eq!(*picker.titles.lock().unwrap(), ["Open a folder"]);
    harness
        .get_by_role_and_label(Role::Switch, "Calendar")
        .click();
    harness.run();
    assert!(!folder.join(".noura").exists());
    press(&mut harness, "Open folder");

    harness.get_by_role_and_label(Role::TreeItem, "Plants");
    let manifest = std::fs::read_to_string(folder.join(".noura/workspace.yaml")).unwrap();
    assert!(!manifest.contains("- calendar"), "{manifest}");
    assert!(manifest.contains("- tasks"), "{manifest}");
}

#[test]
fn a_taken_name_says_so_and_opens_that_folder() {
    let app_data = tempfile::tempdir().unwrap();
    let documents = tempfile::tempdir().unwrap();
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        computer(documents.path()),
    );
    settle(&mut harness);
    press(&mut harness, "New workspace");
    std::fs::create_dir(documents.path().join("Home")).unwrap();
    harness.event(Event::Text("Home".into()));
    // The disk answers on a thread of its own, which settling doesn't wait for.
    wait_until(&mut harness, |harness| {
        harness
            .query_by_label("A folder with this name is already here.")
            .is_some()
    });
    let next = harness.get_by_role_and_label(Role::Button, "Continue");
    assert!(next.accesskit_node().is_disabled());
    press(&mut harness, "Open it");
    harness.get_by_role_and_label(Role::Dialog, "Choose your plugins");
    press(&mut harness, "Back");
    harness.get_by_role_and_label(Role::Dialog, "Welcome to Noura");
}

#[test]
fn a_synced_workspace_starts_at_sign_in_with_nothing_open() {
    let app_data = tempfile::tempdir().unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    press(&mut harness, "Open a synced workspace");

    let app = harness.state().app();
    assert!(app.workspace().is_none());
    assert_eq!(
        app.settings().unwrap().section,
        settings_section::SYNC_ACCOUNT
    );
    harness.get_by_role_and_label(Role::Button, "Sign in with your browser");
    assert!(harness.unnamed_widgets().is_empty());
    harness.key_press(Key::Escape);
    harness.run();
    harness.get_by_role_and_label(Role::Dialog, "Welcome to Noura");
    assert!(
        harness
            .query_by_label("Sign in with your browser")
            .is_none()
    );
}

#[test]
fn the_synced_way_in_goes_once_there_are_recent_workspaces() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let last = parent.path().join("Last");
    support::create_workspace(app_data.path(), &last);
    std::fs::rename(&last, parent.path().join("Away")).unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Dialog, "Can\u{2019}t open Last");
    assert!(harness.query_by_label("Open a synced workspace").is_none());
}
