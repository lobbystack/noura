//! A plugin's properties panel through AccessKit: an object of the
//! plugin's own type opens from the tree in the note editor with the
//! plugin's panel at the top, under its name.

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
                        interface-version = \"0.1.2\"\nentry = \"plugin.wasm\"\n\
                        platforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"object-types\"\n\n\
                        [[capabilities]]\nname = \"views\"\n";

/// Every label in the properties panel, top to bottom.
fn panel_labels(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .query_all_by_role(Role::Label)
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
                        interface-version = \"0.1.2\"\nentry = \"plugin.wasm\"\n\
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

/// The folders a window runs on.
type Folders = (tempfile::TempDir, tempfile::TempDir);

/// A window on an ordinary note, `Plain`, and `Emma`, an object of the
/// shape plugin, whose panel is `panel`, installed by the AI or, in dev
/// mode, by you.
fn readings(panel: &str, dev: bool) -> Option<(Ui, Folders)> {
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
    Some((harness, (app_data, parent)))
}

/// How both of [`readings`]'s notes open.
fn reading(panel: &str, dev: bool) -> Option<(Opened, Opened)> {
    let (mut harness, _folders) = readings(panel, dev)?;
    let plain = open(&mut harness, "Plain");
    let emma = open(&mut harness, "Emma");
    Some((plain, emma))
}

/// A plugin with nothing to show for its object, or one that fails to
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
fn a_panel_with_something_in_it_shows_above_the_text_at_its_whole_width() {
    let Some((plain, emma)) = reading("text", false) else {
        return;
    };
    assert_eq!(emma.panel, Some(vec!["Shape has a panel.".to_owned()]));
    assert_eq!(emma.text.x_range(), plain.text.x_range());
    assert!(emma.text.top() > plain.text.top());
}

/// Why the plugin `readings` has a problem, as its page in Settings says.
fn problem(harness: &Ui) -> Option<String> {
    let rows = harness.state().app().plugins();
    let row = rows.iter().find(|row| row.id == "readings").unwrap();
    row.problem.clone()
}

/// In dev mode, a panel that fails shows nothing in the note either. The
/// plugin's page in Settings says why to its author.
#[test]
fn in_dev_mode_the_plugins_page_says_why_a_panel_fails() {
    for (panel, why) in [("", None), ("broken", Some("child 5"))] {
        let Some((mut harness, _folders)) = readings(panel, true) else {
            return;
        };
        let plain = open(&mut harness, "Plain");
        let emma = open(&mut harness, "Emma");
        assert_eq!(emma.panel, None, "{panel:?}");
        assert_eq!(emma.text, plain.text, "{panel:?}");
        let Some(why) = why else {
            assert_eq!(problem(&harness), None);
            continue;
        };
        let app = harness.state_mut().app_mut();
        app.open_settings_at(app_core::settings_section::PLUGINS);
        app.show_plugin_details(Some("readings"));
        settle(&mut harness);
        let said = harness
            .query_all_by_role(Role::Label)
            .filter_map(|label| {
                let label = label.accesskit_node();
                label.value().or(label.label())
            })
            .find(|text| text.starts_with("Its panel in a note failed: "));
        assert!(
            said.as_ref().is_some_and(|said| said.contains(why)),
            "{said:?}"
        );
    }
}

/// A press the plugin fails on says nothing in the note either.
#[test]
fn a_press_that_fails_stays_out_of_the_note() {
    for dev in [false, true] {
        let Some((mut harness, _folders)) = readings("press", dev) else {
            return;
        };
        let line = vec!["Shape has a panel.".to_owned()];
        assert_eq!(open(&mut harness, "Emma").panel, Some(line.clone()));
        harness.get_by_role_and_label(Role::Button, "Fail").click();
        harness.run_steps(4);
        wait_until(&mut harness, |harness| {
            !harness.state().app().is_plugin_work_pending()
        });
        settle(&mut harness);
        let shows = harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_some();
        if shows {
            assert_eq!(panel_labels(&harness), line);
        }
        let problem = problem(&harness);
        assert_eq!(problem.is_some(), dev, "{problem:?}");
    }
}

/// None of Noura's own types narrows its object's note or moves its name or
/// its toolbar, whether its plugin adds a button to the header, puts its
/// controls above the text, or shows nothing.
#[test]
fn no_type_of_nouras_plugins_puts_anything_beside_its_note() {
    const TIMES: &str = "created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n";
    const CHAT: &str = "chat_01jd8x3k9q2m7v4c6b1n0p5r8c";
    let types = [
        ("task", "status: todo\npriority: medium\n".to_owned(), None),
        ("event", "start: 2026-10-22\n".to_owned(), None),
        ("project", "status: active\n".to_owned(), None),
        ("orb", "title: Gardener\n".to_owned(), None),
        (
            "chat",
            "title: Garden\nretention: permanent\nretention_days: null\n".to_owned(),
            Some(CHAT),
        ),
        (
            "chat-message",
            format!(
                "chat_id: {CHAT}\nkind: user\nstatus: completed\ncontent_type: text/markdown\n"
            ),
            None,
        ),
        (
            "transcript",
            "transcription: '[[The transcription]]'\n".to_owned(),
            None,
        ),
        // Last, since its panel stays until the next note opens.
        ("transcription", "attendees: []\n".to_owned(), None),
    ];
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let garden = parent.path().join("Garden");
    create_workspace(app_data.path(), &garden);
    std::fs::write(garden.join("Plain.md"), "Handsome, clever and rich.\n").unwrap();
    for (index, (name, properties, id)) in types.iter().enumerate() {
        let id = id.map_or_else(
            || format!("{name}_01jbcdefghjkmnpqrstvwxyz0{index}"),
            str::to_owned,
        );
        let text = format!(
            "---\nid: {id}\ntype: {name}\n{properties}{TIMES}---\nHandsome, clever and rich.\n"
        );
        std::fs::write(garden.join(format!("The {name}.md")), text).unwrap();
    }
    // A first heading that says the name hides the name.
    std::fs::write(garden.join("Same.md"), "# Same\n").unwrap();
    let alike = format!(
        "---\nid: project_01jbcdefghjkmnpqrstvwxyz0z\ntype: project\nstatus: active\n{TIMES}---\n\
         # Alike\n"
    );
    std::fs::write(garden.join("Alike.md"), alike).unwrap();
    let shipped = [
        plugins::TASKS,
        plugins::CALENDAR,
        plugins::PROJECTS,
        plugins::ORBS,
        plugins::CHAT,
        plugins::TRANSCRIPTION,
    ];
    if plugins::install_shipped(app_data.path(), parent.path(), &shipped, true).is_none() {
        return;
    }
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    let plain = open(&mut harness, "Plain");
    let toolbar = |harness: &Ui| harness.get_by_role(Role::Toolbar).rect();
    let line_of = |harness: &Ui| {
        let name = harness.get_by_role_and_label(Role::TextInput, "File name");
        name.rect().y_range()
    };
    let (place, line) = (toolbar(&harness), line_of(&harness));
    let mut panels = Vec::new();
    for (name, ..) in &types {
        let opened = open(&mut harness, &format!("The {name}"));
        assert_eq!(toolbar(&harness), place, "{name}");
        assert_eq!(line_of(&harness), line, "{name}");
        assert_eq!(opened.text.x_range(), plain.text.x_range(), "{name}");
        if opened.panel.is_some() || opened.flashed {
            panels.push(*name);
        }
    }
    assert_eq!(panels, ["transcription"]);

    open(&mut harness, "Same");
    let place = toolbar(&harness);
    open(&mut harness, "Alike");
    let button = harness
        .get_by_role_and_label(Role::Button, "Open project")
        .rect();
    assert_eq!(toolbar(&harness), place);
    assert!(place.bottom() < button.top(), "{place:?} {button:?}");
}

/// From top to bottom, a note holds its name, the toolbar, the find bar,
/// what's wrong with its file, its plugin's panel and its text. The keyboard
/// goes the same way, and nothing below the toolbar moves it.
#[test]
fn a_panel_sits_between_the_bars_and_the_text() {
    let Some((mut harness, folders)) = readings("press", false) else {
        return;
    };
    let toolbar = |harness: &Ui| harness.get_by_role(Role::Toolbar).rect();
    let plain = open(&mut harness, "Plain");
    let place = toolbar(&harness);
    open(&mut harness, "Emma");
    assert_eq!(toolbar(&harness), place);
    let panel = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Group, "Properties")
            .rect()
    };
    let text = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Document, "Note text")
            .rect()
    };
    let name = harness
        .get_by_role_and_label(Role::TextInput, "File name")
        .rect();
    assert!(name.bottom() <= place.top(), "{name:?} {place:?}");
    let without = panel(&harness);
    assert!(place.bottom() < without.top(), "{place:?} {without:?}");
    // The panel starts where the text of an ordinary note does.
    assert!((without.top() - plain.text.top()).abs() < 1.0);
    assert!(without.bottom() <= text(&harness).top());

    harness
        .get_by_role_and_label(Role::TextInput, "File name")
        .focus();
    harness.run_steps(4);
    let mut order = Vec::new();
    while order.last().is_none_or(|last| last != "Note text") && order.len() < 60 {
        support::press(&mut harness, egui::Key::Tab);
        let focused = harness
            .query_all(egui_kittest::kittest::by())
            .find(|node| node.is_focused())
            .map(|node| node.accesskit_node().label().unwrap_or_default());
        order.extend(focused);
    }
    let at = |label: &str| {
        order
            .iter()
            .position(|focused| focused == label)
            .unwrap_or_else(|| panic!("{label}: {order:?}"))
    };
    assert!(at("Bold") < at("Find"), "{order:?}");
    assert!(at("Find") < at("Fail"), "{order:?}");
    assert!(at("Fail") < at("Note text"), "{order:?}");

    harness.get_by_role_and_label(Role::Button, "Find").click();
    harness.run_steps(8);
    let find = harness
        .get_by_role_and_label(Role::TextInput, "Find in note")
        .rect();
    assert_eq!(toolbar(&harness), place);
    assert!(place.bottom() < find.top(), "{place:?} {find:?}");
    assert!(find.bottom() < panel(&harness).top(), "{find:?}");

    // Its file goes away while you write in the note.
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .focus();
    harness.run_steps(4);
    harness.event(egui::Event::Text("Typed. ".to_owned()));
    harness.run_steps(2);
    std::fs::remove_file(folders.1.path().join("Garden/Emma.md")).unwrap();
    let deleted = "This file was deleted";
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Alert, deleted)
            .is_some()
    });
    let alert = harness.get_by_role_and_label(Role::Alert, deleted).rect();
    assert_eq!(toolbar(&harness), place);
    assert!(find.bottom() < alert.top(), "{find:?} {alert:?}");
    let shows = harness.query_by_role_and_label(Role::Group, "Properties");
    let below = shows.map_or_else(|| text(&harness), |panel| panel.rect());
    assert!(alert.bottom() <= below.top(), "{alert:?} {below:?}");
}
