//! Plugins through AccessKit: a plugin's page in Settings drawn from its
//! nodes, the plugins that ship with Noura, which install with no dialog,
//! and the Plugins page, which lists each capability, network host and
//! command target a plugin may use, shipped plugins included, in a dialog
//! with a switch for each.

use crate::support;
use std::path::Path;

use app_core::{PluginEvent, PluginPlace};
use egui::{Key, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::{
    FakePicker, create_workspace, harness, harness_registering, plugins,
    plugins::{HELLO_MANIFEST, install_and_enable},
    settle,
};

type Ui = Harness<'static, app_ui::NouraUi>;

/// A workspace named Garden with two notes, opened at launch, where
/// `prepare` may install plugins first. The temporary folders last as long
/// as the test binds them.
fn opened(prepare: impl FnOnce(&Path, &Path)) -> (Ui, (tempfile::TempDir, tempfile::TempDir)) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for name in ["One.md", "Two.md"] {
        std::fs::write(folder.join(name), b"x").unwrap();
    }
    prepare(app_data.path(), parent.path());
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    (harness, (app_data, parent))
}

fn dialog<'a>(harness: &'a Ui, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Dialog, label)
}

/// Every label in `node`, top to bottom.
fn labels(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

fn open_settings_section(harness: &mut Ui, section: &str) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, section)
        .click();
    harness.run();
}

/// Open the details of the plugin `name` from the Plugins list.
fn open_plugin_details(harness: &mut Ui, name: &str) {
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, &format!("{name} settings"))
        .click();
    harness.run();
}

/// Open the permissions dialog from the plugin's page with the keyboard.
fn open_permissions(harness: &mut Ui) {
    dialog(harness, "Settings")
        .get_by_role_and_label(Role::Button, "Modify: Permissions")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// Press the switch of the permission `line`.
fn turn(harness: &mut Ui, line: &str) {
    dialog(harness, "Permissions")
        .get_by_role_and_label(Role::Switch, line)
        .focus();
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    settle(harness);
}

fn is_on(harness: &Ui, line: &str) -> bool {
    dialog(harness, "Permissions")
        .get_by_role_and_label(Role::Switch, line)
        .accesskit_node()
        .toggled()
        == Some(egui::accesskit::Toggled::True)
}

#[test]
fn a_plugin_page_in_settings_draws_its_nodes_and_its_button_reaches_the_plugin() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let manifest = plugins::probe_manifest_with(&["name = \"settings\""]);
        let folder = plugins::folder(parent, &manifest, "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });

    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Probe");

    let page = dialog(&harness, "Settings").get_by_role_and_label(Role::Group, "Probe settings");
    assert_eq!(labels(&page), ["Pressed 0 times"]);
    page.get_by_role_and_label(Role::Button, "Count a press")
        .click();
    harness.run();
    settle(&mut harness);

    let page = dialog(&harness, "Settings").get_by_role_and_label(Role::Group, "Probe settings");
    assert_eq!(labels(&page), ["Pressed 1 times"]);
}

/// A folder of the plugins that ship with Noura, holding the hello plugin.
fn shipped_with_hello(hello: &[u8]) -> tempfile::TempDir {
    let shipped = tempfile::tempdir().unwrap();
    plugins::folder(shipped.path(), HELLO_MANIFEST, "hello_plugin.wasm", hello);
    shipped
}

#[test]
fn shipped_plugins_install_at_launch_with_no_dialog_of_their_own() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let shipped = shipped_with_hello(&hello);
    let app_data = tempfile::tempdir().unwrap();
    let mut harness = harness_registering(app_data.path(), FakePicker::default(), |app| {
        app.set_shipped_plugins(shipped.path().to_owned());
    });
    settle(&mut harness);

    // The welcome is the only one: `get` fails when there are two.
    let only = harness.get_by_role(Role::Dialog);
    assert_eq!(
        only.accesskit_node().label().as_deref(),
        Some("Welcome to Noura")
    );
    let rows = harness.state().app().plugins();
    assert!(
        rows.iter()
            .any(|row| row.id == "hello" && row.installed && row.shipped),
        "{rows:?}"
    );
}

#[test]
fn a_plugin_that_kept_failing_shows_as_failed_with_a_button_that_starts_it_again() {
    let Some(misbehave) = plugins::built("misbehave_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let manifest = "id = \"misbehave\"\nname = \"Misbehave\"\nversion = \"0.1.0\"\n\
                        interface-version = \"0.1.1\"\nentry = \"plugin.wasm\"\n\
                        platforms = [\"desktop\"]\n\n[[capabilities]]\nname = \"views\"\n";
        let folder = plugins::folder(parent, manifest, "plugin.wasm", &misbehave);
        install_and_enable(app_data, &folder, "misbehave");
    });
    for _ in 0..3 {
        harness.state_mut().app_mut().send_plugin_event(
            &PluginPlace::Page("plugin:misbehave:misbehave".to_owned()),
            &PluginEvent::Pressed("panic".to_owned()),
        );
        settle(&mut harness);
    }
    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Misbehave");

    let row = dialog(&harness, "Settings").get_by_role_and_label(Role::Group, "Misbehave");
    assert!(
        row.query_by_role_and_label(
            Role::Alert,
            "It failed too often and stopped for this session."
        )
        .is_some()
    );
    row.get_by_role_and_label(Role::Button, "Try again").focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    settle(&mut harness);

    let rows = harness.state().app().plugins();
    let misbehave = rows.iter().find(|row| row.id == "misbehave").unwrap();
    assert!(misbehave.running && !misbehave.failed, "{misbehave:?}");
    assert!(
        dialog(&harness, "Settings")
            .get_by_role_and_label(Role::Group, "Misbehave")
            .query_by_role_and_label(Role::Button, "Try again")
            .is_none()
    );
}

