//! Speech through the app (ADR 0006): a plugin's declared shortcut is
//! listed with the keys you gave it, a press reaches the plugin as
//! something you did so it may paste, a menu bar entry it adds shows and
//! a choice reaches it, a notification it shows comes back when you
//! choose it, what a kernel event opens shows in the window you used
//! last, a plugin without the capabilities gets nothing, and Settings
//! lists the catalog's models in sections, graded for English and your
//! language, searched, filtered and selected.

use crate::support;
use std::time::Instant;

use app_core::{
    Platform, PluginAction, ShortcutStatus, SpeechModelFilter, SpeechModelSection, SpeechModelsPage,
};
use support::{
    FakeSystem, Fixture,
    plugins::{self, folder_for, wait_until},
};

const SHORTCUTS: &str = "name = \"global-shortcuts\"\n\
     shortcuts = [{ id = \"paste\", title = \"Dictation\", keys = \"Alt+Space\" }]";

fn events(app: &app_core::App) -> Vec<String> {
    plugins::texts(app, "plugin:probe:events").unwrap_or_default()
}

/// Two shortcuts, so one can try to take the other's keys.
const TWO_SHORTCUTS: &str = "name = \"global-shortcuts\"\n\
     shortcuts = [{ id = \"paste\", title = \"Dictation\", keys = \"Alt+Space\" }, \
     { id = \"record\", title = \"Record\", keys = \"Alt+Shift+R\" }]";

fn status(app: &app_core::App, id: &str) -> ShortcutStatus {
    app.speech_shortcuts()
        .into_iter()
        .find(|shortcut| shortcut.id == id)
        .map(|shortcut| shortcut.status)
        .unwrap_or_else(|| panic!("no shortcut {id}"))
}

#[test]
fn new_keys_need_a_modifier_and_keys_nothing_else_uses() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let Some(probe) = folder_for(
        "probe_plugin",
        "probe",
        &["name = \"views\"", TWO_SHORTCUTS],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    let refused = |app: &mut app_core::App, keys: &str| {
        let error = app
            .set_shortcut_keys("probe", "paste", Some(keys))
            .unwrap_err();
        (error.code, error.message)
    };

    // Typing would press a key alone or with Shift.
    assert_eq!(refused(&mut app, "D").0, "invalid_keys");
    assert_eq!(refused(&mut app, "Shift+D").0, "invalid_keys");
    assert_eq!(
        refused(&mut app, "Alt+Shift+R"),
        (
            "keys_in_use".to_owned(),
            "Record already uses these keys.".to_owned()
        )
    );
    // ⌘N is Noura's New note, and ⌘1 its first tab.
    let (code, message) = refused(&mut app, "Cmd+N");
    assert_eq!(code, "keys_in_use");
    assert!(
        message.starts_with("Noura uses these keys for "),
        "{message}"
    );
    assert_eq!(refused(&mut app, "Cmd+1").0, "keys_in_use");
    assert_eq!(
        refused(&mut app, "\u{2318}Space"),
        (
            "keys_reserved".to_owned(),
            "macOS keeps these keys for itself.".to_owned()
        )
    );
    assert_eq!(app.global_shortcuts()[0].keys, "Alt+Space");

    // A function key alone, a bare modifier, and a modifier with any key go in.
    app.set_shortcut_keys("probe", "paste", Some("F13"))
        .unwrap();
    app.set_shortcut_keys("probe", "paste", Some("Alt"))
        .unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt");
    app.set_shortcut_keys("probe", "paste", Some("Option"))
        .unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt");
    app.set_shortcut_keys("probe", "paste", Some("\u{2325}"))
        .unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt");
    app.set_shortcut_keys("probe", "paste", Some("Ctrl+Alt+D"))
        .unwrap();
    let keys: Vec<String> = app
        .speech_shortcuts()
        .into_iter()
        .map(|shortcut| shortcut.keys)
        .collect();
    assert_eq!(keys, ["Ctrl+Alt+D", "Alt+Shift+R"]);
}

