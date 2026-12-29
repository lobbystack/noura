//! The Dictation plugin's page in Settings through AccessKit: where the
//! indicator shows as radio buttons, whether sounds play, and custom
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
    opened_with(None)
}

/// [`opened`] on a device whose settings for Dictation are `stored`.
fn opened_with(stored: Option<&str>) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    if let Some(stored) = stored {
        std::fs::create_dir_all(app_data.path().join("plugin-settings")).unwrap();
        std::fs::write(
            app_data.path().join("plugin-settings/dictation.yaml"),
            stored,
        )
        .unwrap();
    }
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    // With a model here, the page doesn't start with its download.
    let models = app_data.path().join("speech/models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("whisper-small-Q8_0.gguf"), b"GGUF").unwrap();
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
fn the_page_holds_the_shortcut_mode_the_indicator_sounds_and_custom_words() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    let shortcut = page(harness).get_by_role_and_label(Role::RadioGroup, "Shortcut mode");
    let modes: Vec<String> = shortcut
        .query_all(By::new().role(Role::RadioButton))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(modes, ["Hold or tap", "Hold", "Toggle"]);
    // This headless desktop shows no indicator, so the page says so where
    // its positions go.
    page(harness).get_by_label("The indicator can't show on this desktop.");
    assert!(
        page(harness).query_by_label("Paste with").is_none(),
        "the paste method is no longer a setting"
    );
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
        .get_by_role_and_label(Role::CheckBox, "Sounds")
        .click();
    settle(harness);
    add_word(harness, "Noura");
    add_word(harness, "ChargeBee");

    let text = file(&opened);
    assert!(text.contains("activation: toggle"), "{text}");
    assert!(text.contains("sounds: false"), "{text}");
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

/// A version before 0.8.2 may have saved how the text goes in. Noura says
/// nothing about it and leaves it in the file; the shortcut mode is kept.
#[test]
fn an_old_paste_choice_stays_in_the_file_unused() {
    let old = "activation: toggle\npaste: typing\nsounds: true\n";
    let Some(mut opened) = opened_with(Some(old)) else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(page(harness).query_by_role(Role::Alert).is_none());
    let shortcut = page(harness).get_by_role_and_label(Role::RadioGroup, "Shortcut mode");
    assert!(shortcut.rect().height() > 0.0);
    assert!(page(harness).query_by_label("Paste with").is_none());
    add_word(harness, "Noura");
    assert_eq!(
        file(&opened),
        "activation: toggle\nindicator: top\npaste: typing\nsounds: true\nwords:\n- Noura\n"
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

/// The keys Dictation's page shows for its shortcut.
fn keys(harness: &Ui) -> Vec<String> {
    page(harness)
        .get_by_role_and_label(Role::Group, "Shortcut")
        .query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .filter(|text| text != "Shortcut")
        .collect()
}

#[test]
fn change_keys_shows_the_keys_and_records_new_ones_where_you_press_it() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let app = harness.state().app();
    let declared = app.keys_label(&app.global_shortcuts()[0].keys);
    assert_eq!(keys(harness), [declared]);

    let change = page(harness).get_by_role_and_label(Role::Button, "Change keys");
    let mode = page(harness).get_by_role_and_label(Role::RadioGroup, "Shortcut mode");
    assert!(
        change.rect().bottom() <= mode.rect().top(),
        "the keys come first on the page"
    );
    // In view, so a press of the mouse reaches it.
    change.click();
    settle(harness);
    assert_eq!(keys(harness), ["Press keys"]);
    page(harness).get_by_role_and_label(Role::Button, "Cancel");

    harness.key_press_modifiers(Modifiers::ALT | Modifiers::SHIFT, Key::D);
    settle(harness);
    let app = harness.state().app();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt+Shift+D");
    assert_eq!(keys(harness), [app.keys_label("Alt+Shift+D")]);
    page(harness).get_by_role_and_label(Role::Button, "Reset");
    // The page has the shortcut in one place.
    assert_eq!(
        page(harness)
            .query_all(By::new().role(Role::Button).label("Change keys"))
            .count(),
        1
    );
}

#[test]
fn in_a_narrow_window_the_keys_keep_clear_of_the_shortcut_s_name() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .set_language(app_core::LanguageChoice::Fr);
    harness.set_size(egui::vec2(640.0, 700.0));
    settle(harness);
    let app = harness.state().app();
    let keys = app.keys_label(&app.global_shortcuts()[0].keys);
    let row = harness.get_by_role_and_label(Role::Group, "Raccourci");
    let labels: Vec<_> = row
        .query_all(By::new().role(Role::Label))
        .map(|label| (label.accesskit_node().value(), label.rect()))
        .collect();
    let of = |text: &str| {
        let found = labels
            .iter()
            .find(|(value, _)| value.as_deref() == Some(text));
        found.unwrap_or_else(|| panic!("{text}: {labels:?}")).1
    };
    assert!(of("Raccourci").right() <= of(&keys).left(), "{labels:?}");
    let change = row.get_by_role_and_label(Role::Button, "Modifier les touches");
    assert!(change.rect().right() <= row.rect().right() + 1.0);
    assert!(change.rect().left() >= row.rect().left());
}

#[test]
fn while_it_is_off_its_page_offers_no_model_and_no_shortcut() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let groups = |harness: &Ui| {
        ["Models", "Shortcut"].map(|name| {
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