#[test]
fn the_plugins_page_lists_what_a_plugin_may_use_and_revokes_one_at_a_time() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &folder, "hello");
    });
    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Hello");
    let read = "Read the files and folders in your workspace.";

    // The page itself keeps to one row.
    assert!(harness.query_by_label(read).is_none());
    open_permissions(&mut harness);
    let places = |harness: &Ui| -> Vec<(String, f32)> {
        dialog(harness, "Permissions")
            .query_all(By::new().role(Role::Switch))
            .map(|switch| {
                let name = switch.accesskit_node().label().unwrap();
                (name, switch.rect().top())
            })
            .collect()
    };
    let before = places(&harness);
    assert!(is_on(&harness, read));
    let may_read = |harness: &Ui| {
        let rows = harness.state().app().plugins();
        let hello = rows.iter().find(|row| row.id == "hello").unwrap();
        hello.approved.iter().any(|line| line.description == read)
    };

    turn(&mut harness, read);
    assert!(!is_on(&harness, read) && !may_read(&harness));
    assert_eq!(places(&harness), before, "a line stays in place");
    turn(&mut harness, read);
    assert!(is_on(&harness, read) && may_read(&harness));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Escape closes the dialog alone, and the keyboard goes back.
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Permissions")
            .is_none()
    );
    assert!(
        dialog(&harness, "Settings")
            .get_by_role_and_label(Role::Button, "Modify: Permissions")
            .is_focused()
    );
}

/// In a small window the list scrolls, and Done stays in reach.
#[test]
fn the_permissions_scroll_inside_a_small_window() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let hosts: Vec<String> = (0..20).map(|n| format!("\"h{n}.example.com\"")).collect();
        let network = format!("name = \"network\"\nhosts = [{}]", hosts.join(", "));
        let manifest = plugins::probe_manifest_with(&[&network]);
        let folder = plugins::folder(parent, &manifest, "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });
    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Probe");
    harness.set_size(egui::vec2(640.0, 480.0));
    harness.run();
    open_permissions(&mut harness);

    let window = harness.ctx.content_rect();
    let shown = dialog(&harness, "Permissions");
    assert!(window.contains_rect(shown.rect()), "{:?}", shown.rect());
    let done = shown.get_by_role_and_label(Role::Button, "Done");
    assert!(shown.rect().contains_rect(done.rect()) && done.is_focused());
    let last = "Read the files and folders in your workspace.";
    turn(&mut harness, last);
    let switch = dialog(&harness, "Permissions")
        .get_by_role_and_label(Role::Switch, last)
        .rect();
    let done = dialog(&harness, "Permissions")
        .get_by_role_and_label(Role::Button, "Done")
        .rect();
    assert!(switch.bottom() <= done.top(), "{switch:?} {done:?}");
    assert!(!is_on(&harness, last));
}

/// A build that asks for more shows in the list and on the plugin's row,
/// whose button opens the question.
#[test]
fn a_new_permission_waits_on_the_row_and_its_button_leads_to_the_answer() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let (mut harness, folders) = opened(|app_data, parent| {
        let folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &folder, "hello");
    });
    let wider = format!("{HELLO_MANIFEST}\n[[capabilities]]\nname = \"tools\"\n");
    std::fs::write(folders.1.path().join("plugin/plugin.toml"), wider).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let waits = |harness: &Ui| {
        let rows = harness.state().app().plugins();
        rows.iter()
            .any(|row| row.id == "hello" && !row.update.is_empty())
    };
    while !waits(&harness) {
        assert!(std::time::Instant::now() < until, "no update arrived");
        std::thread::sleep(std::time::Duration::from_millis(20));
        settle(&mut harness);
    }
    open_settings_section(&mut harness, "Plugins");
    assert_eq!(
        dialog(&harness, "Settings")
            .get_by_role_and_label(Role::Button, "Hello settings")
            .accesskit_node()
            .description()
            .as_deref(),
        Some("New version needs your approval")
    );
    open_plugin_details(&mut harness, "Hello");
    let page = dialog(&harness, "Settings").get_by_role_and_label(Role::Group, "Hello");
    assert!(labels(&page).iter().any(|label| label == "Needs approval"));
    page.get_by_role_and_label(Role::Button, "Review: Permissions")
        .click();
    harness.run();
    let asks = "The new version also asks to:";
    let tools = "Offer tools that AI assistants can use.";
    let question = dialog(&harness, "Permissions").get_by_role_and_label(Role::Group, asks);
    assert!(labels(&question).iter().any(|label| label == tools));
    question
        .get_by_role_and_label(Role::Button, "Allow and install")
        .click();
    harness.run();
    settle(&mut harness);

    let shown = dialog(&harness, "Permissions");
    assert!(shown.query_by_role_and_label(Role::Group, asks).is_none());
    assert!(is_on(&harness, tools));
    shown.get_by_role_and_label(Role::Button, "Done").click();
    harness.run();
    assert!(
        dialog(&harness, "Settings")
            .query_by_role_and_label(Role::Button, "Modify: Permissions")
            .is_some()
    );
}

