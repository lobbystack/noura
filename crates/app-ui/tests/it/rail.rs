//! The rail and Open in new tab, through AccessKit.

use crate::support;
use egui::{Key, Modifiers, PointerButton, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, create_workspace, harness_registering, settle};

type Ui = Harness<'static, app_ui::NouraUi>;

/// Until plugins (ticket 24) add pages, tests register their own.
fn with_pages(app: &mut app_core::App) {
    app.register_page("test-alpha", "Alpha");
    app.register_page("test-beta", "Beta");
}

/// A workspace with two notes, opened at launch with the test pages.
fn opened(app_data: &std::path::Path, folder: &std::path::Path) -> Ui {
    create_workspace(app_data, folder);
    for name in ["One.md", "Two.md"] {
        std::fs::write(folder.join(name), b"x").unwrap();
    }
    let mut harness = harness_registering(app_data, FakePicker::default(), with_pages);
    settle(&mut harness);
    harness
}

fn page<'a>(harness: &'a Ui, title: &'a str) -> egui_kittest::Node<'a> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
}

/// The rail's page titles, top to bottom.
fn rail(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_all_by_role(Role::Link)
        .filter_map(|link| link.accesskit_node().label())
        .collect()
}

fn current(harness: &Ui) -> Option<String> {
    harness
        .get_all_by_role(Role::Link)
        .find(|link| link.accesskit_node().data().aria_current().is_some())
        .and_then(|link| link.accesskit_node().label())
}

/// Each tab's label, left to right.
fn tabs(harness: &Ui) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::TabList, "Tabs")
        .map(|list| {
            list.get_all_by_role(Role::Tab)
                .filter_map(|tab| tab.accesskit_node().label())
                .collect()
        })
        .unwrap_or_default()
}

fn selected(harness: &Ui) -> Option<String> {
    harness
        .get_all_by_role(Role::Tab)
        .find(|tab| tab.accesskit_node().is_selected() == Some(true))
        .and_then(|tab| tab.accesskit_node().label())
}

/// Open the right-click menu of `node` and choose Open in new tab.
fn open_in_new_tab(harness: &mut Ui, node: impl Fn(&Ui) -> egui_kittest::Node<'_>) {
    node(harness).click_secondary();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Open in new tab")
        .click();
    harness.run();
}

#[test]
fn the_rail_labels_its_pages_and_marks_the_current_one() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    assert_eq!(rail(&harness), ["Files", "Alpha", "Beta"]);
    assert_eq!(current(&harness).as_deref(), Some("Files"));

    page(&harness, "Alpha").click();
    harness.run();

    assert_eq!(current(&harness).as_deref(), Some("Alpha"));
    assert_eq!(tabs(&harness), ["Alpha (preview)"]);
    assert!(harness.unnamed_widgets().is_empty());
}

/// A window on `platform` drawn edge to edge, with the workspace at
/// `folder` open.
fn edge_to_edge_on(
    app_data: &std::path::Path,
    folder: &std::path::Path,
    platform: app_core::Platform,
) -> Ui {
    create_workspace(app_data, folder);
    let mut harness = support::harness_edge_to_edge(app_data, platform);
    settle(&mut harness);
    harness
}

/// The rail is as wide on every platform, and it starts under the title
/// bar row.
#[test]
fn width_is_the_same_everywhere() {
    for platform in [
        app_core::Platform::MacOs,
        app_core::Platform::Windows,
        app_core::Platform::Linux,
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let harness = edge_to_edge_on(app_data.path(), &parent.path().join("Garden"), platform);
        let rail = harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .rect();
        assert_eq!(rail.left(), 0.0, "{platform:?}");
        assert_eq!(rail.width(), 48.0, "{platform:?}");
        assert_eq!(rail.top(), 36.0, "{platform:?}");
    }
}

