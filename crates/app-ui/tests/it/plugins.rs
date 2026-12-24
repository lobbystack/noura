//! Plugins through AccessKit: the install dialog and its keyboard path,
//! the Plugins page, and plugin pages drawn from UI nodes.

use crate::support;
use app_core::LanguageChoice;
use egui::{Key, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{
    FakePicker, create_workspace, harness, plugins,
    plugins::{HELLO_MANIFEST, install_and_enable},
    settle,
};

type Ui = Harness<'static, app_ui::NouraUi>;

struct Opened {
    harness: Ui,
    picker: FakePicker,
    /// The app data and the folders around the workspace, which last as
    /// long as the test binds them.
    folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace named Garden with two notes, where `prepare` may install
/// plugins, opened at launch.
fn opened(prepare: impl FnOnce(&std::path::Path, &std::path::Path)) -> Opened {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for name in ["One.md", "Two.md"] {
        std::fs::write(folder.join(name), b"x").unwrap();
    }
    prepare(app_data.path(), parent.path());
    let picker = FakePicker::default();
    let mut harness = harness(app_data.path(), picker.clone());
    settle(&mut harness);
    Opened {
        harness,
        picker,
        folders: (app_data, parent),
    }
}

fn dialog<'a>(harness: &'a Ui, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Dialog, label)
}

fn open_plugins_page(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Plugins")
        .click();
    harness.run();
}

fn page_link<'a>(harness: &'a Ui, title: &'a str) -> egui_kittest::Node<'a> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
}

/// Every label in `node`, top to bottom.
fn labels(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(egui_kittest::kittest::By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

#[test]
fn the_install_dialog_lists_each_capability_and_installs_from_the_keyboard() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut opened = opened(|_, _| {});
    let folder = plugins::folder(
        opened.folders.1.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    opened.picker.answer(Some(&folder));
    let harness = &mut opened.harness;
    open_plugins_page(harness);

    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Install from folder\u{2026}")
        .click();
    harness.run();

    let install = dialog(harness, "Install plugin");
    let shown = labels(&install);
    for expected in [
        "Install Hello?",
        "Read the files and folders in your workspace.",
        "Add pages to the rail and show panels in them.",
    ] {
        assert!(shown.iter().any(|label| label == expected), "{shown:?}");
    }
    // The keyboard starts on Cancel, so Enter alone declines.
    assert!(
        install
            .get_by_role_and_label(Role::Button, "Cancel")
            .is_focused()
    );
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        dialog(harness, "Install plugin")
            .get_by_role_and_label(Role::Button, "Install")
            .is_focused()
    );
    harness.key_press(Key::Enter);
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Install plugin")
            .is_none()
    );
    let details = "Hello settings";
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, details)
        .scroll_to_me();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, details)
        .click();
    harness.run();
    let row = dialog(harness, "Settings").get_by_role_and_label(Role::Group, "Hello");
    let shown = labels(&row);
    assert!(
        shown.iter().any(|label| label == "Version 0.1.0"),
        "{shown:?}"
    );
    assert!(
        shown
            .iter()
            .any(|label| label == "Read the files and folders in your workspace."),
        "{shown:?}"
    );
    assert!(
        harness
            .state()
            .app()
            .plugins()
            .iter()
            .any(|row| row.installed)
    );
}

#[test]
fn the_install_dialog_names_the_tools_that_run_without_asking_and_settings_revokes_each() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let mut opened = opened(|_, _| {});
    let manifest = plugins::probe_manifest_with(&["name = \"tools\"\nread-only = [\"echo\"]"]);
    let folder = plugins::folder(opened.folders.1.path(), &manifest, "plugin.wasm", &probe);
    opened.picker.answer(Some(&folder));
    let harness = &mut opened.harness;
    open_plugins_page(harness);
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Install from folder\u{2026}")
        .click();
    harness.run();

    let shown = labels(&dialog(harness, "Install plugin"));
    let tools = shown
        .iter()
        .position(|label| label == "Offer tools that AI assistants can use.")
        .unwrap_or_else(|| panic!("{shown:?}"));
    assert_eq!(shown[tools + 2], "Run without asking: echo.", "{shown:?}");
    dialog(harness, "Install plugin")
        .get_by_role_and_label(Role::Button, "Install")
        .click();
    harness.run();

    // Settings lists the tool on its own, so you can take it back.
    let details = "Probe settings";
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, details)
        .scroll_to_me();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, details)
        .click();
    harness.run();
    let revoke = "Revoke: Run its echo tool without asking.";
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, revoke)
        .scroll_to_me();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, revoke)
        .click();
    harness.run();
    assert!(
        dialog(harness, "Settings")
            .query_by_role_and_label(Role::Button, "Allow: Run its echo tool without asking.")
            .is_some()
    );
    let row = harness
        .state()
        .app()
        .plugins()
        .into_iter()
        .find(|row| row.id == "probe")
        .unwrap();
    assert!(
        row.revoked
            .iter()
            .any(|line| line.grant == app_core::Grant::ReadOnly("echo".into())),
        "{row:?}"
    );
}

