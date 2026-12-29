//! Settings > Speech through AccessKit: the Models table with its search,
//! its Live preview and Translates filters, its sections, the radio that
//! picks the model in use, download with its progress in the row, and
//! delete, and a plugin's shortcuts at the top of its page: their keys as
//! the app's platform writes them, recorded anew with Change keys, a
//! shortcut whose plugin is off and one whose keys the system refused.

use crate::support;
use app_core::{Platform, PluginAction};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, plugins, settle};

fn labels_in(harness: &Ui, group: &str) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, group)
        .query_all(By::new().role(Role::Label))
        .filter_map(|node| node.accesskit_node().value())
        .collect()
}

/// The rows of section `group`, by model name.
fn rows_in(harness: &Ui, group: &str) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, group)
        .query_all(By::new().role(Role::Group))
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

fn has_section(harness: &Ui, group: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Group, group)
        .is_some()
}

fn toggled(harness: &Ui, role: Role, label: &str) -> bool {
    harness
        .get_by_role_and_label(role, label)
        .accesskit_node()
        .toggled()
        == Some(Toggled::True)
}

fn speech_settings(
    app_data: &std::path::Path,
    system: std::sync::Arc<FakeSystem>,
) -> (Ui, tempfile::TempDir) {
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data, &parent.path().join("Garden"));
    let mut harness = harness_with(app_data, FakePicker::default(), system);
    settle(&mut harness);
    harness.state_mut().app_mut().open_settings_at("speech");
    settle(&mut harness);
    (harness, parent)
}

/// A model file where the catalog expects it.
fn downloaded(app_data: &std::path::Path, file: &str) -> std::path::PathBuf {
    let path = app_data.join("speech/models").join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"GGUF").unwrap();
    path
}

fn search(harness: &mut Ui, text: &str) {
    let field = harness.get_by_label("Search models");
    field.focus();
    field.type_text(text);
    settle(harness);
}

#[test]
fn the_models_table_lists_your_sections_with_grades_and_labeled_controls() {
    let app_data = tempfile::tempdir().unwrap();
    let (harness, _parent) = speech_settings(app_data.path(), FakeSystem::new(Platform::current()));

    harness.get_by_role_and_label(Role::Group, "Models");
    harness.get_by_label("Search models");
    harness.get_by_label("Language");
    assert!(!toggled(&harness, Role::Button, "Live preview"));
    assert!(!toggled(&harness, Role::Button, "Translates"));
    assert!(labels_in(&harness, "On this computer").contains(&"No models yet".to_owned()));
    let yours = harness.get_by_role_and_label(Role::Group, "For your languages");
    let first = yours
        .query_all(By::new().role(Role::Group))
        .next()
        .expect("a model for English");
    let name = first.accesskit_node().label().unwrap();
    assert!(
        first.query_all(By::new().role(Role::Label)).any(|node| node
            .accesskit_node()
            .value()
            .as_deref()
            == Some("Recommended")),
        "{name} comes first and is recommended"
    );
    yours.get_by_role_and_label(Role::Button, &format!("Download {name}"));
    yours.get_by_role_and_label(Role::Group, "Parakeet Ultra");
    let grades = labels_in(&harness, "Parakeet Ultra");
    assert!(grades.contains(&"English A".to_owned()), "{grades:?}");
    // English is the only column until you speak another language.
    assert!(!grades.iter().any(|text| text.contains("French")));
    harness
        .get_by_role_and_label(Role::Group, "Parakeet Ultra")
        .get_by_role_and_label(Role::Meter, "Speed");
    // The onboarding block and its Not now are gone.
    assert!(!has_section(&harness, "Get started"));
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Not now")
            .is_none()
    );
    assert!(!has_section(&harness, "Other models"));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn another_language_adds_its_column_and_grades() {
    let app_data = tempfile::tempdir().unwrap();
    let (mut harness, _parent) =
        speech_settings(app_data.path(), FakeSystem::new(Platform::current()));
    harness
        .get_by_role_and_label(Role::ComboBox, "Language")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "French")
        .click();
    settle(&mut harness);
    assert_eq!(
        harness.state().app().speech_language().as_deref(),
        Some("fr")
    );

    harness
        .get_by_role_and_label(Role::Group, "For your languages")
        .get_by_role_and_label(Role::Group, "Parakeet Ultra");
    let grades = labels_in(&harness, "Parakeet Ultra");
    assert!(grades.contains(&"English A".to_owned()), "{grades:?}");
    assert!(grades.contains(&"French A".to_owned()), "{grades:?}");
    // Parakeet TDT v2 hears only English.
    assert!(!rows_in(&harness, "For your languages").contains(&"Parakeet TDT 0.6B v2".to_owned()));
}

