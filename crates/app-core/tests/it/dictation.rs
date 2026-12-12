//! The Dictation plugin through the app, with the fake engine and fake
//! microphone (ADR 0006): a held shortcut records, the engine's text gets
//! the custom words this device keeps, moved there from the
//! `Settings/Dictation.md` of Noura 0.4, and goes into the focused
//! app, a tap keeps recording until the next press, an empty result
//! pastes nothing, and Copy Last Dictation copies the last dictation,
//! even after Noura starts again.

use crate::support;
use support::{
    FakeSystem, Fixture,
    plugins::{self, PluginFolder, wait_until},
};

const MANIFEST: &str = include_str!("../../../plugins/dictation/plugin.toml");

const SETTINGS: &[u8] = b"---\nid: dictation-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
    type: dictation-settings\nwords:\n- Noura\nactivation: hold-or-toggle\npaste: clipboard\n\
    created: 2026-11-16T10:00:00Z\nupdated: 2026-11-16T10:00:00Z\n---\n";

/// The Dictation plugin as its crate ships it, or `None` when it isn't
/// built.
fn dictation() -> Option<PluginFolder> {
    plugins::built("dictation_plugin")
        .map(|component| PluginFolder::new(MANIFEST, "dictation_plugin.wasm", &component))
}

/// Pretend Parakeet Ultra is downloaded, so a recording can start.
fn downloaded(fixture: &Fixture) {
    let catalog = speech::catalog::catalog();
    let model = catalog.model(speech::catalog::ONBOARDING_MODEL).unwrap();
    let path = fixture
        .app_data
        .path()
        .join("speech/models")
        .join(&model.file.filename);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"GGUF").unwrap();
}

/// The labels of Dictation's menu entries.
fn menu(app: &app_core::App) -> Vec<String> {
    app.tray_menu()
        .into_iter()
        .filter(|items| items.plugin == "dictation")
        .flat_map(|items| items.entries)
        .map(|entry| entry.label)
        .collect()
}

fn showing(app: &app_core::App, label: &str) -> bool {
    menu(app).iter().any(|shown| shown == label)
}

/// A second of speech, then a pause, at 16 kHz.
fn speak(system: &FakeSystem) {
    let mut samples: Vec<f32> = (0..16_000).map(|n| (n as f32 * 0.05).sin() * 0.3).collect();
    samples.extend(std::iter::repeat_n(0.0, 11_200));
    for piece in samples.chunks(480) {
        system.audio.feed(speech::audio::Source::Microphone, piece);
    }
}

/// The moment the first press counts from.
static START: std::sync::LazyLock<std::time::Instant> =
    std::sync::LazyLock::new(std::time::Instant::now);

/// The shortcut's keys go down, or up, `ms` after [`START`].
fn press(app: &mut app_core::App, pressed: bool, ms: u64) {
    let at = *START + std::time::Duration::from_millis(ms);
    app.press_shortcut("dictation", "dictation", pressed, at);
}

fn pasted(system: &FakeSystem) -> Vec<String> {
    system.pasted.lock().unwrap().clone()
}

#[test]
fn a_held_shortcut_pastes_what_you_said_with_your_custom_words() {
    let fixture = Fixture::new(&[("Settings/Dictation.md", SETTINGS)]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push("ask noora about it".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    // Opening the workspace moved the settings to this device.
    assert!(!fixture.exists("Settings/Dictation.md"));
    assert!(!fixture.exists("Settings"));
    let kept = std::fs::read_to_string(
        fixture
            .app_data
            .path()
            .join("plugin-settings/dictation.yaml"),
    )
    .unwrap();
    assert_eq!(
        kept,
        "activation: hold-or-toggle\npaste: clipboard\nwords:\n- Noura\n"
    );
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the menu shows", |app| {
        showing(app, "Copy Last Dictation")
    });
    assert_eq!(
        app.global_shortcuts()
            .iter()
            .map(|shortcut| (shortcut.plugin.as_str(), shortcut.id.as_str()))
            .collect::<Vec<_>>(),
        [("dictation", "dictation")]
    );

    press(&mut app, true, 0);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    speak(&system);
    press(&mut app, false, 2000);
    wait_until(&mut app, "the text is pasted", |_| {
        !pasted(&system).is_empty()
    });
    assert_eq!(pasted(&system), ["paste ask Noura about it"]);
    wait_until(&mut app, "the menu is back", |app| {
        showing(app, "Copy Last Dictation") && !showing(app, "Cancel Dictation")
    });

    // Copy Last Dictation copies it, after Noura starts again too.
    drop(app);
    let mut app = fixture.app_with(system.clone());
    wait_until(&mut app, "the menu shows again", |app| {
        showing(app, "Copy Last Dictation")
    });
    app.choose_menu_item("dictation", "copy-last");
    wait_until(&mut app, "the dictation is copied", |_| {
        pasted(&system).len() == 2
    });
    assert_eq!(pasted(&system)[1], "copy ask Noura about it");
}

