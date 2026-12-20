//! The Files page (whose overview is the Inbox), the always-at-least-one-tab
//! invariant (no close button when only one tab is open), the `+` New tab
//! button and `Cmd+T` shortcut, and the Files in plugin sidebars setting through
//! AccessKit.

use crate::support;
use egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{NodeT as _, Queryable};
use support::{FakePicker, create_workspace, harness, settle};

type Ui = egui_kittest::Harness<'static, app_ui::NouraUi>;

/// A workspace named Garden with a folder and three notes, opened at launch.
fn opened() -> (Ui, std::path::PathBuf, tempfile::TempDir, tempfile::TempDir) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for (path, text) in [
        ("Plan.md", "plan\n"),
        ("Beds.md", "beds\n"),
        ("Docs/Guide.md", "guide\n"),
    ] {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    (harness, folder, app_data, parent)
}

fn tab_labels(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::TabList, "Tabs")
        .get_all_by_role(Role::Tab)
        .filter_map(|tab| tab.accesskit_node().label())
        .collect()
}

fn pick_new_tab_page(harness: &mut Ui, title: &str) {
    harness
        .get_by_role_and_label(Role::Button, "New tab")
        .click();
    harness.run();
    harness.get_by_role_and_label(Role::MenuItem, title).click();
    harness.run();
}

#[test]
fn files_page_shows_inbox_and_new_tab_menu_returns_to_it_from_a_note() {
    let (mut harness, _folder, _app_data, _parent) = opened();
    // An open workspace always starts with the Files/Inbox tab, with no close button.
    assert_eq!(tab_labels(&harness), ["Files"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Close Files")
            .is_none()
    );
    let doc = harness.get_by_role_and_label(Role::Region, "Document");
    doc.get_by_role_and_label(Role::Heading, "Files");
    doc.get_by_role_and_label(Role::Link, "Plan");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Opening a note replaces the default Files tab; still one tab, so no close button.
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run();
    assert_eq!(tab_labels(&harness), ["Plan (preview)"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Close Plan")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::MultilineTextInput, "Note text")
            .is_some()
    );

    // Click `+` (New tab) in the tab bar and pick Files from its Pages menu;
    // with two tabs open, close buttons appear on both.
    pick_new_tab_page(&mut harness, "Files");
    assert_eq!(tab_labels(&harness), ["Plan (preview)", "Files"]);
    harness.get_by_role_and_label(Role::Button, "Close Plan");
    harness.get_by_role_and_label(Role::Button, "Close Files");
    harness
        .get_by_role_and_label(Role::Region, "Document")
        .get_by_role_and_label(Role::Heading, "Files");
}

#[test]
fn closing_tabs_back_to_one_hides_close_button_and_cmd_t_opens_a_new_tab() {
    let (mut harness, _folder, _app_data, _parent) = opened();
    harness
        .get_by_role_and_label(Role::TreeItem, "Plan")
        .click();
    harness.run();

    // Cmd+T opens Files in a second tab, revealing close buttons.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::T);
    harness.run();
    assert_eq!(tab_labels(&harness), ["Plan (preview)", "Files"]);
    harness
        .get_by_role_and_label(Role::Button, "Close Plan")
        .click();
    harness.run();

    // Down to one tab again: Files remains open, with no close button or Close menu item.
    assert_eq!(tab_labels(&harness), ["Files"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Close Files")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Tab, "Files")
        .click_secondary();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Close")
            .is_none()
    );
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("No tabs open").is_none());
    harness
        .get_by_role_and_label(Role::Region, "Document")
        .get_by_role_and_label(Role::Heading, "Files");
}

#[test]
fn new_tab_menu_opens_pages_and_fresh_files_tabs_without_replacing_existing_tabs() {
    let (mut harness, _folder, _app_data, _parent) = opened();
    harness
        .state_mut()
        .app_mut()
        .register_page("test-tasks", "Tasks");
    harness
        .state_mut()
        .app_mut()
        .register_page("test-calendar", "Calendar");
    harness.run();

    // From the default Files tab, `+` -> Tasks opens Tasks beside Files.
    pick_new_tab_page(&mut harness, "Tasks");
    assert_eq!(tab_labels(&harness), ["Files", "Tasks"]);

    // From Tasks, `+` -> Calendar opens Calendar in a third tab.
    pick_new_tab_page(&mut harness, "Calendar");
    assert_eq!(tab_labels(&harness), ["Files", "Tasks", "Calendar"]);

    // From Calendar, `+` -> Files opens a fresh fourth tab rather than jumping back to tab 0.
    pick_new_tab_page(&mut harness, "Files");
    assert_eq!(
        tab_labels(&harness),
        ["Files", "Tasks", "Calendar", "Files"]
    );

    // Clicking Beds navigates that fresh fourth tab in place.
    harness
        .get_by_role_and_label(Role::TreeItem, "Beds")
        .click();
    harness.run();
    assert_eq!(
        tab_labels(&harness),
        ["Files", "Tasks", "Calendar", "Beds (preview)"]
    );
}

/// Files in plugin sidebars is a switch in Settings, off at first.
#[test]
fn files_in_every_sidebar_is_a_named_switch_in_settings() {
    let (mut harness, _folder, _app_data, _parent) = opened();
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Interface")
        .click();
    harness.run();
    let switch = harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Switch, "Files in plugin sidebars");
    assert_eq!(
        switch.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    switch.click();
    harness.run();
    assert!(harness.state().app().preferences().files_in_every_sidebar);
}

#[test]
fn gallery_cards_render_previews_for_images_pdfs_and_docs_and_open_on_click() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Media");
    create_workspace(app_data.path(), &folder);
    // Minimal 1x1 PNG.
    let png: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8,
        0xcf, 0xc0, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb4, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let pdf: &[u8] = b"%PDF-1.4\n\
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >> endobj\n\
4 0 obj << /Length 31 >> stream\n0.2 0.4 0.8 rg 20 20 160 160 re f\nendstream endobj\n\
xref\n0 5\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000199 00000 n \n\
trailer << /Size 5 /Root 1 0 R >>\nstartxref\n281\n%%EOF\n";
    let rtf: &[u8] = br"{\rtf1\ansi Report summary\par Second line}";
    std::fs::write(folder.join("sample.png"), png).unwrap();
    std::fs::write(folder.join("slides.pdf"), pdf).unwrap();
    std::fs::write(folder.join("brief.rtf"), rtf).unwrap();

    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    let doc = harness.get_by_role_and_label(Role::Region, "Document");
    doc.get_by_role_and_label(Role::Link, "sample.png");
    doc.get_by_role_and_label(Role::Link, "slides.pdf");
    doc.get_by_role_and_label(Role::Link, "brief.rtf");

    // Allow background preview workers to complete and re-render cleanly.
    std::thread::sleep(std::time::Duration::from_millis(250));
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Region, "Document")
        .get_by_role_and_label(Role::Link, "slides.pdf")
        .click();
    harness.run();
    assert_eq!(tab_labels(&harness), ["slides.pdf (preview)"]);
}
