//! A plugin's properties panel through AccessKit: an object of the
//! plugin's own type opens from the tree in the note editor with the
//! plugin's panel beside the body, in place of the kernel's.

use crate::support;

use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, create_workspace, harness, plugins, settle, wait_until};

type Ui = Harness<'static, app_ui::NouraUi>;

const RECIPE: &str = "---\nid: recipe_01jbcdefghjkmnpqrstvwxyz0a\ntype: recipe\ncourse: dessert\n\
                      servings: 6\ncreated: 2026-10-20T10:00:00Z\n\
                      updated: 2026-10-20T10:00:00Z\n---\nLayer and chill.\n";

const MANIFEST: &str = "id = \"recipes\"\nname = \"Recipes\"\nversion = \"0.1.0\"\n\
                        interface-version = \"0.1.1\"\nentry = \"plugin.wasm\"\n\
                        platforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"object-types\"\n\n\
                        [[capabilities]]\nname = \"views\"\n";

/// Every label in the properties panel, top to bottom.
fn panel_labels(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .get_all_by_role(Role::Label)
        .filter_map(|label| {
            label
                .accesskit_node()
                .value()
                .or(label.accesskit_node().label())
        })
        .collect()
}

#[test]
fn a_recipe_opens_with_the_plugins_panel_whose_button_changes_the_file() {
    let Some(component) = plugins::built("recipes_plugin") else {
        return;
    };
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::create_dir_all(folder.join("recipes")).unwrap();
    std::fs::write(folder.join("recipes/Tiramisu.md"), RECIPE).unwrap();
    let plugin = plugins::folder(parent.path(), MANIFEST, "plugin.wasm", &component);
    plugins::install_and_enable(app_data.path(), &plugin, "recipes");
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);

    harness
        .get_by_role_and_label(Role::TreeItem, "recipes")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::TreeItem, "Tiramisu")
        .click();
    harness.run_steps(4);
    // The plugin draws its panel on its own thread.
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_some_and(|panel| {
                panel
                    .query_by_role_and_label(Role::Group, "Recipe")
                    .is_some()
            })
    });

    harness.get_by_role_and_label(Role::Document, "Note text");
    let panel = harness.get_by_role_and_label(Role::Group, "Properties");
    panel.get_by_role_and_label(Role::Group, "Recipe");
    // The kernel's fields don't show.
    assert!(
        panel
            .query_by_role_and_label(Role::TextInput, "id")
            .is_none()
    );
    let labels = panel_labels(&harness);
    for expected in ["Course: dessert", "Servings: 6", "Vegetarian: no"] {
        assert!(labels.iter().any(|label| label == expected), "{labels:?}");
    }

    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .get_by_role_and_label(Role::Button, "Mark vegetarian")
        .click();
    wait_until(&mut harness, |harness| {
        panel_labels(harness)
            .iter()
            .any(|label| label == "Vegetarian: yes")
    });

    let written = std::fs::read_to_string(folder.join("recipes/Tiramisu.md")).unwrap();
    assert!(written.contains("\nvegetarian: true\n"), "{written}");
    assert!(written.ends_with("---\nLayer and chill.\n"), "{written}");
    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .get_by_role_and_label(Role::Button, "Mark not vegetarian");
}

const READING: &str = "---\nid: reading_01jbcdefghjkmnpqrstvwxyz0a\ntype: reading\n\
                       created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\n\
                       Handsome, clever and rich.\n";

const READINGS: &str = "id = \"readings\"\nname = \"Readings\"\nversion = \"0.1.0\"\n\
                        interface-version = \"0.1.1\"\nentry = \"plugin.wasm\"\n\
                        platforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"object-types\"\n";

/// Write `text` after `marker` in the shape plugin's `component`.
fn shape(component: &mut [u8], marker: &str, text: &str) {
    let at = component
        .windows(marker.len())
        .position(|window| window == marker.as_bytes())
        .expect("the component holds the marker")
        + marker.len();
    component[at..at + text.len()].copy_from_slice(text.as_bytes());
}

/// Where the text of a note shows once you open `name` from the tree, and
/// what its properties panel says, if one shows. `flashed` tells whether a
/// panel showed at any time before the plugin answered.
struct Opened {
    text: egui::Rect,
    panel: Option<Vec<String>>,
    flashed: bool,
}

fn open(harness: &mut Ui, name: &str) -> Opened {
    let shows = |harness: &Ui| {
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_some()
    };
    harness.get_by_role_and_label(Role::TreeItem, name).click();
    let mut flashed = false;
    let mut quiet = 0;
    wait_until(harness, |harness| {
        flashed |= shows(harness);
        let settled = harness
            .query_by_role_and_label(Role::Document, "Note text")
            .is_some()
            && !harness.state().app().is_plugin_work_pending();
        quiet = if settled { quiet + 1 } else { 0 };
        quiet > 4
    });
    Opened {
        text: harness
            .get_by_role_and_label(Role::Document, "Note text")
            .rect(),
        panel: shows(harness).then(|| panel_labels(harness)),
        flashed,
    }
}

/// Open an object of the shape plugin, whose panel is `panel`, installed by
/// the AI or, in dev mode, by you, and an ordinary note.
fn reading(panel: &str, dev: bool) -> Option<(Opened, Opened)> {
    let mut component = plugins::built("shape_plugin")?;
    shape(&mut component, "@types@", "reading");
    shape(&mut component, "@panel@", panel);
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let garden = parent.path().join("Garden");
    create_workspace(app_data.path(), &garden);
    std::fs::write(garden.join("Emma.md"), READING).unwrap();
    std::fs::write(garden.join("Plain.md"), "Handsome, clever and rich.\n").unwrap();
    let plugin = plugins::folder(parent.path(), READINGS, "plugin.wasm", &component);
    plugins::install_and_enable(app_data.path(), &plugin, "readings");
    if !dev {
        let path = app_data.path().join("plugins/installed.json");
        let mut installed: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        installed["plugins"]["readings"]["built_by_ai"] = serde_json::json!({});
        std::fs::write(&path, installed.to_string()).unwrap();
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    let plain = open(&mut harness, "Plain");
    let emma = open(&mut harness, "Emma");
    Some((plain, emma))
}

/// A plugin with nothing to show beside its object, or one that fails to
/// draw it, leaves the note as an ordinary one: no panel, not even for a
/// moment, and no error.
#[test]
fn a_panel_that_is_empty_or_fails_leaves_the_note_its_whole_width() {
    for panel in ["", "bare", "broken", "panic"] {
        let Some((plain, emma)) = reading(panel, false) else {
            return;
        };
        assert_eq!(emma.panel, None, "{panel:?}");
        assert!(!emma.flashed, "{panel:?}");
        assert_eq!(emma.text.x_range(), plain.text.x_range(), "{panel:?}");
    }
}

#[test]
fn a_panel_with_something_in_it_shows_beside_the_note() {
    let Some((plain, emma)) = reading("text", false) else {
        return;
    };
    assert_eq!(emma.panel, Some(vec!["Shape has a panel.".to_owned()]));
    assert!(emma.text.right() < plain.text.right());
}

/// In dev mode, an empty panel still shows none, and one that fails says
/// why to the plugin's author.
#[test]
fn in_dev_mode_only_a_panel_that_fails_says_why() {
    for (panel, why) in [("", None), ("broken", Some("child 5"))] {
        let Some((_, emma)) = reading(panel, true) else {
            return;
        };
        match why {
            None => assert_eq!(emma.panel, None),
            Some(why) => {
                let said = emma.panel.expect("the panel says why").join(" ");
                assert!(said.contains(why), "{said}");
            }
        }
    }
}