#[test]
fn a_tap_records_until_the_next_press_and_an_empty_result_pastes_nothing() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push(" . ".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");

    press(&mut app, true, 0);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    // A tap, under the 300 ms hold threshold.
    press(&mut app, false, 100);
    speak(&system);
    support::settle(&mut app);
    assert!(showing(&app, "Cancel Dictation"), "still recording");

    press(&mut app, true, 5000);
    press(&mut app, false, 6000);
    wait_until(&mut app, "the recording ends", |app| {
        showing(app, "Copy Last Dictation") && !showing(app, "Cancel Dictation")
    });
    assert!(pasted(&system).is_empty(), "{:?}", pasted(&system));
    assert!(
        !fixture
            .app_data
            .path()
            .join("plugin-settings/dictation.yaml")
            .exists(),
        "only a change on the settings page writes the settings"
    );
}

/// Whether Dictation's entry `label` shows and can be chosen.
fn enabled(app: &app_core::App, label: &str) -> bool {
    app.tray_menu()
        .into_iter()
        .filter(|items| items.plugin == "dictation")
        .flat_map(|items| items.entries)
        .any(|entry| entry.label == label && entry.enabled)
}

/// Wait until `done`, handing plugins their events as the desktop does
/// while every window is covered: no window draws, so none polls.
fn wait_undrawn(app: &mut app_core::App, what: &str, done: impl Fn(&app_core::App) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        app.deliver_plugin_events();
        if done(app) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting until {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn dictation_pastes_while_you_type_in_another_app_and_no_window_draws() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push("into the other app".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the menu shows", |app| {
        showing(app, "Copy Last Dictation")
    });

    // A tap starts, a second tap stops, as with ⌥Space twice.
    press(&mut app, true, 0);
    press(&mut app, false, 100);
    wait_undrawn(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    speak(&system);
    press(&mut app, true, 5000);
    press(&mut app, false, 5100);
    wait_undrawn(&mut app, "the text is pasted", |_| {
        !pasted(&system).is_empty()
    });
    assert_eq!(pasted(&system), ["paste into the other app"]);
    wait_undrawn(&mut app, "the menu is back", |app| {
        enabled(app, "Copy Last Dictation") && !showing(app, "Cancel Dictation")
    });
}

#[test]
fn a_paste_that_fails_says_why_and_keeps_the_text_for_copy_last_dictation() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push("kept for later".into());
    system
        .paste_fails
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");

    press(&mut app, true, 0);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    speak(&system);
    press(&mut app, false, 2000);
    wait_until(&mut app, "Dictation is idle again", |app| {
        enabled(app, "Copy Last Dictation") && !showing(app, "Cancel Dictation")
    });
    let shown = system.notifier.shown();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].key, "dictation/finish-failed");
    assert_eq!(shown[0].title, "Dictation didn't paste");
    assert_eq!(shown[0].body, "Allow Noura in Accessibility.");

    system
        .paste_fails
        .store(false, std::sync::atomic::Ordering::SeqCst);
    app.choose_menu_item("dictation", "copy-last");
    wait_until(&mut app, "the dictation is copied", |_| {
        !pasted(&system).is_empty()
    });
    assert_eq!(pasted(&system), ["copy kept for later"]);
}

#[test]
fn the_menu_follows_the_models_with_no_other_event() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the model shows", |app| {
        showing(app, "Parakeet Ultra")
    });

    // Deleting the model redraws Dictation, so its menu drops it.
    app.delete_speech_model(speech::catalog::ONBOARDING_MODEL)
        .unwrap();
    wait_until(&mut app, "the model goes from the menu", |app| {
        !showing(app, "Parakeet Ultra")
    });
}
