//! The workspace switcher at the foot of the rail, through AccessKit.

use crate::support;
use egui::accesskit::{HasPopup, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{FakePicker, create_workspace, harness, settle};

#[test]
fn the_switcher_lists_recent_workspaces_and_opens_another() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let first = parent.path().join("First");
    create_workspace(app_data.path(), &first);
    std::fs::write(first.join("Only in first.md"), b"x").unwrap();
    create_workspace(app_data.path(), &parent.path().join("Second"));
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);

    harness
        .get_by_role_and_label(Role::Button, "Workspace: Second")
        .click();
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::MenuItem, "Second")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_role_and_label(Role::MenuItem, "Open folder…");
    harness.get_by_role_and_label(Role::MenuItem, "New workspace…");
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, app_core::Platform::current().reveal_label())
            .is_none(),
        "the switcher offers no reveal item"
    );
    assert!(harness.query_by_label("Remove from recents").is_none());
    let options = harness.get_by_role_and_label(Role::Button, "Options for First");
    assert_eq!(
        options.accesskit_node().data().has_popup(),
        Some(HasPopup::Menu)
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Options for Second")
            .is_none()
    );
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::MenuItem, "First")
        .click();
    settle(&mut harness);

    harness.get_by_role_and_label(Role::Button, "Workspace: First");
    harness.get_by_role_and_label(Role::TreeItem, "Only in first");
}

#[test]
fn another_workspace_opens_with_its_tree_scrolled_to_the_top() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    for name in ["First", "Second"] {
        let folder = parent.path().join(name);
        create_workspace(app_data.path(), &folder);
        for index in 0..200 {
            std::fs::write(folder.join(format!("{name} {index:03}.txt")), b"x").unwrap();
        }
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "Second 000.txt")
        .focus();
    harness.run();
    harness.key_press(egui::Key::End);
    harness.run();
    assert!(harness.query_by_label("Second 000.txt").is_none());

    harness
        .get_by_role_and_label(Role::Button, "Workspace: Second")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "First")
        .click();
    settle(&mut harness);

    harness.get_by_role_and_label(Role::TreeItem, "First 000.txt");
}

#[test]
fn remove_from_recents_in_the_switcher_drops_the_entry() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let first = parent.path().join("First");
    create_workspace(app_data.path(), &first);
    create_workspace(app_data.path(), &parent.path().join("Second"));
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Workspace: Second")
        .click();
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Options for First")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Workspace: Second");
    harness
        .get_by_role_and_label(Role::MenuItem, "Remove from recents")
        .click();
    harness.run();

    assert!(harness.query_by_label("First").is_none());
    assert!(harness.query_by_label("Remove from recents").is_none());
    assert!(first.join(".noura/workspace.yaml").is_file());
    harness
        .get_by_role_and_label(Role::Button, "Workspace: Second")
        .click();
    harness.run();
    assert!(harness.query_by_label("First").is_none());
}

#[test]
fn a_workspace_options_menu_removes_only_that_workspace() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    for name in ["First", "Second", "Third"] {
        create_workspace(app_data.path(), &parent.path().join(name));
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Workspace: Third")
        .click();
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Options for Second")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Remove from recents")
        .click();
    harness.run();

    assert!(harness.query_by_label("Second").is_none());
    harness
        .get_by_role_and_label(Role::Button, "Workspace: Third")
        .click();
    harness.run();
    assert!(harness.query_by_label("Second").is_none());
    harness.get_by_role_and_label(Role::MenuItem, "First");
    assert!(
        harness
            .get_by_role_and_label(Role::MenuItem, "Third")
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn open_folder_from_the_switcher_creates_a_workspace_from_a_plain_folder() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Current"));
    let fresh = parent.path().join("Fresh start");
    std::fs::create_dir(&fresh).unwrap();
    let picker = FakePicker::default();
    picker.answer(Some(&fresh));
    let mut harness = harness(app_data.path(), picker);
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Workspace: Current")
        .click();
    harness.run();

    harness
        .get_by_role_and_label(Role::MenuItem, "Open folder…")
        .click();
    settle(&mut harness);
    assert!(!fresh.join(".noura").exists());
    harness
        .get_by_role_and_label(Role::Button, "Open folder")
        .click();
    settle(&mut harness);

    harness.get_by_role_and_label(Role::Button, "Workspace: Fresh start");
}

#[test]
fn new_workspace_from_the_switcher_shows_over_the_open_one_and_escape_leaves_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let current = parent.path().join("Current");
    create_workspace(app_data.path(), &current);
    std::fs::write(current.join("Plan.md"), b"x").unwrap();
    let picker = FakePicker::default();
    picker.answer(Some(parent.path()));
    let mut harness = harness(app_data.path(), picker);
    settle(&mut harness);
    let start = |harness: &mut egui_kittest::Harness<'static, app_ui::NouraUi>| {
        harness
            .get_by_role_and_label(Role::Button, "Workspace: Current")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "New workspace…")
            .click();
        settle(harness);
    };
    start(&mut harness);
    harness.get_by_role_and_label(Role::Dialog, "New workspace");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_role(Role::Dialog).is_none());
    harness.get_by_role_and_label(Role::TreeItem, "Plan");

    start(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Change…")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Continue")
        .click();
    settle(&mut harness);
    // Over a card, Escape closes the card alone.
    harness
        .get_by_role_and_label(Role::Button, "About Tasks")
        .click();
    harness.step();
    harness.step();
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_role_and_label(Role::Dialog, "Choose your plugins");
    harness
        .get_by_role_and_label(Role::Button, "Create workspace")
        .click();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Button, "Workspace: My workspace");
    assert!(current.join("Plan.md").is_file());
}
