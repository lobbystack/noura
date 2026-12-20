//! The real plugin pages as tabs, through AccessKit: Calendar, Tasks and
//! the Inbox share the preview tab, Open in new tab keeps one, closing the
//! last page tab reopens nothing, and a relaunch comes back on the plugin
//! page you left, drawn.

use crate::support;
use std::path::Path;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    FakePicker, create_workspace, harness,
    kit::{Ui, labels, open_page},
    plugins, settle, wait_until,
};

struct Folders {
    app_data: tempfile::TempDir,
    _parent: tempfile::TempDir,
}

/// A workspace with Tasks, Calendar and Projects installed and on, or
/// `None` when they aren't built.
fn workspace() -> Option<Folders> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let shipped = [plugins::TASKS, plugins::CALENDAR, plugins::PROJECTS];
    plugins::install_shipped(app_data.path(), parent.path(), &shipped, true)?;
    Some(Folders {
        app_data,
        _parent: parent,
    })
}

fn launch(app_data: &Path) -> Ui {
    let mut harness = harness(app_data, FakePicker::default());
    settle(&mut harness);
    wait_until(&mut harness, |harness| {
        ["Tasks", "Calendar", "Projects"]
            .iter()
            .all(|page| rail_page(harness, page).is_some())
    });
    harness
}

fn rail_page<'a>(harness: &'a Ui, title: &'a str) -> Option<egui_kittest::Node<'a>> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .query_by_role_and_label(Role::Link, title)
}

fn tabs(harness: &Ui) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::TabList, "Tabs")
        .map(|list| labels(list.get_all_by_role(Role::Tab)))
        .unwrap_or_default()
}

fn selected(harness: &Ui) -> Option<String> {
    harness
        .query_all_by_role(Role::Tab)
        .find(|tab| tab.accesskit_node().is_selected() == Some(true))
        .and_then(|tab| tab.accesskit_node().label())
}

/// What shows the page's own view has drawn.
fn page_drew(harness: &Ui, title: &str) -> bool {
    match title {
        "Tasks" => harness
            .query_by_role_and_label(Role::ListBox, "Views")
            .is_some(),
        "Calendar" => harness
            .query_by_role_and_label(Role::Button, "Today")
            .is_some(),
        "Projects" => harness
            .query_by_role_and_label(Role::Button, "New project")
            .is_some(),
        other => panic!("no check for {other}"),
    }
}

fn close(harness: &mut Ui, title: &str) {
    harness
        .get_by_role_and_label(Role::Button, &format!("Close {title}"))
        .click();
    settle(harness);
}

#[test]
fn app_pages_open_as_tabs_and_open_in_new_tab_keeps_one() {
    let Some(folders) = workspace() else {
        return;
    };
    let mut harness = launch(folders.app_data.path());

    open_page(&mut harness, "Calendar");
    assert_eq!(selected(&harness).as_deref(), Some("Calendar (preview)"));
    wait_until(&mut harness, |harness| page_drew(harness, "Calendar"));

    // A plain click shows the page in the preview tab, which the next page
    // replaces.
    open_page(&mut harness, "Tasks");
    assert_eq!(tabs(&harness), ["Tasks (preview)"]);
    wait_until(&mut harness, |harness| page_drew(harness, "Tasks"));

    rail_page(&harness, "Calendar").unwrap().click_secondary();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Open in new tab")
        .click();
    settle(&mut harness);
    assert_eq!(tabs(&harness), ["Tasks (preview)", "Calendar"]);
    assert_eq!(selected(&harness).as_deref(), Some("Calendar"));

    open_page(&mut harness, "Files");
    assert_eq!(tabs(&harness), ["Files (preview)", "Calendar"]);

    // Closing Calendar leaves Files as the lone tab (no close button), and
    // Calendar does not reopen on its own.
    close(&mut harness, "Calendar");
    assert_eq!(tabs(&harness), ["Files (preview)"]);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Close Files")
            .is_none()
    );
    settle(&mut harness);
    assert_eq!(tabs(&harness), ["Files (preview)"]);
}

/// A reload of a page in the legacy app is a quit and a relaunch here.
#[test]
fn a_relaunch_stays_on_a_plugin_page() {
    let Some(folders) = workspace() else {
        return;
    };
    for title in ["Tasks", "Calendar", "Projects"] {
        let mut harness = launch(folders.app_data.path());
        open_page(&mut harness, title);
        wait_until(&mut harness, |harness| page_drew(harness, title));
        drop(harness);

        let mut harness = launch(folders.app_data.path());

        wait_until(&mut harness, |harness| page_drew(harness, title));
        assert_eq!(
            selected(&harness).as_deref(),
            Some(format!("{title} (preview)").as_str())
        );
        assert_eq!(tabs(&harness).len(), 1);
    }
}

/// The top of the file tree's Files heading.
fn files_heading_top(harness: &Ui) -> f32 {
    harness
        .get_by_role_and_label(Role::Button, "Files")
        .rect()
        .top()
}