#[test]
fn the_plugins_page_lists_each_network_host_and_command_target_and_revokes_a_host_alone() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let manifest = plugins::probe_manifest_with(&[
            "name = \"network\"\nhosts = [\"api.example.com\"]",
            "name = \"commands\"\ntargets = [\"tasks\"]",
        ]);
        let folder = plugins::folder(parent, &manifest, "plugin.wasm", &probe);
        install_and_enable(app_data, &folder, "probe");
    });
    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Probe");
    let host = "Connect to api.example.com.";
    let target = "Run the commands the tasks plugin offers.";

    open_permissions(&mut harness);
    let shown = labels(&dialog(&harness, "Permissions"));
    for expected in [
        "Read the files and folders in your workspace.",
        host,
        "Add commands to the command palette and offer them to other plugins.",
        target,
        // Its author reads the manifest's names.
        "network",
    ] {
        assert!(shown.iter().any(|label| label == expected), "{shown:?}");
    }
    turn(&mut harness, host);
    assert!(!is_on(&harness, host) && is_on(&harness, target));
    let probe_row = harness
        .state()
        .app()
        .plugins()
        .into_iter()
        .find(|row| row.id == "probe")
        .unwrap();
    assert!(
        probe_row
            .revoked
            .iter()
            .any(|line| line.description == host)
    );
    assert!(
        probe_row
            .approved
            .iter()
            .any(|line| line.description == target)
    );
}

#[test]
fn the_plugins_page_shows_a_shipped_plugin_and_what_it_may_use() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let shipped = shipped_with_hello(&hello);
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let mut harness = harness_registering(app_data.path(), FakePicker::default(), |app| {
        app.set_shipped_plugins(shipped.path().to_owned());
    });
    settle(&mut harness);

    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Hello");

    let row = dialog(&harness, "Settings").get_by_role_and_label(Role::Group, "Hello");
    assert_eq!(labels(&row), ["Permissions", "Version 0.1.0"]);
    open_permissions(&mut harness);
    let shown = labels(&dialog(&harness, "Permissions"));
    let views = "Add pages to the rail and show panels in them.";
    assert!(shown.iter().any(|label| label == views), "{shown:?}");
    assert!(is_on(&harness, views));
    // Only a plugin's author needs the manifest's names.
    assert!(!shown.iter().any(|label| label == "views"), "{shown:?}");
}

#[test]
fn removing_a_plugin_asks_first_and_back_returns_to_the_list() {
    let Some(hello) = plugins::built("hello_plugin") else {
        return;
    };
    let (mut harness, _folders) = opened(|app_data, parent| {
        let folder = plugins::folder(parent, HELLO_MANIFEST, "hello_plugin.wasm", &hello);
        install_and_enable(app_data, &folder, "hello");
    });
    open_settings_section(&mut harness, "Plugins");
    open_plugin_details(&mut harness, "Hello");
    dialog(&harness, "Settings")
        .get_by_role_and_label(Role::Button, "Back to plugins")
        .click();
    harness.run();
    dialog(&harness, "Settings")
        .get_by_role_and_label(Role::Button, "Hello settings")
        .click();
    harness.run();

    let remove = |harness: &mut Ui| {
        let button = dialog(harness, "Settings")
            .get_by_role_and_label(Role::Group, "Hello")
            .get_by_role_and_label(Role::Button, "Remove");
        button.scroll_to_me();
        harness.run();
        dialog(harness, "Settings")
            .get_by_role_and_label(Role::Button, "Remove")
            .focus();
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
    };
    remove(&mut harness);
    assert!(
        harness
            .state()
            .app()
            .plugins()
            .iter()
            .any(|row| row.id == "hello" && row.installed),
        "removing asks first"
    );
    harness
        .get_by_role_and_label(Role::Dialog, "Remove Hello")
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    assert!(
        dialog(&harness, "Settings")
            .get_by_role_and_label(Role::Button, "Remove")
            .is_focused()
    );
    assert!(
        harness
            .state()
            .app()
            .plugins()
            .iter()
            .any(|row| row.id == "hello" && row.installed)
    );

    remove(&mut harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Remove Hello")
        .get_by_role_and_label(Role::Button, "Remove")
        .click();
    harness.run();
    settle(&mut harness);
    assert!(
        harness
            .state()
            .app()
            .plugins()
            .iter()
            .all(|row| row.id != "hello" || !row.installed)
    );
}