#[test]
fn search_and_the_filters_narrow_the_table() {
    let app_data = tempfile::tempdir().unwrap();
    let (mut harness, _parent) =
        speech_settings(app_data.path(), FakeSystem::new(Platform::current()));

    search(&mut harness, "whisper large");
    assert!(!has_section(&harness, "On this computer"));
    let mut found = rows_in(&harness, "For your languages");
    if has_section(&harness, "Other models") {
        found.extend(rows_in(&harness, "Other models"));
    }
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|name| name.contains("Whisper Large")),
        "{found:?}"
    );

    search(&mut harness, " zzz");
    harness.get_by_label("No models match");

    harness.get_by_label("Search models").focus();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.key_press(egui::Key::Backspace);
    settle(&mut harness);
    assert!(has_section(&harness, "On this computer"));

    harness
        .get_by_role_and_label(Role::Button, "Live preview")
        .click_accesskit();
    settle(&mut harness);
    assert!(toggled(&harness, Role::Button, "Live preview"));
    let live = rows_in(&harness, "For your languages");
    assert!(!live.is_empty());
    for name in &live {
        harness
            .get_by_role_and_label(Role::Group, name)
            .get_by_role_and_label(Role::Image, "Live preview");
    }

    harness
        .get_by_role_and_label(Role::Button, "Translates")
        .click_accesskit();
    settle(&mut harness);
    // No model both streams and translates.
    harness.get_by_label("No models match");
}

#[test]
fn the_radio_picks_the_model_in_use_and_delete_removes_its_file() {
    let app_data = tempfile::tempdir().unwrap();
    let ultra = downloaded(app_data.path(), "parakeet-ultra-Q8_0.gguf");
    let small = downloaded(app_data.path(), "whisper-small-Q8_0.gguf");
    let (mut harness, _parent) =
        speech_settings(app_data.path(), FakeSystem::new(Platform::current()));

    let here = rows_in(&harness, "On this computer");
    assert_eq!(here, ["Parakeet Ultra", "Whisper Small"]);
    assert!(toggled(&harness, Role::RadioButton, "Parakeet Ultra"));
    assert!(!toggled(&harness, Role::RadioButton, "Whisper Small"));
    assert!(!rows_in(&harness, "For your languages").contains(&"Parakeet Ultra".to_owned()));

    harness
        .get_by_role_and_label(Role::RadioButton, "Whisper Small")
        .click_accesskit();
    settle(&mut harness);
    assert!(toggled(&harness, Role::RadioButton, "Whisper Small"));
    assert!(!toggled(&harness, Role::RadioButton, "Parakeet Ultra"));
    assert_eq!(rows_in(&harness, "On this computer")[0], "Whisper Small");

    harness
        .get_by_role_and_label(Role::Button, "Delete Whisper Small")
        .click_accesskit();
    settle(&mut harness);
    assert!(small.exists(), "deleting asks first");
    harness
        .get_by_role_and_label(Role::Dialog, "Delete Whisper Small")
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    settle(&mut harness);
    assert!(small.exists());
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Delete Whisper Small")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::Button, "Delete Whisper Small")
        .click_accesskit();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Delete Whisper Small")
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    settle(&mut harness);
    assert!(!small.exists());
    assert!(ultra.exists());
    assert_eq!(rows_in(&harness, "On this computer"), ["Parakeet Ultra"]);
    assert!(toggled(&harness, Role::RadioButton, "Parakeet Ultra"));

    harness
        .get_by_role_and_label(Role::Button, "Delete Parakeet Ultra")
        .click_accesskit();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Dialog, "Delete Parakeet Ultra")
        .get_by_role_and_label(Role::Button, "Delete")
        .click();
    settle(&mut harness);
    assert!(!ultra.exists());
    assert!(labels_in(&harness, "On this computer").contains(&"No models yet".to_owned()));
}

#[test]
fn a_download_shows_its_progress_in_the_row() {
    let app_data = tempfile::tempdir().unwrap();
    // A server that takes the connection and never answers, so the
    // download stays under way.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let system = FakeSystem::new(Platform::current());
    *system.speech_endpoint.lock().unwrap() = format!("http://{}", listener.local_addr().unwrap());
    let (mut harness, _parent) = speech_settings(app_data.path(), system);

    harness
        .get_by_role_and_label(Role::Button, "Download Parakeet Ultra")
        .click_accesskit();
    // The row spins while it downloads, so it never settles.
    harness.run_steps(4);
    let row = harness.get_by_role_and_label(Role::Group, "Parakeet Ultra");
    assert!(
        row.query_all(By::new().role(Role::Label))
            .filter_map(|node| node.accesskit_node().value())
            .any(|text| text.starts_with("Downloading 0% of "))
    );
    row.get_by_role_and_label(Role::Button, "Cancel Parakeet Ultra")
        .click_accesskit();
    harness.run_steps(2);
    drop(listener);
}