#[test]
fn a_page_without_a_sidebar_section_leaves_the_file_tree_where_it_was() {
    let Some(folders) = workspace() else {
        return;
    };
    let mut harness = launch(folders.app_data.path());
    let top = files_heading_top(&harness);

    open_page(&mut harness, "Projects");
    wait_until(&mut harness, |harness| page_drew(harness, "Projects"));

    assert_eq!(files_heading_top(&harness), top);
}

/// The rect of the button labelled `label`.
fn button_rect(harness: &Ui, label: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::Button, label).rect()
}

/// Each page's header is the same header: its buttons sit on one line at
/// one height, its primary action at the far end, after the filters and
/// the navigation, and a control drawn inside the header's row adds no gap
/// of its own.
#[test]
fn every_page_header_puts_its_buttons_on_the_same_line() {
    let Some(folders) = workspace() else {
        return;
    };
    let mut harness = launch(folders.app_data.path());
    let mut tops = Vec::new();
    for (page, button, primary, before) in [
        ("Tasks", "New task", "New task", &["Filters"][..]),
        (
            "Calendar",
            "Today",
            "New event",
            &["Previous month", "Today", "Next month"][..],
        ),
        ("Projects", "New project", "New project", &[][..]),
    ] {
        open_page(&mut harness, page);
        wait_until(&mut harness, |harness| page_drew(harness, page));
        let rect = button_rect(&harness, button);
        tops.push((page, rect.top(), rect.height()));
        let primary = button_rect(&harness, primary);
        for other in before {
            assert!(
                button_rect(&harness, other).right() < primary.left(),
                "{other} comes before the primary action on {page}"
            );
        }
        if page == "Calendar" {
            // Month, Week and Day sit inside a segmented track with 2 px
            // inner padding, so the track edge sits as far from the arrows as
            // the arrows from Today.
            let day = harness
                .get_by_role_and_label(Role::RadioButton, "Day")
                .rect();
            let previous = button_rect(&harness, "Previous month");
            assert_eq!(
                previous.left() - (day.right() + 2.0),
                rect.left() - previous.right()
            );
        }
    }
    assert!(
        tops.iter()
            .all(|(_, top, height)| (*top, *height) == (tops[0].1, tops[0].2)),
        "{tops:?}"
    );
}

/// The rail lists Noura's own pages in the legacy order, whichever plugin
/// started first.
#[test]
fn the_rail_lists_noura_s_pages_in_one_order() {
    let Some(folders) = workspace() else {
        return;
    };
    let harness = launch(folders.app_data.path());
    let pages = labels(
        harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .query_all_by_role(Role::Link),
    );
    assert_eq!(pages, ["Files", "Tasks", "Calendar", "Projects"]);
}

/// Files home shows the Files header and New note button without the Tasks
/// or Calendar sections.
#[test]
fn the_inbox_sections_end_on_one_edge() {
    let Some(folders) = workspace() else {
        return;
    };
    let mut harness = launch(folders.app_data.path());
    open_page(&mut harness, "Files");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "Files")
            .is_some()
            && harness
                .query_by_role_and_label(Role::Button, "New note")
                .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "All tasks")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Calendar")
            .is_none()
    );
    let heading = harness.get_by_role_and_label(Role::Heading, "Files").rect();
    let new_note = button_rect(&harness, "New note");
    assert_eq!(new_note.right(), heading.right());
    assert!(
        new_note.top() >= heading.top() && new_note.bottom() <= heading.bottom(),
        "heading={heading:?}, new_note={new_note:?}"
    );
}

/// The sidebar top-right New menu lists Note first, then every enabled
/// plugin's palette `new-*` command in rail order followed by non-rail
/// plugins, and clicking Event opens Calendar with a new event.
#[test]
fn the_new_menu_lists_note_and_plugin_create_commands_in_rail_order() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let shipped = [
        plugins::AI,
        plugins::TASKS,
        plugins::CALENDAR,
        plugins::PROJECTS,
        plugins::TRANSCRIPTION,
    ];
    if plugins::install_shipped(app_data.path(), parent.path(), &shipped, true).is_none() {
        return;
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    let expected = [
        "Note",
        "Orb",
        "Chat",
        "Task",
        "Event",
        "Project",
        "Transcription",
    ];
    wait_until(&mut harness, |harness| {
        let got: Vec<String> = harness
            .state()
            .app()
            .create_actions()
            .into_iter()
            .map(|action| action.label)
            .collect();
        got == expected
    });

    harness.get_by_role_and_label(Role::Button, "New").click();
    settle(&mut harness);
    let items = labels(
        harness
            .get_by_role_and_label(Role::Menu, "New")
            .get_all_by_role(Role::MenuItem),
    );
    assert_eq!(items, expected);

    harness
        .get_by_role_and_label(Role::Menu, "New")
        .get_by_role_and_label(Role::MenuItem, "Event")
        .click();
    settle(&mut harness);
    wait_until(&mut harness, |harness| page_drew(harness, "Calendar"));
}