/// Each item, Search and Settings included, is 32 points square, 8 from
/// each of the rail's edges and 4 from the next. The first starts 8 under
/// the title bar row, and Settings ends 8 above the window's bottom.
#[test]
fn items_sit_on_the_scale() {
    for platform in [app_core::Platform::MacOs, app_core::Platform::Linux] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let mut harness = edge_to_edge_on(app_data.path(), &parent.path().join("Garden"), platform);
        harness
            .state_mut()
            .app_mut()
            .register_page("test-alpha", "Alpha");
        settle(&mut harness);
        let items: Vec<egui::Rect> = harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_all_by_role(Role::Link)
            .map(|item| item.rect())
            .collect();
        assert!(items.len() >= 2, "{items:?}");
        for item in &items {
            assert_eq!(item.size(), egui::vec2(32.0, 32.0), "{platform:?}");
            assert_eq!(item.left(), 8.0, "{platform:?}");
        }
        assert_eq!(items[0].top(), 36.0 + 8.0, "{platform:?}");
        for pair in items.windows(2) {
            assert_eq!(pair[1].top() - pair[0].bottom(), 4.0, "{platform:?}");
        }
        let search = harness.get_by_role_and_label(Role::Button, "Search").rect();
        let settings = harness
            .get_by_role_and_label(Role::Button, "Settings")
            .rect();
        let window = harness.ctx.viewport_rect();
        for foot in [search, settings] {
            assert_eq!(foot.size(), egui::vec2(32.0, 32.0), "{platform:?}");
            assert_eq!(foot.left(), 8.0, "{platform:?}");
        }
        assert_eq!(settings.top() - search.bottom(), 4.0, "{platform:?}");
        assert_eq!(window.bottom() - settings.bottom(), 8.0, "{platform:?}");
        // The sidebar's first row, the Files heading, sits level with the
        // first item.
        let files = harness.get_by_role_and_label(Role::Button, "Files").rect();
        assert_eq!(files.center().y, items[0].center().y, "{platform:?}");
    }
}

#[test]
fn open_in_new_tab_from_a_tree_file_keeps_the_current_tab() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.get_by_role_and_label(Role::TreeItem, "One").click();
    harness.run();

    open_in_new_tab(&mut harness, |harness| {
        harness.get_by_role_and_label(Role::TreeItem, "Two")
    });

    assert_eq!(tabs(&harness), ["One (preview)", "Two"]);
    assert_eq!(selected(&harness).as_deref(), Some("Two"));
}

#[test]
fn open_in_new_tab_cmd_click_and_middle_click_on_a_page_keep_the_current_tab() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.get_by_role_and_label(Role::TreeItem, "One").click();
    harness.run();

    open_in_new_tab(&mut harness, |harness| page(harness, "Alpha"));
    assert_eq!(tabs(&harness), ["One (preview)", "Alpha"]);

    page(&harness, "Beta").click_modifiers(Modifiers::COMMAND);
    harness.run();
    assert_eq!(tabs(&harness), ["One (preview)", "Alpha", "Beta"]);

    harness
        .get_by_role_and_label(Role::Button, "Close Beta")
        .click();
    harness.run();
    page(&harness, "Beta").click_button(PointerButton::Middle);
    harness.run();
    assert_eq!(tabs(&harness), ["One (preview)", "Alpha", "Beta"]);
    assert_eq!(selected(&harness).as_deref(), Some("Beta"));
}