/// A plugin made for a later Noura says so in the reader's language, and
/// offers nothing to install.
#[test]
fn a_plugin_for_a_later_noura_asks_you_to_update() {
    let mut opened = opened(|_, _| {});
    let manifest = HELLO_MANIFEST.replace(
        "interface-version = \"0.1.1\"",
        "interface-version = \"9.0.0\"",
    );
    assert_ne!(manifest, HELLO_MANIFEST);
    let folder = plugins::folder(
        opened.folders.1.path(),
        &manifest,
        "hello_plugin.wasm",
        b"\0asm",
    );
    let harness = &mut opened.harness;
    for (lang, title, message, install) in [
        (
            LanguageChoice::En,
            "Install plugin",
            "This plugin needs a newer version of Noura. Update Noura to use it.",
            "Install",
        ),
        (
            LanguageChoice::Fr,
            "Installer l'extension",
            "Cette extension nécessite une version plus récente de Noura. Mettez Noura à jour pour l'utiliser.",
            "Installer",
        ),
        (
            LanguageChoice::Es,
            "Instalar complemento",
            "Este complemento necesita una versión más reciente de Noura. Actualiza Noura para usarlo.",
            "Instalar",
        ),
    ] {
        let app = harness.state_mut().app_mut();
        app.set_language(lang);
        app.review_plugin(app_core::PluginSource::Folder(folder.clone()));
        settle(harness);
        let shown = dialog(harness, title);
        assert!(
            labels(&shown).iter().any(|label| label == message),
            "{:?}",
            labels(&shown)
        );
        assert!(
            shown
                .query_by_role_and_label(Role::Button, install)
                .is_none()
        );
        harness.key_press(Key::Escape);
        harness.run();
    }
}

#[test]
fn escape_closes_the_install_dialog_and_installs_nothing() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut opened = opened(|_, _| {});
    let folder = plugins::folder(
        opened.folders.1.path(),
        HELLO_MANIFEST,
        "hello_plugin.wasm",
        &hello,
    );
    opened.picker.answer(Some(&folder));
    let harness = &mut opened.harness;
    open_plugins_page(harness);
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Install from folder\u{2026}")
        .click();
    harness.run();

    harness.key_press(Key::Escape);
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Install plugin")
            .is_none()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    );
    assert!(
        !harness
            .state()
            .app()
            .plugins()
            .iter()
            .any(|row| row.installed)
    );
}

#[test]
fn the_hello_page_shows_the_file_count_and_its_button_counts_from_the_keyboard() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &folder, "hello");
    });
    let harness = &mut opened.harness;

    page_link(harness, "Hello").click();
    harness.run();

    let panel = harness.get_by_role_and_label(Role::Group, "Hello");
    let shown = labels(&panel);
    assert_eq!(shown, ["This workspace has 2 files.", "Count: 0"]);
    panel.get_by_role_and_label(Role::Button, "Add one").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    // The plugin hears the press on its own thread.
    settle(harness);

    let panel = harness.get_by_role_and_label(Role::Group, "Hello");
    assert_eq!(labels(&panel), ["This workspace has 2 files.", "Count: 1"]);
    assert!(
        panel
            .get_by_role_and_label(Role::Button, "Add one")
            .is_focused()
    );
}

#[test]
fn markdown_shows_images_as_their_description_and_loads_none() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let folder = plugins::folder(parent, &plugins::probe_manifest(), "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });
    let harness = &mut opened.harness;

    page_link(harness, "Markdown").click();
    harness.run();

    let panel = harness.get_by_role_and_label(Role::Group, "Markdown");
    let shown = labels(&panel).join(" ");
    for expected in [
        "Tomatoes",
        "Grow",
        "tomatoes",
        "full sun",
        "A ripe tomato",
        "Water daily",
    ] {
        assert!(
            shown.contains(expected),
            "{expected} is missing from {shown:?}"
        );
    }
    assert!(panel.query_by_role(Role::Image).is_none());
    assert!(
        panel
            .query_by_role_and_label(Role::Link, "the guide")
            .is_some()
    );
}

#[test]
fn markdown_nested_a_hundred_thousand_deep_draws_and_noura_keeps_running() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let folder = plugins::folder(parent, &plugins::probe_manifest(), "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });
    let harness = &mut opened.harness;

    page_link(harness, "Deep").click();
    harness.run();

    let panel = harness.get_by_role_and_label(Role::Group, "Deep");
    let shown = labels(&panel).join(" ");
    for expected in ["deep emphasis", "deep quote", "deep list", "Still drawing."] {
        assert!(
            shown.contains(expected),
            "{expected} is missing from {shown:?}"
        );
    }
    page_link(harness, "Probe").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Probe")
            .is_some()
    );
}

#[test]
fn a_view_that_breaks_the_rules_draws_an_error_in_its_place() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let folder = plugins::folder(parent, &plugins::probe_manifest(), "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });
    let harness = &mut opened.harness;

    page_link(harness, "Broken").click();
    harness.run();

    let alert = harness.get_by_role(Role::Alert);
    let shown = labels(&alert).join(" ");
    assert!(shown.contains("cycle"), "{shown}");
    // Noura keeps running: another page still draws.
    page_link(harness, "Probe").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Probe")
            .is_some()
    );
}