#[test]
fn recording_sets_the_shortcuts_aside_until_the_keys_go_in_or_settings_closes() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let Some(probe) = folder_for("probe_plugin", "probe", &["name = \"views\"", SHORTCUTS]) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    assert!(!app.global_shortcuts_paused());

    app.open_settings_at(app_core::settings_section::SPEECH);
    app.record_shortcut("probe", "paste");
    assert_eq!(
        app.recording_shortcut(),
        Some(("probe".to_owned(), "paste".to_owned()))
    );
    assert!(app.global_shortcuts_paused());
    // Keys Noura refuses keep the recording going.
    assert!(app.set_shortcut_keys("probe", "paste", Some("D")).is_err());
    assert!(app.global_shortcuts_paused());
    app.set_shortcut_keys("probe", "paste", Some("Ctrl+Alt+D"))
        .unwrap();
    assert_eq!(app.recording_shortcut(), None);
    assert!(!app.global_shortcuts_paused());

    app.record_shortcut("probe", "paste");
    app.select_settings_section(app_core::settings_section::GENERAL);
    assert!(!app.global_shortcuts_paused());
    app.select_settings_section(app_core::settings_section::SPEECH);
    app.record_shortcut("probe", "paste");
    app.close_settings();
    assert_eq!(app.recording_shortcut(), None);
    assert!(!app.global_shortcuts_paused());

    // A window that goes while it records lets the shortcuts back.
    let mut other = app.new_window().unwrap();
    other.open_settings_at(app_core::settings_section::SPEECH);
    other.record_shortcut("probe", "paste");
    assert!(app.global_shortcuts_paused());
    assert_eq!(app.recording_shortcut(), None);
    drop(other);
    assert!(!app.global_shortcuts_paused());
}

#[test]
fn settings_lists_a_shortcut_the_system_refused_and_none_of_a_plugin_that_is_off() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app_with(FakeSystem::on(Platform::MacOs));
    let Some(probe) = folder_for("probe_plugin", "probe", &["name = \"views\"", SHORTCUTS]) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    assert_eq!(status(&app, "paste"), ShortcutStatus::On);
    app.shortcut_registered("probe", "paste", false);
    assert_eq!(status(&app, "paste"), ShortcutStatus::Refused);
    app.shortcut_registered("probe", "paste", true);
    assert_eq!(status(&app, "paste"), ShortcutStatus::On);

    // Off in the workspace, its shortcut registers nothing and shows
    // nowhere. On again, it has the keys you gave it.
    app.set_shortcut_keys("probe", "paste", Some("Ctrl+Alt+D"))
        .unwrap();
    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    support::settle(&mut app);
    assert!(app.global_shortcuts().is_empty());
    assert_eq!(app.speech_shortcuts(), []);
    assert_eq!(
        app.set_shortcut_keys("probe", "paste", Some("Ctrl+Alt+E"))
            .unwrap_err()
            .code,
        "shortcut_not_found"
    );
    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(true)));
    support::settle(&mut app);
    let shortcuts = app.speech_shortcuts();
    assert_eq!(shortcuts.len(), 1, "{shortcuts:?}");
    assert_eq!(shortcuts[0].status, ShortcutStatus::On);
    assert_eq!(shortcuts[0].keys, "Ctrl+Alt+D");
    assert_eq!(shortcuts[0].plugin_name, "probe");
}

