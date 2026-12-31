//! The Dictation plugin through the app, with the fake engine and fake
//! microphone (ADR 0006): a held shortcut records, the engine's text gets
//! the custom words this device keeps, moved there from the
//! `Settings/Dictation.md` of Noura 0.4, and goes into the focused
//! app, a tap keeps recording until the next press, an empty result
//! pastes nothing, and Paste Last pastes the last dictation,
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
    wait_until(&mut app, "the menu shows", |app| showing(app, "Paste Last"));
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
        showing(app, "Paste Last") && !showing(app, "Cancel Dictation")
    });

    // Paste Last pastes it, after Noura starts again too.
    drop(app);
    let mut app = fixture.app_with(system.clone());
    wait_until(&mut app, "the menu shows again", |app| {
        showing(app, "Paste Last")
    });
    app.choose_menu_item("dictation", "paste-last");
    wait_until(&mut app, "the dictation is pasted again", |_| {
        pasted(&system).len() == 2
    });
    assert_eq!(pasted(&system)[1], "paste ask Noura about it");
}

#[test]
fn a_double_tap_records_until_the_next_press_and_an_empty_result_pastes_nothing() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push(" . ".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");

    // A single short tap cancels quietly without recording.
    press(&mut app, true, 0);
    press(&mut app, false, 100);
    support::settle(&mut app);
    assert!(!showing(&app, "Cancel Dictation"), "single tap cancels");

    // A double-tap within 350 ms locks hands-free until the next press.
    press(&mut app, true, 240);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    press(&mut app, false, 320);
    speak(&system);
    support::settle(&mut app);
    assert!(showing(&app, "Cancel Dictation"), "still recording");

    press(&mut app, true, 5000);
    press(&mut app, false, 6000);
    wait_until(&mut app, "the recording ends", |app| {
        showing(app, "Paste Last") && !showing(app, "Cancel Dictation")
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
    wait_until(&mut app, "the menu shows", |app| showing(app, "Paste Last"));

    // A double-tap starts hands-free, and the next tap stops.
    press(&mut app, true, 0);
    press(&mut app, false, 100);
    press(&mut app, true, 240);
    press(&mut app, false, 320);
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
        enabled(app, "Paste Last") && !showing(app, "Cancel Dictation")
    });
}

#[test]
fn a_paste_that_fails_says_why_and_keeps_the_text_for_paste_last() {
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
        enabled(app, "Paste Last") && !showing(app, "Cancel Dictation")
    });
    let shown = system.notifier.shown();
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].key, "dictation/finish-failed");
    assert_eq!(shown[0].title, "Dictation didn't paste");
    assert_eq!(shown[0].body, "Allow Noura in Accessibility.");

    system
        .paste_fails
        .store(false, std::sync::atomic::Ordering::SeqCst);
    app.choose_menu_item("dictation", "paste-last");
    wait_until(&mut app, "the dictation is pasted", |_| {
        !pasted(&system).is_empty()
    });
    assert_eq!(pasted(&system), ["paste kept for later"]);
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

#[test]
fn a_dictation_that_fails_partway_says_why_in_nouras_language() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    *system.real_engine.lock().unwrap() = Some(std::sync::Arc::new(speech::engine::FakeEngine {
        failing: true,
        ..speech::engine::FakeEngine::default()
    }));
    let mut app = fixture.app_with(system.clone());
    app.set_language(app_core::LanguageChoice::Fr);
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");

    press(&mut app, true, 0);
    wait_until(&mut app, "the recording starts", |_| {
        system.signals.sight().is_some()
    });
    speak(&system);
    press(&mut app, false, 2000);
    wait_until(&mut app, "a notification says why", |_| {
        !system.notifier.shown().is_empty()
    });
    assert_eq!(
        system.notifier.shown()[0].body,
        "Noura n'a pas pu transcrire cet audio. Essayez un autre modèle dans les réglages."
    );
}

