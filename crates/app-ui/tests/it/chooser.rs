//! The chooser shown when no workspace is open, through AccessKit.

use crate::support;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use support::{FakePicker, harness, settle};

#[test]
fn with_no_recent_workspace_the_chooser_offers_open_folder() {
    let app_data = tempfile::tempdir().unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());

    harness.run();

    harness.get_by_role_and_label(Role::Button, "Open folder…");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "New workspace…")
            .is_none()
    );
    assert!(harness.query_by_label("Recent").is_none());
    assert!(harness.unnamed_widgets().is_empty());
}

#[test]
fn open_folder_opens_the_picked_folder() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("Plants.md"), b"x").unwrap();
    let picker = FakePicker::default();
    picker.answer(Some(&folder));
    let mut harness = harness(app_data.path(), picker.clone());
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Open folder…")
        .click();
    settle(&mut harness);

    assert_eq!(*picker.titles.lock().unwrap(), ["Open a folder"]);
    harness.get_by_role_and_label(Role::TreeItem, "Plants");
    harness.get_by_label_contains("Garden");
}

#[test]
fn open_folder_initializes_a_plain_folder_as_a_workspace() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Lab notes");
    std::fs::create_dir(&folder).unwrap();
    let picker = FakePicker::default();
    picker.answer(Some(&folder));
    let mut harness = harness(app_data.path(), picker.clone());
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Open folder…")
        .click();
    settle(&mut harness);

    assert_eq!(*picker.titles.lock().unwrap(), ["Open a folder"]);
    let manifest = std::fs::read_to_string(folder.join(".noura/workspace.yaml")).unwrap();
    assert!(!manifest.contains("name"), "{manifest}");
    harness.get_by_label_contains("Lab notes");
}