/// The probe plugin's page in Settings on `platform`, with the plugin on
/// and its Dictation shortcut on Alt+Space.
fn speech_with_a_shortcut(
    app_data: &std::path::Path,
    parent: &std::path::Path,
    platform: Platform,
) -> Option<Ui> {
    let probe = plugins::built("probe_plugin")?;
    create_workspace(app_data, &parent.join("Garden"));
    let manifest = plugins::probe_manifest_with(&["name = \"global-shortcuts\"\n\
         shortcuts = [{ id = \"paste\", title = \"Dictation\", keys = \"Alt+Space\" }]"]);
    let folder = plugins::folder(parent, &manifest, "plugin.wasm", &probe);
    plugins::install_and_enable(app_data, &folder, "probe");
    let system = FakeSystem::new(platform);
    let mut harness = harness_with(app_data, FakePicker::default(), system);
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("plugin-settings:probe");
    settle(&mut harness);
    Some(harness)
}

/// The keys the Dictation shortcut shows.
fn shortcut_keys(harness: &Ui) -> Option<String> {
    shortcut_lines(harness)
        .into_iter()
        .find(|line| line != "Shortcut")
}

/// Press Change keys.
fn click_shortcut(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Group, "Shortcut")
        .get_by_role_and_label(Role::Button, "Change keys")
        .click();
    settle(harness);
}

fn shortcut_lines(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Group, "Shortcut")
        .query_all(By::new().role(Role::Label))
        .filter_map(|node| node.accesskit_node().value())
        .collect()
}

#[test]
fn a_shortcut_shows_its_keys_as_the_app_s_platform_writes_them() {
    for (platform, keys) in [
        (Platform::MacOs, "\u{2325}Space"),
        (Platform::Windows, "Alt+Space"),
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        let Some(harness) = speech_with_a_shortcut(app_data.path(), parent.path(), platform) else {
            return;
        };
        assert_eq!(
            shortcut_keys(&harness).as_deref(),
            Some(keys),
            "{platform:?}"
        );
    }
}

#[test]
fn a_click_records_the_next_keys_you_press_and_reset_brings_the_plugin_s_back() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let Some(mut harness) = speech_with_a_shortcut(app_data.path(), parent.path(), Platform::MacOs)
    else {
        return;
    };

    click_shortcut(&mut harness);
    assert_eq!(shortcut_keys(&harness).as_deref(), Some("Press keys"));
    assert!(harness.state().app().global_shortcuts_paused());
    // ⌘W would close the window; while recording it is only keys.
    harness.key_press_modifiers(
        egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND,
        egui::Key::W,
    );
    settle(&mut harness);
    assert!(
        shortcut_lines(&harness)
            .iter()
            .any(|line| line.starts_with("Noura uses these keys for ")),
        "{:?}",
        shortcut_lines(&harness)
    );
    assert_eq!(shortcut_keys(&harness).as_deref(), Some("\u{2325}Space"));
    assert!(!harness.state().app().global_shortcuts_paused());

    click_shortcut(&mut harness);
    harness.key_press_modifiers(egui::Modifiers::ALT | egui::Modifiers::SHIFT, egui::Key::D);
    settle(&mut harness);
    assert_eq!(
        shortcut_keys(&harness).as_deref(),
        Some("\u{2325}\u{21e7}D")
    );
    assert_eq!(
        harness.state().app().global_shortcuts()[0].keys,
        "Alt+Shift+D"
    );
    assert!(!harness.state().app().global_shortcuts_paused());

    // Escape keeps the keys, and leaves Settings open.
    click_shortcut(&mut harness);
    harness.key_press(egui::Key::Escape);
    settle(&mut harness);
    assert_eq!(
        shortcut_keys(&harness).as_deref(),
        Some("\u{2325}\u{21e7}D")
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Shortcut")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Group, "Shortcut")
        .get_by_role_and_label(Role::Button, "Reset")
        .click_accesskit();
    settle(&mut harness);
    assert_eq!(shortcut_keys(&harness).as_deref(), Some("\u{2325}Space"));
    assert!(
        harness
            .get_by_role_and_label(Role::Group, "Shortcut")
            .query_by_role_and_label(Role::Button, "Reset")
            .is_none()
    );
}

