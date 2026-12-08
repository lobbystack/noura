//! The Links plugin through AccessKit: its page in the side panel lists
//! the notes that link to the note you're looking at, and a click on a
//! link selects it in its note in the main pane.

use crate::support;

use egui::accesskit::{Role, TextPosition};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    FakePicker, create_workspace, harness,
    kit::{Ui, labels, run},
    plugins, settle,
};

const LINKS_MANIFEST: &str = include_str!("../../../plugins/links/plugin.toml");

struct Opened {
    harness: Ui,
    _folders: [tempfile::TempDir; 3],
}

/// A workspace where Plan links to Garden, with the Links plugin installed
/// and on, and Garden open. `None` when the plugin isn't built.
fn opened() -> Option<Opened> {
    let component = plugins::built("links_plugin")?;
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Garden.md"), "Beds.\n").unwrap();
    std::fs::write(folder.join("Plan.md"), "Plant [[Garden]] soon.\n").unwrap();
    let plugin_parent = tempfile::tempdir().unwrap();
    let plugin = plugins::folder(
        plugin_parent.path(),
        LINKS_MANIFEST,
        "links_plugin.wasm",
        &component,
    );
    plugins::install_and_enable(app_data.path(), &plugin, "links");
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_file("Garden.md", app_core::OpenAs::Kept);
    settle(&mut harness);
    Some(Opened {
        harness,
        _folders: [app_data, parent, plugin_parent],
    })
}

/// Run frames, waiting in real time for the plugin's answers, until
/// `done` holds.
fn wait_until(harness: &mut Ui, what: &str, mut done: impl FnMut(&Ui) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(harness) {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting until {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        harness.step();
    }
    run(harness);
}

/// The note's selection in its characters, where it starts and where the
/// caret is, as the editor reports it to assistive technology.
fn selection(harness: &Ui) -> (usize, usize) {
    let note = harness.get_by_role_and_label(Role::MultilineTextInput, "Note text");
    let selection = note
        .accesskit_node()
        .data()
        .text_selection()
        .expect("the note reports its selection");
    let offset = |position: TextPosition| {
        let mut before = 0;
        for run in note.children() {
            let run = run.accesskit_node();
            if run.locate().0 == position.node {
                return before + position.character_index;
            }
            before += run.data().character_lengths().len();
        }
        panic!("no text run holds the position");
    };
    (offset(selection.anchor), offset(selection.focus))
}

#[test]
fn a_backlink_in_the_side_panel_selects_the_link_in_its_note() {
    let Some(Opened {
        mut harness,
        _folders,
    }) = opened()
    else {
        return;
    };

    harness
        .get_by_role_and_label(Role::Button, "Show side panel")
        .click();
    run(&mut harness);
    harness
        .get_by_role_and_label(Role::Complementary, "Side panel")
        .get_by_role_and_label(Role::Button, "Links")
        .click();
    wait_until(&mut harness, "the side panel lists Plan", |harness| {
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .query_by_role_and_label(Role::ListBox, "Plan")
            .is_some()
    });

    let side = harness.get_by_role_and_label(Role::Complementary, "Side panel");
    side.get_by_role_and_label(Role::Heading, "Garden");
    side.get_by_role_and_label(Role::Heading, "Backlinks");
    let plan = side.get_by_role_and_label(Role::ListBox, "Plan");
    assert_eq!(
        labels(plan.get_all_by_role(Role::ListBoxOption)),
        ["Plan", "Plant [[Garden]] soon."]
    );
    plan.get_by_role_and_label(Role::ListBoxOption, "Plant [[Garden]] soon.")
        .click();
    wait_until(&mut harness, "Plan opens in the main pane", |harness| {
        harness
            .state()
            .app()
            .active_tab()
            .is_some_and(|tab| tab.title() == "Plan")
    });

    let start = "Plant ".len();
    assert_eq!(selection(&harness), (start, start + "[[Garden]]".len()));
    // The page follows the note you're looking at now.
    wait_until(&mut harness, "the side panel shows Plan", |harness| {
        harness
            .get_by_role_and_label(Role::Complementary, "Side panel")
            .query_by_role_and_label(Role::Heading, "Plan")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}
