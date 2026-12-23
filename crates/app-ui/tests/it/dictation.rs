//! The Dictation plugin's page in Settings through AccessKit: the
//! shortcut's behavior and the paste method as radio buttons, and custom
//! words you add from a form and remove from each word's menu. Every
//! change lands in this device's settings, `plugin-settings/dictation.yaml`
//! in the app data folder, and none in the workspace.

use crate::support;
use std::path::PathBuf;

use egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::{FakePicker, create_workspace, harness, plugins, press, press_with, settle};

type Ui = Harness<'static, app_ui::NouraUi>;

struct Opened {
    harness: Ui,
    workspace: PathBuf,
    /// This device's settings for Dictation.
    settings: PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with Dictation installed and on, with Settings open at its
/// page. `None` when the plugin isn't built.
fn opened() -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    plugins::install_shipped(app_data.path(), parent.path(), &[plugins::DICTATION], true)?;
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    open_page(&mut harness);
    Some(Opened {
        harness,
        workspace,
        settings: app_data.path().join("plugin-settings/dictation.yaml"),
        _folders: (app_data, parent),
    })
}

/// Open Settings at Dictation's page inside Plugins.
fn open_page(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    settings(harness)
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "Plugins")
        .click();
    settle(harness);
    settings(harness)
        .get_by_role_and_label(Role::Button, "Dictation settings")
        .click();
    settle(harness);
}

fn settings(harness: &Ui) -> egui_kittest::Node<'_> {
    harness.get_by_role_and_label(Role::Dialog, "Settings")
}

fn page(harness: &Ui) -> egui_kittest::Node<'_> {
    settings(harness)
}

fn file(opened: &Opened) -> String {
    std::fs::read_to_string(&opened.settings).unwrap_or_default()
}

fn add_word(harness: &mut Ui, word: &str) {
    page(harness)
        .get_by_role_and_label(Role::Form, "New custom word")
        .get_by_role_and_label(Role::TextInput, "Word")
        .focus();
    settle(harness);
    harness
        .query_all(By::new())
        .find(|node| node.is_focused())
        .expect("the word field has focus")
        .type_text(word);
    settle(harness);
    page(harness)
        .get_by_role_and_label(Role::Form, "New custom word")
        .get_by_role_and_label(Role::Button, "Add")
        .click();
    settle(harness);
}

#[test]
fn the_page_holds_the_shortcut_behavior_the_paste_method_and_custom_words() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    let shortcut = page(harness).get_by_role_and_label(Role::RadioGroup, "Shortcut");
    let modes: Vec<String> = shortcut
        .query_all(By::new().role(Role::RadioButton))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(modes, ["Hold or tap", "Hold", "Toggle"]);
    let methods: Vec<String> = page(harness)
        .get_by_role_and_label(Role::RadioGroup, "Paste with")
        .query_all(By::new().role(Role::RadioButton))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(methods, ["Clipboard", "Typing"]);
    assert!(
        page(harness)
            .query_by_role_and_label(Role::ListBox, "Custom words")
            .is_none(),
        "no list before the first word"
    );
    assert!(
        !opened.settings.exists(),
        "the page writes nothing until you change something"
    );

    page(harness)
        .get_by_role_and_label(Role::RadioButton, "Toggle")
        .click();
    settle(harness);
    page(harness)
        .get_by_role_and_label(Role::RadioButton, "Typing")
        .click();
    settle(harness);
    add_word(harness, "Noura");
    add_word(harness, "ChargeBee");

    let text = file(&opened);
    assert!(text.contains("activation: toggle"), "{text}");
    assert!(text.contains("paste: typing"), "{text}");
    assert!(text.contains("- Noura"), "{text}");
    assert!(text.contains("- ChargeBee"), "{text}");
    assert!(!opened.workspace.join("Settings").exists());
    assert!(!opened.workspace.join(".noura/settings").exists());

    let harness = &mut opened.harness;
    let words: Vec<String> = page(harness)
        .get_by_role_and_label(Role::ListBox, "Custom words")
        .query_all(By::new().role(Role::ListBoxOption))
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(words, ["Noura", "ChargeBee"]);
    assert_eq!(
        page(harness)
            .get_by_role_and_label(Role::Form, "New custom word")
            .get_by_role_and_label(Role::TextInput, "Word")
            .value()
            .as_deref(),
        Some(""),
        "the field clears once the word is in"
    );
}

#[test]
fn a_word_already_in_the_list_says_so_and_a_menu_removes_one() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    add_word(harness, "Noura");
    add_word(harness, "Noura");
    let shown: Vec<String> = page(harness)
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect();
    assert!(
        shown
            .iter()
            .any(|label| label == "\u{201c}Noura\u{201d} is already in the list."),
        "{shown:?}"
    );

    // From the keyboard: select the word, open its menu, choose Remove.
    page(harness)
        .get_by_role_and_label(Role::ListBox, "Custom words")
        .get_by_role_and_label(Role::ListBoxOption, "Noura")
        .click();
    settle(harness);
    press_with(harness, Modifiers::SHIFT, Key::F10);
    assert!(
        harness
            .get_by_label("Actions for Noura")
            .get_by_role_and_label(Role::MenuItem, "Remove")
            .is_focused()
    );
    press(harness, Key::Enter);
    settle(harness);
    let text = file(&opened);
    assert!(text.contains("words: []"), "{text}");
    let harness = &mut opened.harness;
    // Choosing a menu item keeps Settings open.
    harness.get_by_role_and_label(Role::Dialog, "Settings");
    assert!(
        page(harness)
            .query_by_role_and_label(Role::ListBox, "Custom words")
            .is_none()
    );
}

#[test]
fn change_keys_opens_speech_where_the_dictation_shortcut_records_its_keys() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    page(harness)
        .get_by_role_and_label(Role::Button, "Change keys")
        .click_accesskit();
    settle(harness);

    let current = harness.state().app().settings().unwrap().clone();
    assert_eq!(current.section, app_core::settings_section::PLUGINS);
    assert_eq!(current.plugin_details.as_deref(), Some("dictation"));
    settings(harness)
        .get_by_role_and_label(Role::Group, "Shortcuts")
        .get_by_role_and_label(Role::Button, "Dictation");
}

#[test]
fn while_it_is_off_its_page_offers_no_model_and_no_shortcut() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let groups = |harness: &Ui| {
        ["Models", "Shortcuts"].map(|name| {
            settings(harness)
                .query_by_role_and_label(Role::Group, name)
                .is_some()
        })
    };
    assert_eq!(groups(harness), [true, true]);

    let mut turn = |on: bool| {
        let app = harness.state_mut().app_mut();
        assert!(app.act_on_plugin("dictation", app_core::PluginAction::SetEnabled(on)));
        settle(harness);
        settle(harness);
        groups(harness)
    };
    assert_eq!(turn(false), [false, false]);
    assert_eq!(turn(true), [true, true]);
}