#[test]
fn a_refused_shortcut_says_so_and_one_whose_plugin_is_off_shows_nowhere() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let Some(mut harness) = speech_with_a_shortcut(app_data.path(), parent.path(), Platform::MacOs)
    else {
        return;
    };
    harness
        .state_mut()
        .app_mut()
        .shortcut_registered("probe", "paste", false);
    settle(&mut harness);
    assert!(
        shortcut_lines(&harness)
            .contains(&"These keys didn\u{2019}t register. Choose others.".to_owned())
    );

    assert!(
        harness
            .state_mut()
            .app_mut()
            .act_on_plugin("probe", PluginAction::SetEnabled(false))
    );
    settle(&mut harness);
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Shortcut")
            .is_none()
    );
    assert!(
        harness
            .state_mut()
            .app_mut()
            .act_on_plugin("probe", PluginAction::SetEnabled(true))
    );
    settle(&mut harness);
    settle(&mut harness);
    assert_eq!(shortcut_keys(&harness).as_deref(), Some("\u{2325}Space"));
}

/// With no download under way, Settings > Speech asks for no frame of its
/// own: a download's progress is the only change that comes without a
/// wake.
#[test]
fn the_models_table_asks_for_no_frames_while_nothing_downloads() {
    let app_data = tempfile::tempdir().unwrap();
    let (mut harness, _parent) =
        speech_settings(app_data.path(), FakeSystem::new(Platform::current()));

    harness.step();

    let delay = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map(|output| output.repaint_delay)
        .unwrap();
    // Other parts of the window may ask for a frame much later.
    assert!(delay >= std::time::Duration::from_secs(1), "{delay:?}");
}

/// Settings at the page of `shipped`, turned on. `None` when it isn't
/// built.
fn page_of(
    app_data: &std::path::Path,
    parent: &std::path::Path,
    shipped: plugins::Shipped,
    system: std::sync::Arc<FakeSystem>,
) -> Option<Ui> {
    create_workspace(app_data, &parent.join("Garden"));
    plugins::install_shipped(app_data, parent, &[shipped], true)?;
    let mut harness = harness_with(app_data, FakePicker::default(), system);
    settle(&mut harness);
    let page = format!("plugin-settings:{}", shipped.id);
    harness.state_mut().app_mut().open_settings_at(&page);
    settle(&mut harness);
    Some(harness)
}

const STEP: &str = "Download a speech model";

/// Without a model the page of Dictation and of Transcription starts with
/// the one step they need, and shows the download where you started it.
#[test]
fn a_speech_plugin_without_a_model_starts_with_its_download() {
    for (shipped, role, setting) in [
        (plugins::DICTATION, Role::RadioGroup, "Sound"),
        (plugins::TRANSCRIPTION, Role::RadioGroup, "Folder"),
    ] {
        let app_data = tempfile::tempdir().unwrap();
        let parent = tempfile::tempdir().unwrap();
        // It takes the connection and never answers.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let system = FakeSystem::new(Platform::current());
        *system.speech_endpoint.lock().unwrap() =
            format!("http://{}", listener.local_addr().unwrap());
        let Some(mut harness) = page_of(app_data.path(), parent.path(), shipped, system) else {
            return;
        };
        let step = harness.get_by_role_and_label(Role::Group, STEP);
        let below = harness.get_by_role_and_label(role, setting);
        assert!(step.rect().bottom() <= below.rect().top());
        let first = harness.state().app().first_speech_model().unwrap();
        let lines = labels_in(&harness, STEP);
        assert!(lines.contains(&first.name), "{lines:?}");
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("English · ") && line.ends_with("B")),
            "{lines:?}"
        );
        step.get_by_role_and_label(Role::Button, "Download").click();
        // The row spins while it downloads, so it never settles.
        harness.run_steps(4);
        assert!(
            labels_in(&harness, STEP)
                .iter()
                .any(|line| line.starts_with("Downloading 0% of "))
        );
        harness
            .get_by_role_and_label(Role::Group, STEP)
            .get_by_role_and_label(Role::Button, "Cancel")
            .click();
        harness.run_steps(2);
        drop(listener);
    }
}

#[test]
fn the_download_step_goes_once_a_model_is_here_and_search_leads_to_the_models() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    downloaded(app_data.path(), "whisper-small-Q8_0.gguf");
    let system = FakeSystem::new(Platform::current());
    let Some(mut harness) = page_of(app_data.path(), parent.path(), plugins::DICTATION, system)
    else {
        return;
    };
    assert!(!has_section(&harness, STEP));
    let models = |harness: &Ui| harness.get_by_role_and_label(Role::Group, "Models").rect();
    let window = harness.ctx.content_rect();
    assert!(models(&harness).top() > window.center().y);

    for query in ["Speech", "model", "Modèle"] {
        let app = harness.state_mut().app_mut();
        app.show_plugin_details(None);
        app.set_settings_query(query);
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, "Speech models")
            .click();
        settle(&mut harness);
        assert!(
            models(&harness).top() < window.center().y,
            "{query}: the page shows the models"
        );
    }
}