#[test]
fn a_shortcut_press_reaches_the_plugin_which_pastes_and_its_menu_shows() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let Some(probe) = folder_for(
        "probe_plugin",
        "probe",
        &[
            "name = \"views\"",
            SHORTCUTS,
            "name = \"paste\"",
            "name = \"menu-bar-items\"",
        ],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");

    let shortcuts = app.global_shortcuts();
    assert_eq!(shortcuts.len(), 1, "{shortcuts:?}");
    assert_eq!(
        (
            shortcuts[0].plugin.as_str(),
            shortcuts[0].id.as_str(),
            shortcuts[0].keys.as_str()
        ),
        ("probe", "paste", "Alt+Space")
    );
    app.set_shortcut_keys("probe", "paste", Some("Ctrl+Alt+D"))
        .unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Ctrl+Alt+D");
    assert_eq!(
        app.set_shortcut_keys("probe", "paste", Some("ctrl+d"))
            .unwrap_err()
            .code,
        "invalid_keys"
    );
    // Keys typed as macOS writes them save as the manifest writes them.
    app.set_shortcut_keys("probe", "paste", Some("\u{2303}\u{2325}D"))
        .unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Ctrl+Alt+D");
    app.set_shortcut_keys("probe", "paste", None).unwrap();
    assert_eq!(app.global_shortcuts()[0].keys, "Alt+Space");

    // The capability line shows the keys as this system writes them.
    let keys = if cfg!(target_os = "macos") {
        "\u{2325}Space"
    } else {
        "Alt+Space"
    };
    let row = app
        .plugins()
        .into_iter()
        .find(|row| row.id == "probe")
        .unwrap();
    let line = row
        .approved
        .iter()
        .find(|line| line.name == "global-shortcuts")
        .unwrap();
    assert!(
        line.description
            .ends_with(&format!(": Dictation ({keys}).")),
        "{}",
        line.description
    );

    app.press_shortcut("probe", "paste", true, Instant::now());
    app.press_shortcut("probe", "paste", false, Instant::now());
    wait_until(&mut app, "the press reaches the plugin", |app| {
        events(app)
            .iter()
            .any(|line| line.contains("ShortcutReleased"))
    });
    let seen = events(&app);
    assert!(seen.contains(&"kernel paste pasted".to_owned()), "{seen:?}");
    assert_eq!(*system.pasted.lock().unwrap(), ["paste pasted"]);

    // A paste outside something you did is refused.
    let refused = plugins::texts(&app, "plugin:probe:speech-paste").unwrap();
    assert_eq!(refused, ["error failed Noura pastes only when you act."]);

    // The menu bar entries show, and choosing one reaches the plugin.
    wait_until(&mut app, "the menu shows", |app| {
        !app.tray_menu().is_empty()
    });
    let menu = app.tray_menu();
    assert_eq!(menu[0].plugin, "probe");
    assert_eq!(menu[0].entries.len(), 2);
    app.choose_menu_item("probe", "item-0");
    wait_until(&mut app, "the choice reaches the plugin", |app| {
        events(app)
            .iter()
            .any(|line| line.contains("MenuItemChosen"))
    });

    // Turning the plugin off takes its shortcut and its menu away.
    assert!(app.act_on_plugin("probe", PluginAction::SetEnabled(false)));
    support::settle(&mut app);
    assert!(app.global_shortcuts().is_empty());
    assert!(app.tray_menu().is_empty());
}

#[test]
fn a_plugin_without_the_capabilities_hears_no_shortcut() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let Some(probe) = folder_for("probe_plugin", "probe", &["name = \"views\""]) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");

    assert!(app.global_shortcuts().is_empty());
    app.press_shortcut("probe", "paste", true, Instant::now());
    app.choose_menu_item("probe", "item-0");
    support::settle(&mut app);
    assert!(events(&app).iter().all(|line| !line.starts_with("kernel")));
    assert!(system.pasted.lock().unwrap().is_empty());
}

fn section(
    page: &SpeechModelsPage,
    section: SpeechModelSection,
) -> Option<&Vec<app_core::SpeechModelRow>> {
    page.sections
        .iter()
        .find(|(shown, _)| *shown == section)
        .map(|(_, rows)| rows)
}

#[test]
fn settings_sorts_the_catalog_into_sections_graded_for_english_and_your_language() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let all = SpeechModelFilter::default();

    let page = app.speech_models(&all);
    assert_eq!(page.languages, ["en"]);
    assert!(
        section(&page, SpeechModelSection::OnThisComputer)
            .unwrap()
            .is_empty()
    );
    let yours = section(&page, SpeechModelSection::ForYourLanguages).unwrap();
    assert!(yours[0].recommended, "the recommendation comes first");
    assert!(yours.iter().all(|row| row.grades[0].is_some()));
    assert!(
        yours
            .iter()
            .all(|row| row.license != "other" && !row.license.contains("-nc"))
    );
    assert!(section(&page, SpeechModelSection::Others).is_none());

    app.set_speech_language(Some("fr")).unwrap();
    assert_eq!(app.speech_language().as_deref(), Some("fr"));
    let page = app.speech_models(&all);
    assert_eq!(page.languages, ["en", "fr"]);
    let yours = section(&page, SpeechModelSection::ForYourLanguages).unwrap();
    let ultra = yours.iter().find(|row| row.id == "parakeet-ultra").unwrap();
    assert_eq!(ultra.grades, [Some("A"), Some("A")]);
    assert!(ultra.speed.is_some());
    // A model that doesn't hear French isn't for your languages.
    assert!(yours.iter().all(|row| row.grades[1].is_some()));
    assert!(yours.iter().all(|row| row.id != "parakeet-tdt-0.6b-v2"));

    // The choices live in the app data folder, not the workspace.
    assert!(fixture.app_data.path().join("speech/state.json").exists());
    assert!(!fixture.root.join("speech").exists());
}