/// Where each painted text whose whole text is `text` shows, in points,
/// and whether it shows cut short.
fn painted(harness: &Ui, text: &str) -> Vec<(egui::Rect, bool)> {
    fn visit(shape: &egui::Shape, text: &str, found: &mut Vec<(egui::Rect, bool)>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, text, found);
                }
            }
            egui::Shape::Text(shape) if shape.galley.job.text == text => {
                found.push((shape.visual_bounding_rect(), shape.galley.elided));
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, text, &mut found);
    }
    found
}

#[test]
fn a_plugin_rows_text_gives_way_before_its_chevron_in_a_narrow_window() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &folder, "hello");
    });
    let harness = &mut opened.harness;
    harness.set_size(egui::vec2(520.0, 700.0));
    open_plugins_page(harness);

    // The chevron fills the row's last 16 points, before its switch.
    let row = harness
        .get_by_role_and_label(Role::Button, "Hello settings")
        .rect();
    let chevron = row.right() - 16.0;
    // The name and the version end before it, inside the row, the version
    // cut short.
    for (text, cut) in [("Hello", false), ("Version 0.1.0", true)] {
        let shown = painted(harness, text);
        assert!(!shown.is_empty(), "{text} isn't drawn");
        for (rect, elided) in shown {
            assert_eq!(elided, cut, "{text}");
            assert!(
                rect.right() <= chevron && row.contains_rect(rect),
                "{text} at {rect:?} runs into the chevron at {chevron} in {row:?}"
            );
        }
    }
}

#[test]
fn settings_plugins_renders_platform_badges_and_accessible_labels() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let mut opened = opened(|app_data, parent| {
        let desktop_folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &desktop_folder, "hello");

        let multi_manifest = "id = \"multi\"\nname = \"Multi\"\nversion = \"0.1.0\"\n\
                              interface-version = \"0.1.0\"\nentry = \"multi.wasm\"\n\
                              platforms = [\"desktop\", \"mobile\", \"web\"]\n";
        let multi_dir = parent.join("multi");
        std::fs::create_dir_all(&multi_dir).unwrap();
        std::fs::write(multi_dir.join("plugin.toml"), multi_manifest).unwrap();
        std::fs::write(multi_dir.join("multi.wasm"), &hello).unwrap();
        install_and_enable(app_data, &multi_dir, "multi");
    });
    let harness = &mut opened.harness;
    open_plugins_page(harness);

    let settings = dialog(harness, "Settings");
    let row_for = |button_label: &str| {
        settings
            .query_all(egui_kittest::kittest::By::new().role(Role::ListItem))
            .find(|item| {
                item.query_by_role_and_label(Role::Button, button_label)
                    .is_some()
            })
            .unwrap_or_else(|| panic!("missing plugin row for {button_label}"))
    };

    for button in [
        "Hello settings",
        "Dictation settings",
        "Transcription settings",
    ] {
        let badges = row_for(button).get_by_role_and_label(Role::Group, "Desktop only");
        assert!(
            badges
                .query_by_role_and_label(Role::Image, "Desktop")
                .is_some()
        );
        assert!(
            badges
                .query_by_role_and_label(Role::Image, "Mobile")
                .is_none()
        );
    }

    for button in ["Tasks settings", "Projects settings", "Calendar settings"] {
        let badges =
            row_for(button).get_by_role_and_label(Role::Group, "Available on Desktop, Mobile");
        for label in ["Desktop", "Mobile"] {
            assert!(
                badges.query_by_role_and_label(Role::Image, label).is_some(),
                "missing {label} badge on {button}"
            );
        }
        assert!(badges.query_by_role_and_label(Role::Image, "Web").is_none());
    }

    let multi_badges = row_for("Multi settings")
        .get_by_role_and_label(Role::Group, "Available on Desktop, Mobile, Web");
    for label in ["Desktop", "Mobile", "Web"] {
        assert!(
            multi_badges
                .query_by_role_and_label(Role::Image, label)
                .is_some(),
            "missing {label} platform badge"
        );
    }

    // Open Multi's details page and verify its header platform badges read cleanly.
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Multi settings")
        .scroll_to_me();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Multi settings")
        .click();
    harness.run();
    let details_badges = dialog(harness, "Settings")
        .get_by_role_and_label(Role::Group, "Available on Desktop, Mobile, Web");
    for label in ["Desktop", "Mobile", "Web"] {
        assert!(
            details_badges
                .query_by_role_and_label(Role::Image, label)
                .is_some(),
            "missing {label} badge in details"
        );
    }

    // Return to the list and open Hello's details page to verify Desktop only.
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Back to plugins")
        .click();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Hello settings")
        .scroll_to_me();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Hello settings")
        .click();
    harness.run();
    let hello_details_badges =
        dialog(harness, "Settings").get_by_role_and_label(Role::Group, "Desktop only");
    assert!(
        hello_details_badges
            .query_by_role_and_label(Role::Image, "Desktop")
            .is_some()
    );
    assert!(
        labels(&hello_details_badges)
            .iter()
            .any(|label| label == "Desktop only")
    );
}
