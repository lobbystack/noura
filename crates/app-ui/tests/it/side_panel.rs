//! The side panel's file browser through AccessKit: its own open folders,
//! its filter, and a file that opens in the side panel as a tab drawn as
//! the tab bar draws its tabs.

use crate::support;
use egui::{Event, Modifiers, PointerButton, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::{FakePicker, create_workspace, harness, settle};

type Ui = Harness<'static, app_ui::NouraUi>;

fn opened(app_data: &std::path::Path, folder: &std::path::Path) -> Ui {
    create_workspace(app_data, folder);
    std::fs::create_dir_all(folder.join("Plans")).unwrap();
    std::fs::write(folder.join("Plans/Garden.md"), b"g").unwrap();
    std::fs::write(folder.join("Inbox.md"), b"i").unwrap();
    let mut harness = harness(app_data, FakePicker::default());
    settle(&mut harness);
    harness
}

/// The names the side panel's menu lists.
fn listed(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Navigation, "Side panel navigation")
        .query_all(By::new().role(Role::TreeItem))
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

#[test]
fn the_side_panel_browses_and_filters_files_and_opens_one_beside_the_note() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    settle(&mut harness);
    harness.get_by_label("Open a page");
    assert!(
        harness
            .query_by_label("Choose a page to show in the side panel.")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Show side panel navigation")
        .click();
    settle(&mut harness);
    assert_eq!(listed(&harness), ["Plans", "Inbox"]);

    // A folder opens in the side panel only.
    harness
        .get_by_role_and_label(Role::Navigation, "Side panel navigation")
        .get_by_role_and_label(Role::TreeItem, "Plans")
        .click();
    settle(&mut harness);
    assert_eq!(listed(&harness), ["Plans", "Garden", "Inbox"]);
    assert!(
        harness
            .get_by_role_and_label(Role::Tree, "Files")
            .query_by_role_and_label(Role::TreeItem, "Garden")
            .is_none(),
        "the sidebar's folder stays closed"
    );

    let filter = harness.get_by_label("Filter files");
    filter.focus();
    filter.type_text("gard");
    settle(&mut harness);
    assert_eq!(listed(&harness), ["Garden"]);

    harness
        .get_by_role_and_label(Role::Navigation, "Side panel navigation")
        .get_by_role_and_label(Role::TreeItem, "Garden")
        .click();
    settle(&mut harness);
    // The side tab is the tab bar's: selected, reached by the keyboard,
    // and closed by its button.
    let tab = harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .get_by_role_and_label(Role::Tab, "Garden");
    assert!(tab.accesskit_node().is_selected().unwrap_or(false));
    tab.focus();
    settle(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .get_by_role_and_label(Role::Tab, "Garden")
            .accesskit_node()
            .is_focused()
    );
    harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .get_by_role_and_label(Role::Button, "Close Garden")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .query_by_role_and_label(Role::Tab, "Garden")
            .is_none()
    );
}

#[test]
fn hiding_the_side_panel_does_not_flash_show_side_panel_in_the_same_frame() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    settle(&mut harness);

    let hide_center = harness
        .get_by_role_and_label(Role::Button, "Hide side panel")
        .rect()
        .center();
    harness.event(Event::PointerMoved(hide_center));
    harness.step();
    harness.event(Event::PointerButton {
        pos: hide_center,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(Event::PointerButton {
        pos: hide_center,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    // Single frame on click release: side_panel::show toggled layout off,
    // and title_bar_end must not draw a 1-frame ghost Show side panel button.
    harness.step();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Show side panel")
            .is_none(),
        "Show side panel flashed in the same frame Hide side panel was clicked"
    );

    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Hide side panel")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "Show side panel");
}

#[test]
fn side_panel_resize_keeps_room_for_center_pane_and_centers_empty_pages() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let mut harness = opened(app_data.path(), &parent.path().join("Garden"));

    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    settle(&mut harness);

    let panel_rect = harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .rect();
    let buttons: Vec<egui::Rect> = harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .query_all(By::new().role(Role::Button))
        .filter(|node| {
            let label = node.accesskit_node().label().unwrap_or_default();
            label != "Show side panel navigation"
                && label != "New side tab"
                && label != "Hide side panel"
        })
        .map(|node| node.rect())
        .collect();
    assert!(!buttons.is_empty(), "expected quick-open page buttons");
    let first_y = buttons[0].center().y;
    let first_row: Vec<egui::Rect> = buttons
        .into_iter()
        .filter(|rect| (rect.center().y - first_y).abs() < 2.0)
        .collect();
    let row_left = first_row
        .iter()
        .map(|rect| rect.left())
        .fold(f32::INFINITY, f32::min);
    let row_right = first_row
        .iter()
        .map(|rect| rect.right())
        .fold(f32::NEG_INFINITY, f32::max);
    let row_center = (row_left + row_right) / 2.0;
    assert!(
        (row_center - panel_rect.center().x).abs() <= 2.0,
        "quick-open row center {row_center} != panel center {}",
        panel_rect.center().x
    );

    let drag_start = egui::pos2(panel_rect.left(), panel_rect.center().y);
    let drag_end = egui::pos2(100.0, panel_rect.center().y);
    harness.event(Event::PointerMoved(drag_start));
    harness.step();
    harness.event(Event::PointerButton {
        pos: drag_start,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    harness.event(Event::PointerMoved(drag_end));
    harness.step();
    harness.event(Event::PointerButton {
        pos: drag_end,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    settle(&mut harness);

    let resized_rect = harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .rect();
    let viewport_width = harness.ctx.viewport_rect().width();
    let left_width = 48.0 + harness.state().app().layout().sidebar_width;
    let center_width = viewport_width - left_width - resized_rect.width();
    assert!(
        center_width >= 359.0,
        "expected center pane >= 359 px, got {center_width} (viewport={viewport_width}, left={left_width}, side={})",
        resized_rect.width()
    );
}
