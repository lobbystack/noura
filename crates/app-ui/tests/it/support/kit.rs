//! A workspace with the kit test plugin installed and on, and the steps
//! the UI kit tests take in it: opening one of its pages and reading what
//! the plugin says the last event was.

use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};

use super::{Busy, FakePicker, create_workspace, harness, plugins, settle, wait_until};

pub type Ui = Harness<'static, app_ui::NouraUi>;

pub struct Opened {
    pub harness: Ui,
    /// The app data and the folder around the workspace, which last as long
    /// as the test binds them.
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with the kit plugin installed and on, opened at launch.
pub fn opened(kit: &[u8]) -> Opened {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let folder = plugins::folder(parent.path(), &plugins::kit_manifest(), "plugin.wasm", kit);
    plugins::install_and_enable(app_data.path(), &folder, "kit");
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    Opened {
        harness,
        _folders: (app_data, parent),
    }
}

pub fn open_page<S: Busy>(harness: &mut Harness<'static, S>, title: &str) {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
        .click();
    settle(harness);
}

/// Open the Orbs page, then the thread of the Orb `orb` from its
/// sidebar, past Home.
pub fn open_orb<S: Busy>(harness: &mut Harness<'static, S>, orb: &str) {
    open_page(harness, "Orbs");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Orbs")
            .is_some_and(|list| {
                list.query_by_role_and_label(Role::ListBoxOption, orb)
                    .is_some()
            })
    });
    harness
        .get_by_role_and_label(Role::ListBox, "Orbs")
        .get_by_role_and_label(Role::ListBoxOption, orb)
        .click();
    settle(harness);
}

/// What the plugin says the last event was.
pub fn last_event<S>(harness: &Harness<'static, S>) -> String {
    let said: Vec<String> = harness
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .filter_map(|value| value.strip_prefix("Last event: ").map(str::to_owned))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    said[0].clone()
}

pub fn labels<'a>(nodes: impl Iterator<Item = egui_kittest::Node<'a>>) -> Vec<String> {
    nodes
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

pub fn is_selected(node: &egui_kittest::Node<'_>) -> bool {
    node.accesskit_node().is_selected() == Some(true)
}

/// The label of the widget with keyboard focus.
pub fn focused<S>(harness: &Harness<'static, S>) -> Option<String> {
    harness
        .query_all(By::new())
        .find(|node| node.is_focused())
        .and_then(|node| node.accesskit_node().label())
}