/// The indicator and sounds of a dictation, from the key to the paste, and
/// after you change them on Dictation's page in Settings.
#[test]
fn a_dictation_shows_and_sounds_as_you_chose_in_settings() {
    use app_core::{DictationSound, Field, InputValue, PluginEvent, PluginPlace, SoundVoice};
    use speech::signals::{Phase, Position, Sound};
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push("hello".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the menu shows", |app| showing(app, "Paste Last"));
    assert_eq!(app.dictation_sound(), DictationSound::Glass);
    press(&mut app, true, 0);
    press(&mut app, false, 100);
    press(&mut app, true, 240);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    let sight = system.signals.sight().expect("the indicator shows");
    assert_eq!(sight.position, Position::Top);
    assert_eq!(sight.phase, Phase::Starting, "no sound arrived yet");
    // A double-tap goes on with the keys up.
    press(&mut app, false, 320);
    wait_until(&mut app, "the time shows", |_| {
        system
            .signals
            .sight()
            .is_some_and(|sight| sight.hands_free.is_some())
    });
    speak(&system);
    assert!(matches!(
        system.signals.sight().unwrap().phase,
        Phase::Listening { .. }
    ));
    assert_eq!(
        system.signals.played_voices().last().copied(),
        Some((SoundVoice::Glass, Sound::Start))
    );
    let sounds_before_stop = system.signals.played_voices().len();
    press(&mut app, true, 5_000);
    wait_until(&mut app, "the text is pasted", |_| {
        !pasted(&system).is_empty()
    });
    wait_until(&mut app, "the indicator leaves", |_| {
        system.signals.sight().is_none()
    });
    wait_until(&mut app, "the stop sound plays", |_| {
        let voices = system.signals.played_voices();
        voices.len() == sounds_before_stop + 1
            && voices.last().copied() == Some((SoundVoice::Glass, Sound::Stop))
    });

    // A choice in Settings applies at once, previews itself, and stays on
    // this device.
    let settings = PluginPlace::Settings("plugin-settings:dictation".to_owned());
    let change = |app: &mut app_core::App, node: &str, value: InputValue| {
        app.send_plugin_event(
            &settings,
            &PluginEvent::Changed(Field {
                node: node.to_owned(),
                value,
            }),
        );
        support::settle(app);
    };
    change(
        &mut app,
        "indicator",
        InputValue::Choice(Some("bottom".to_owned())),
    );
    wait_until(&mut app, "a preview shows", |_| {
        system
            .signals
            .shown()
            .last()
            .is_some_and(|sight| sight.preview && sight.position == Position::Bottom)
    });
    app.set_dictation_sound(DictationSound::Felt).unwrap();
    assert_eq!(
        system.signals.played_voices().last().copied(),
        Some((SoundVoice::Felt, Sound::Start)),
        "picking Felt previews its start sound"
    );
    let before_off = system.signals.played_voices().len();
    app.set_dictation_sound(DictationSound::Off).unwrap();
    assert_eq!(
        system.signals.played_voices().len(),
        before_off,
        "picking Off plays nothing"
    );
    let kept = std::fs::read_to_string(
        fixture
            .app_data
            .path()
            .join("plugin-settings/dictation.yaml"),
    )
    .unwrap();
    assert!(kept.contains("indicator: bottom"));
    let speech_state =
        std::fs::read_to_string(fixture.app_data.path().join("speech/state.json")).unwrap();
    assert!(
        speech_state.contains("\"sound\": \"off\""),
        "{speech_state}"
    );
    assert!(!fixture.exists("speech"));

    press(&mut app, true, 20_000);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    speak(&system);
    let sight = system.signals.sight().unwrap();
    assert!(!sight.preview, "a recording takes the preview's place");
    assert_eq!(sight.position, Position::Bottom);
    assert_eq!(
        system.signals.played_voices().len(),
        before_off,
        "sounds are off"
    );
    // Quitting Noura while it shows leaves nothing behind. A recording
    // that goes on has no end of its own, so only quitting ends it.
    let phase = system.signals.sight().unwrap().phase;
    assert!(
        matches!(phase, Phase::Starting | Phase::Listening { .. }),
        "{phase:?}"
    );
    drop(app);
    system.signals.wait_until_gone();
}

#[test]
fn chord_cancellation_stops_an_in_progress_hold_without_pasting() {
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    system.engine.texts.lock().push("should not paste".into());
    let mut app = fixture.app_with(system.clone());
    let Some(folder) = dictation() else {
        return;
    };
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the menu shows", |app| showing(app, "Paste Last"));

    press(&mut app, true, 0);
    wait_until(&mut app, "the recording starts", |app| {
        showing(app, "Cancel Dictation")
    });
    app.cancel_shortcut("dictation", "dictation");
    wait_until(&mut app, "chord cancel ends the recording", |app| {
        showing(app, "Paste Last") && !showing(app, "Cancel Dictation")
    });
    press(&mut app, false, 120);
    support::settle(&mut app);
    assert!(pasted(&system).is_empty(), "{:?}", pasted(&system));
}

#[test]
fn legacy_dictation_sounds_off_migrates_to_speech_state() {
    use app_core::DictationSound;
    let fixture = Fixture::new(&[]);
    let legacy_path = fixture
        .app_data
        .path()
        .join("plugin-settings/dictation.yaml");
    std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
    std::fs::write(&legacy_path, "activation: toggle\nsounds: false\n").unwrap();

    let mut app = fixture.app();
    assert_eq!(app.dictation_sound(), DictationSound::Off);

    // Switching to Hum persists in speech/state.json and stays on restart.
    app.set_dictation_sound(DictationSound::Hum).unwrap();
    drop(app);
    let app = fixture.app();
    assert_eq!(app.dictation_sound(), DictationSound::Hum);
}

/// A plugin previews only in answer to you on its own page in Settings.
#[test]
fn a_plugin_previews_from_its_settings_page_only() {
    use app_core::{PluginEvent, PluginPlace};
    let Some(folder) = plugins::folder_for(
        "probe_plugin",
        "probe",
        &[
            "name = \"views\"",
            "name = \"speech\"",
            "name = \"settings\"",
            "name = \"global-shortcuts\"\n\
             shortcuts = [{ id = \"preview\", title = \"Preview\", keys = \"Ctrl+Alt+P\" }]",
        ],
    ) else {
        return;
    };
    let fixture = Fixture::new(&[]);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    plugins::install_and_enable(&mut app, folder.path(), "probe");
    let heard = |app: &app_core::App| {
        plugins::texts(app, "plugin:probe:events").expect("the events page draws")
    };
    let press = PluginEvent::Pressed("signals:preview".to_owned());
    // A page of its own is no place to preview from, and neither is a
    // shortcut.
    app.send_plugin_event(&PluginPlace::Page("plugin:probe:hello".to_owned()), &press);
    app.press_shortcut("probe", "preview", true, std::time::Instant::now());
    support::settle(&mut app);
    wait_until(&mut app, "both are refused", |app| {
        heard(app)
            .iter()
            .filter(|line| line.contains("signals error failed Noura previews only"))
            .count()
            == 2
    });
    assert!(system.signals.sight().is_none());
    assert!(system.signals.played().is_empty());

    app.send_plugin_event(
        &PluginPlace::Settings("plugin-settings:probe".to_owned()),
        &press,
    );
    support::settle(&mut app);
    wait_until(&mut app, "the preview goes through", |app| {
        heard(app).iter().any(|line| line == "settings signals ok")
    });
    assert!(system.signals.shown().last().expect("it shows").preview);
}

/// How long the microphone waits after the key goes down, with a model in
/// memory and a microphone that opens at once: Noura's own share of the
/// wait. Run it with `--ignored --nocapture` to read the numbers.
#[test]
#[ignore = "a measurement, not a check"]
fn the_time_from_the_key_to_the_microphone() {
    use std::time::{Duration, Instant};
    let fixture = Fixture::new(&[]);
    downloaded(&fixture);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let folder = dictation().expect("the plugins are built");
    plugins::install_and_enable(&mut app, folder.path(), "dictation");
    wait_until(&mut app, "the menu shows", |app| showing(app, "Paste Last"));
    let mut took = Vec::new();
    for _ in 0..60 {
        let watching = system.audio.clone();
        let watch = std::thread::spawn(move || {
            while watching.open_count() == 0 {
                std::hint::spin_loop();
            }
            Instant::now()
        });
        // Presses closer than 30 ms count as one.
        std::thread::sleep(Duration::from_millis(40));
        let pressed = Instant::now();
        app.press_shortcut("dictation", "dictation", true, pressed);
        while !watch.is_finished() {
            app.poll();
            std::thread::sleep(Duration::from_micros(200));
        }
        took.push(watch.join().unwrap().duration_since(pressed));
        wait_until(&mut app, "the recording shows", |app| {
            showing(app, "Cancel Dictation")
        });
        app.choose_menu_item("dictation", "cancel");
        wait_until(&mut app, "the recording ends", |app| {
            !showing(app, "Cancel Dictation")
        });
    }
    // The first press also loads the model.
    let first = took.remove(0);
    took.sort();
    println!(
        "first {first:?}, then median {:?}, 90% within {:?}, worst {:?}",
        took[took.len() / 2],
        took[took.len() * 9 / 10],
        took.last().unwrap()
    );
}
