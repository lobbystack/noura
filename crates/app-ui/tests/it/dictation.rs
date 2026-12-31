//! The Dictation plugin's page in Settings through AccessKit: where the
//! indicator shows as radio buttons, whether sounds play, and custom
//! words you add from a form and remove from each word's menu. Every
//! change lands in this device's settings, `plugin-settings/dictation.yaml`
//! in the app data folder, and none in the workspace.

use crate::support;
use std::path::PathBuf;
use std::sync::Arc;

use app_core::{DictationSound, LanguageChoice, Platform, SoundVoice};
use egui::{Key, Modifiers, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use speech::signals::{Position, Sound};
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with, plugins, press, press_with, settle,
};

type Ui = Harness<'static, app_ui::NouraUi>;

struct Opened {
    harness: Ui,
    system: Arc<FakeSystem>,
    workspace: PathBuf,
    /// This device's settings for Dictation.
    settings: PathBuf,
    /// This device's speech state file.
    speech_state: PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with Dictation installed and on, with Settings open at its
/// page. `None` when the plugin isn't built.
fn opened() -> Option<Opened> {
    opened_with(None, false)
}

/// [`opened`] on a device whose settings for Dictation are `stored`, with
/// `indicator_available` controlling whether the desktop shows the pill.
fn opened_with(stored: Option<&str>, indicator_available: bool) -> Option<Opened> {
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
    let system = FakeSystem::new(Platform::current());
    system.signals.set_indicator_available(indicator_available);
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    open_page(&mut harness);
    Some(Opened {
        harness,
        system,
        workspace,
        settings: app_data.path().join("plugin-settings/dictation.yaml"),
        speech_state: app_data.path().join("speech/state.json"),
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
fn the_page_holds_the_shortcut_mode_the_indicator_language_sounds_and_custom_words() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    let shortcut_mode = page(harness).get_by_role_and_label(Role::Button, "Shortcut mode");
    assert_eq!(
        shortcut_mode.accesskit_node().value().as_deref(),
        Some("Hold or double-tap")
    );
    // Indicator, Language, and Sound render as single-line right-aligned dropdowns.
    let language = page(harness).get_by_role_and_label(Role::ComboBox, "Language");
    assert_eq!(
        language.accesskit_node().value().as_deref(),
        Some("Default")
    );
    // Only one Language dropdown exists on Dictation's page (inside the card, not beside Models).
    assert_eq!(
        page(harness)
            .query_all_by_role_and_label(Role::ComboBox, "Language")
            .count(),
        1
    );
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

    let sound = page(harness).get_by_role_and_label(Role::ComboBox, "Sound");
    assert_eq!(sound.accesskit_node().value().as_deref(), Some("Glass"));
    assert!(
        page(harness)
            .query_by_role_and_label(Role::CheckBox, "Sounds")
            .is_none(),
        "no duplicate boolean Sounds checkbox"
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Open the Shortcut mode modal, verify all 4 modes, pick Tap, close on Done.
    shortcut_mode.click();
    harness.run_steps(3);
    let modal = harness.get_by_role_and_label(Role::Dialog, "Shortcut mode");
    let mode_group = modal.get_by_role_and_label(Role::RadioGroup, "Shortcut mode");
    let modes: Vec<String> = mode_group
        .query_all(By::new().role(Role::RadioButton))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(modes, ["Hold or double-tap", "Hold", "Tap", "Double-tap"]);
    mode_group
        .get_by_role_and_label(Role::RadioButton, "Tap")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(Role::Dialog, "Shortcut mode")
        .get_by_role_and_label(Role::Button, "Done")
        .click();
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Shortcut mode")
            .is_none()
    );
    assert_eq!(
        page(harness)
            .get_by_role_and_label(Role::Button, "Shortcut mode")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("Tap")
    );

    // Sound dropdown lists all voices and previews Felt, plays nothing for Off.
    page(harness)
        .get_by_role_and_label(Role::ComboBox, "Sound")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Felt")
        .click();
    settle(harness);
    assert_eq!(
        opened.system.signals.played(),
        [(SoundVoice::Felt, Sound::Start)],
        "picking Felt previews its start sound"
    );
    page(harness)
        .get_by_role_and_label(Role::ComboBox, "Sound")
        .click();
    settle(harness);
    harness.get_by_role_and_label(Role::MenuItem, "Off").click();
    settle(harness);
    assert_eq!(
        opened.system.signals.played(),
        [(SoundVoice::Felt, Sound::Start)],
        "picking Off plays nothing"
    );
    add_word(harness, "Noura");
    add_word(harness, "ChargeBee");

    let text = file(&opened);
    assert!(text.contains("activation: toggle"), "{text}");
    assert!(text.contains("- Noura"), "{text}");
    assert!(text.contains("- ChargeBee"), "{text}");
    let speech_state = std::fs::read_to_string(&opened.speech_state).unwrap();
    assert!(
        speech_state.contains("\"sound\": \"off\""),
        "{speech_state}"
    );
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
fn shortcut_mode_modal_closes_on_escape_respects_reduced_motion_and_localizes() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    // Enable reduced motion so opening the modal settles without repaint loops.
    harness
        .ctx
        .all_styles_mut(|style| style.animation_time = 0.0);

    page(harness)
        .get_by_role_and_label(Role::Button, "Shortcut mode")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Shortcut mode")
        .get_by_role_and_label(Role::RadioButton, "Double-tap")
        .click();
    settle(harness);
    press(harness, Key::Escape);
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Shortcut mode")
            .is_none(),
        "Escape closes the Shortcut mode modal"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some(),
        "Escape leaves Settings open"
    );
    assert!(file(&opened).contains("activation: double-tap"));
    let harness = &mut opened.harness;

    for (choice, dialog_label, mode_label, done_label, modes) in [
        (
            LanguageChoice::Fr,
            "Réglages",
            "Mode du raccourci",
            "Terminé",
            [
                "Maintenir ou double appui",
                "Maintenir",
                "Appui",
                "Double appui",
            ],
        ),
        (
            LanguageChoice::Es,
            "Ajustes",
            "Modo del atajo",
            "Listo",
            ["Mantener o doble toque", "Mantener", "Toque", "Doble toque"],
        ),
    ] {
        harness.state_mut().app_mut().set_language(choice);
        settle(harness);
        harness
            .get_by_role_and_label(Role::Dialog, dialog_label)
            .get_by_role_and_label(Role::Button, mode_label)
            .click();
        settle(harness);
        let modal = harness.get_by_role_and_label(Role::Dialog, mode_label);
        let shown: Vec<String> = modal
            .get_by_role_and_label(Role::RadioGroup, mode_label)
            .query_all(By::new().role(Role::RadioButton))
            .filter_map(|button| button.accesskit_node().label())
            .collect();
        assert_eq!(shown, modes, "{choice:?}");
        modal
            .get_by_role_and_label(Role::Button, done_label)
            .click();
        settle(harness);
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    }
}

/// A version before 0.8.2 may have saved how the text goes in. Noura says
/// nothing about it and leaves it in the file; the shortcut mode is kept.
#[test]
fn an_old_paste_choice_stays_in_the_file_unused() {
    let old = "activation: toggle\npaste: typing\nsounds: true\n";
    let Some(mut opened) = opened_with(Some(old), false) else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(page(harness).query_by_role(Role::Alert).is_none());
    let shortcut = page(harness).get_by_role_and_label(Role::Button, "Shortcut mode");
    assert!(shortcut.rect().height() > 0.0);
    assert_eq!(shortcut.accesskit_node().value().as_deref(), Some("Tap"));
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
    let mode = page(harness).get_by_role_and_label(Role::Button, "Shortcut mode");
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

    // Pressing and releasing a bare modifier (Alt / Option) records it.
    page(harness)
        .get_by_role_and_label(Role::Button, "Change keys")
        .click();
    settle(harness);
    harness.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    harness.run();
    harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    settle(harness);
    let app = harness.state().app();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt");
    assert_eq!(keys(harness), [app.keys_label("Alt")]);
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

#[test]
fn indicator_position_and_sound_voices_preview_persist_and_localize() {
    let Some(mut opened) = opened_with(None, true) else {
        return;
    };
    let harness = &mut opened.harness;
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Indicator dropdown switches between Top, Bottom, and Off, persisting
    // to this device's dictation.yaml and previewing the pill at that edge.
    let pick_combo = |harness: &mut Ui, combo: &str, item: &str| {
        page(harness)
            .get_by_role_and_label(Role::ComboBox, combo)
            .click();
        settle(harness);
        harness.get_by_role_and_label(Role::MenuItem, item).click();
        settle(harness);
    };
    assert_eq!(
        page(harness)
            .get_by_role_and_label(Role::ComboBox, "Indicator")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("Top")
    );

    pick_combo(harness, "Indicator", "Bottom");
    assert!(
        std::fs::read_to_string(&opened.settings)
            .unwrap_or_default()
            .contains("indicator: bottom")
    );
    assert_eq!(
        opened
            .system
            .signals
            .shown()
            .last()
            .map(|s| (s.position, s.preview)),
        Some((Position::Bottom, true))
    );

    pick_combo(harness, "Indicator", "Top");
    assert!(
        std::fs::read_to_string(&opened.settings)
            .unwrap_or_default()
            .contains("indicator: top")
    );
    assert_eq!(
        opened
            .system
            .signals
            .shown()
            .last()
            .map(|s| (s.position, s.preview)),
        Some((Position::Top, true))
    );

    // Sound voices preview on selection and when re-clicking the active voice.
    pick_combo(harness, "Sound", "Hum");
    pick_combo(harness, "Sound", "Hum");
    pick_combo(harness, "Sound", "Glass");
    pick_combo(harness, "Sound", "Off");
    pick_combo(harness, "Sound", "Off");
    assert_eq!(
        opened.system.signals.played(),
        [
            (SoundVoice::Hum, Sound::Start),
            (SoundVoice::Hum, Sound::Start),
            (SoundVoice::Glass, Sound::Start),
        ]
    );
    assert_eq!(harness.state().app().dictation_sound(), DictationSound::Off);

    // French and Spanish labels render cleanly with zero unnamed widgets.
    for (choice, dialog_label, indicator_label, sound_label, voices) in [
        (
            LanguageChoice::Fr,
            "Réglages",
            "Indicateur",
            "Son",
            ["Verre", "Feutre", "Murmure", "Désactivé"],
        ),
        (
            LanguageChoice::Es,
            "Ajustes",
            "Indicador",
            "Sonido",
            ["Cristal", "Fieltro", "Murmullo", "Desactivado"],
        ),
    ] {
        harness.state_mut().app_mut().set_language(choice);
        settle(harness);
        let dialog = harness.get_by_role_and_label(Role::Dialog, dialog_label);
        dialog.get_by_role_and_label(Role::ComboBox, indicator_label);
        dialog
            .get_by_role_and_label(Role::ComboBox, sound_label)
            .click();
        settle(harness);
        let shown: Vec<String> = harness
            .query_all(By::new().role(Role::MenuItem))
            .filter_map(|item| item.accesskit_node().label())
            .collect();
        assert_eq!(shown, voices, "{choice:?}");
        press(harness, Key::Escape);
        settle(harness);
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    }
}