#[test]
fn the_recommended_model_hears_nouras_language_and_the_computers() {
    use app_core::LanguageChoice;
    let recommended = |app: &app_core::App| {
        let page = app.speech_models(&SpeechModelFilter::default());
        let yours = section(&page, SpeechModelSection::ForYourLanguages).unwrap();
        assert!(yours[0].recommended);
        (yours[0].name.clone(), page.languages)
    };
    let open = |locale: &str| {
        let fixture = Fixture::new(&[]);
        let system = FakeSystem::new();
        *system.locale.lock().unwrap() = locale.to_owned();
        (fixture.app_with(system), fixture)
    };
    let english = "Parakeet Unified English 0.6B".to_owned();
    let ultra = "Parakeet Ultra".to_owned();
    let columns = |codes: &[&str]| codes.iter().map(|code| (*code).to_owned()).collect();

    let (mut app, _fixture) = open("en-US");
    assert_eq!(recommended(&app), (english.clone(), columns(&["en"])));
    for (choice, code) in [(LanguageChoice::Fr, "fr"), (LanguageChoice::Es, "es")] {
        let before = app.speech_version();
        app.set_language(choice);
        assert_eq!(recommended(&app), (ultra.clone(), columns(&["en", code])));
        assert_eq!(app.speech_languages()[0], code);
        assert_ne!(app.speech_version(), before, "Settings draws again");
    }
    // Nobody set a speech language, and nothing did it for them.
    assert_eq!(app.speech_language(), None);

    let (mut app, _fixture) = open("fr-CA");
    assert_eq!(recommended(&app), (ultra.clone(), columns(&["en", "fr"])));
    app.set_language(LanguageChoice::En);
    assert_eq!(recommended(&app), (ultra, columns(&["en", "fr"])));
    // The language you choose wins.
    app.set_speech_language(Some("en")).unwrap();
    assert_eq!(recommended(&app), (english, columns(&["en"])));
}

#[test]
fn search_and_the_filters_narrow_the_models_and_hide_empty_sections() {
    let fixture = Fixture::new(&[]);
    let app = fixture.app();

    let whisper = app.speech_models(&SpeechModelFilter {
        search: "WHISPER large".to_owned(),
        ..SpeechModelFilter::default()
    });
    assert!(section(&whisper, SpeechModelSection::OnThisComputer).is_none());
    let rows: Vec<&app_core::SpeechModelRow> =
        whisper.sections.iter().flat_map(|(_, rows)| rows).collect();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|row| row.name.contains("Whisper Large")));
    // A search reaches past the curated models.
    assert!(rows.iter().any(|row| row.id == "whisper-large-v2"));

    let french = app.speech_models(&SpeechModelFilter {
        search: "french".to_owned(),
        ..SpeechModelFilter::default()
    });
    assert!(
        french
            .sections
            .iter()
            .flat_map(|(_, rows)| rows)
            .any(|row| row.id == "parakeet-ultra")
    );

    let live = app.speech_models(&SpeechModelFilter {
        live_preview: true,
        ..SpeechModelFilter::default()
    });
    let rows: Vec<_> = live.sections.iter().flat_map(|(_, rows)| rows).collect();
    assert!(!rows.is_empty() && rows.iter().all(|row| row.streaming));

    let both = app.speech_models(&SpeechModelFilter {
        live_preview: true,
        translates: true,
        ..SpeechModelFilter::default()
    });
    assert!(both.sections.is_empty());
}