/// Files opens a tab of its own, as every other page does: a click opens
/// it in the preview tab, and its tab shows the Inbox overview.
#[test]
fn files_opens_its_own_tab_as_the_other_pages_do() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    harness.get_by_role_and_label(Role::TreeItem, "One").click();
    harness.run();
    assert_eq!(tabs(&harness), ["One (preview)"]);

    page(&harness, "Files").click();
    harness.run();

    assert_eq!(tabs(&harness), ["Files (preview)"]);
    assert_eq!(selected(&harness).as_deref(), Some("Files (preview)"));
    assert_eq!(current(&harness).as_deref(), Some("Files"));
    let doc = harness.get_by_role_and_label(Role::Region, "Document");
    doc.get_by_role_and_label(Role::Heading, "Recent");
    let mut rows: Vec<_> = doc
        .get_all_by_role(Role::Link)
        .filter_map(|row| row.accesskit_node().label())
        .collect();
    rows.sort();
    assert_eq!(rows, ["One", "Two"]);

    page(&harness, "Alpha").click_modifiers(Modifiers::COMMAND);
    harness.run();
    assert_eq!(tabs(&harness), ["Files (preview)", "Alpha"]);
    page(&harness, "Files").click_modifiers(Modifiers::COMMAND);
    harness.run();
    assert_eq!(selected(&harness).as_deref(), Some("Files"));
}

/// A file opened from a kept Files tab opens in its own tab beside it.
#[test]
fn a_file_opened_from_the_files_tab_opens_beside_it() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    page(&harness, "Files").click_modifiers(Modifiers::COMMAND);
    harness.run();

    harness
        .get_by_role_and_label(Role::Region, "Document")
        .get_by_role_and_label(Role::Link, "One")
        .click();
    harness.run();

    assert_eq!(tabs(&harness), ["Files", "One (preview)"]);
    assert_eq!(selected(&harness).as_deref(), Some("One (preview)"));
}

fn focused_page(harness: &Ui) -> Option<String> {
    harness
        .get_all_by_role(Role::Link)
        .find(|link| link.is_focused())
        .and_then(|link| link.accesskit_node().label())
}

#[test]
fn alt_up_and_alt_down_reorder_the_rail_and_keep_focus_on_the_page() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    page(&harness, "Beta").focus();
    harness.run();

    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run();
    assert_eq!(rail(&harness), ["Files", "Beta", "Alpha"]);
    assert_eq!(focused_page(&harness).as_deref(), Some("Beta"));

    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run();
    assert_eq!(rail(&harness), ["Beta", "Files", "Alpha"]);
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run();
    assert_eq!(rail(&harness), ["Files", "Beta", "Alpha"]);
    assert_eq!(focused_page(&harness).as_deref(), Some("Beta"));
}

#[test]
fn the_keyboard_reaches_and_opens_rail_pages() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));
    page(&harness, "Files").focus();
    harness.run();

    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(focused_page(&harness).as_deref(), Some("Alpha"));
    harness.key_press(Key::Enter);
    harness.run();

    assert_eq!(current(&harness).as_deref(), Some("Alpha"));
}

/// Drag `title`'s page to `to` in steps, as a mouse does.
fn drag_page(harness: &mut Ui, title: &str, to: egui::Pos2, before_drop: impl FnOnce(&mut Ui)) {
    let from = page(harness, title).rect().center();
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    for step in 1..=4 {
        harness.hover_at(from + (to - from) * (step as f32 / 4.0));
        harness.run();
    }
    before_drop(harness);
    harness.drop_at(to);
    harness.run();
}

#[test]
fn dragging_a_page_moves_it_and_escape_cancels_the_drag() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    let above_files = page(&harness, "Files").rect().center_top() + egui::vec2(0.0, 2.0);
    drag_page(&mut harness, "Beta", above_files, |_| {});
    assert_eq!(rail(&harness), ["Beta", "Files", "Alpha"]);

    // Without Escape, this drop would put Beta after Alpha.
    let below_alpha = page(&harness, "Alpha").rect().center_bottom() - egui::vec2(0.0, 4.0);
    drag_page(&mut harness, "Beta", below_alpha, |harness| {
        harness.key_press(Key::Escape);
        harness.run();
    });
    assert_eq!(rail(&harness), ["Beta", "Files", "Alpha"]);
    assert_eq!(tabs(&harness), ["Files"], "a drag must not open the page");
}