#[test]
fn a_downloaded_model_is_on_this_computer_and_selecting_it_reaches_the_plugins() {
    let fixture = Fixture::new(&[]);
    let models = fixture.app_data.path().join("speech/models");
    std::fs::create_dir_all(&models).unwrap();
    let catalog = speech::catalog::catalog();
    for id in ["parakeet-ultra", "whisper-small"] {
        let file = &catalog.model(id).unwrap().file.filename;
        std::fs::write(models.join(file), b"GGUF").unwrap();
    }
    let mut app = fixture.app();
    let all = SpeechModelFilter::default();

    let page = app.speech_models(&all);
    let here = section(&page, SpeechModelSection::OnThisComputer).unwrap();
    assert_eq!(here.len(), 2);
    assert_eq!(here[0].id, "parakeet-ultra");
    assert!(here[0].selected && !here[1].selected);
    assert!(
        section(&page, SpeechModelSection::ForYourLanguages)
            .unwrap()
            .iter()
            .all(|row| !row.downloaded)
    );

    app.select_speech_model("whisper-small").unwrap();
    let page = app.speech_models(&all);
    let here = section(&page, SpeechModelSection::OnThisComputer).unwrap();
    assert_eq!(here[0].id, "whisper-small");
    assert!(here[0].selected);
    assert_eq!(
        app.select_speech_model("whisper-medium").unwrap_err().code,
        "model_missing"
    );

    app.delete_speech_model("whisper-small").unwrap();
    let page = app.speech_models(&all);
    let here = section(&page, SpeechModelSection::OnThisComputer).unwrap();
    assert_eq!(here.len(), 1);
    assert!(here[0].selected, "the recommendation takes over");
}

#[test]
fn a_kernel_event_notifies_and_opens_in_the_window_you_used_last() {
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let Some(probe) = folder_for(
        "probe_plugin",
        "probe",
        &[
            "name = \"views\"",
            "name = \"global-shortcuts\"\n\
             shortcuts = [{ id = \"notify\", title = \"Notify\", keys = \"Alt+N\" }, \
             { id = \"open\", title = \"Open\", keys = \"Alt+O\" }]",
            "name = \"notifications\"",
        ],
    ) else {
        return;
    };
    plugins::install_and_enable(&mut app, probe.path(), "probe");
    let mut other = app.new_window().expect("a second window opens");
    support::settle(&mut other);

    // Outside something you did, nothing shows.
    assert_eq!(
        plugins::texts(&app, "plugin:probe:notify").unwrap(),
        ["error failed Noura shows notifications only when you act."]
    );
    assert!(system.notifier.shown().is_empty());

    app.press_shortcut("probe", "notify", true, Instant::now());
    wait_until(&mut app, "the notification shows", |_| {
        !system.notifier.shown().is_empty()
    });
    let shown = system.notifier.shown();
    assert_eq!(shown[0].key, "probe/hello");
    assert_eq!(shown[0].title, "Hello");
    assert_eq!(shown[0].actions, [("wave".to_owned(), "Wave".to_owned())]);
    system.notifier.choose("probe/hello", Some("wave"));
    wait_until(&mut app, "the choice reaches the plugin", |app| {
        events(app)
            .iter()
            .any(|line| line.contains("NotificationChosen"))
    });
    assert!(events(&app).contains(
        &"kernel KernelEvent::NotificationChosen(NotificationChoice { id: \"hello\", action: Some(\"wave\") })"
            .to_owned()
    ));

    // You used the second window last: the page opens there.
    other.window_used();
    let events_page = "plugin:probe:events";
    app.press_shortcut("probe", "open", true, Instant::now());
    wait_until(&mut other, "the page opens in the second window", |other| {
        other.current_page() == events_page
    });
    support::settle(&mut app);
    assert_ne!(app.current_page(), events_page);
    assert!(events(&app).contains(&"kernel open ok".to_owned()));
}

#[test]
fn the_first_model_is_the_recommended_one_until_a_model_is_here() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    app.set_speech_language(Some("fr")).unwrap();
    let page = app.speech_models(&SpeechModelFilter::default());
    let yours = section(&page, SpeechModelSection::ForYourLanguages).unwrap();
    let first = app.first_speech_model().unwrap();
    assert!(yours[0].recommended);
    assert_eq!(first.id, yours[0].id);
    assert_eq!(first.languages, ["fr"]);

    let models = fixture.app_data.path().join("speech/models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("whisper-small-Q8_0.gguf"), b"GGUF").unwrap();
    assert_eq!(app.first_speech_model(), None);
}
