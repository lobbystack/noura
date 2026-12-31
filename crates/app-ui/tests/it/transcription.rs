//! The Transcription plugin through AccessKit: the top of a
//! Transcription's note holds Start, then Stop with the timer and the live
//! Transcript while it records, and the project and the attendees; after a
//! recording it holds Summarize and the Summary's status. The settings page
//! holds the folder rule, the provider, the language, system audio, the
//! audio retention and the prompt.

use crate::support;

use std::{path::Path, sync::Arc};

use app_core::{App, Platform};
use egui::{Key, Modifiers, Rect, Theme, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use speech::{audio::Source, engine::SAMPLE_RATE};
use support::{
    FakePicker, FakeSystem, create_workspace, files, harness_with, plugins, press, press_with,
    scenes, settle, step_until, wait_until,
};

type Ui = Harness<'static, app_ui::NouraUi>;

const STANDUP: &str = "---\nid: transcription_01jbcdefghjkmnpqrstvwxyz0a\ntype: transcription\n\
                       start: 2026-11-16T09:00:00-05:00\nend: 2026-11-16T09:20:00-05:00\n\
                       attendees: []\ncreated: 2026-11-16T14:00:00Z\nupdated: 2026-11-16T14:20:00Z\n\
                       ---\nAgenda.\n\n## Summary\n\n- Ship on Friday.\n";
const TRANSCRIPT: &str = "---\nid: transcript_01jbcdefghjkmnpqrstvwxyz0b\ntype: transcript\n\
                          transcription: '[[Standup]]'\ncreated: 2026-11-16T14:00:00Z\n\
                          updated: 2026-11-16T14:20:00Z\n---\n**Me** · 00:00:02\nShip on Friday.\n";
const TASK: &str = "---\nid: task_01jbcdefghjkmnpqrstvwxyz0c\ntype: task\nstatus: todo\n\
                    priority: medium\nsource: '[[Standup]]'\ncreated: 2026-11-16T14:20:00Z\n\
                    updated: 2026-11-16T14:20:00Z\n---\n";
const EMPTY: &str = "---\nid: transcription_01jbcdefghjkmnpqrstvwxyz0d\ntype: transcription\n\
                     attendees: []\ncreated: 2026-11-16T14:00:00Z\nupdated: 2026-11-16T14:00:00Z\n\
                     ---\nAgenda.\n";

/// The recommended speech model, in the app data.
const MODEL: &str = "speech/models/parakeet-ultra-Q8_0.gguf";

struct Opened {
    harness: Ui,
    system: Arc<FakeSystem>,
    folder: std::path::PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with Standup, its Transcript and a task it led to, and
/// the Tasks, Dictation and Transcription plugins on. `None` when they aren't built.
fn opened() -> Option<Opened> {
    opened_in(|app_data, system| harness_with(app_data, FakePicker::default(), system))
}

/// [`opened`] in the window `window` makes for its app data.
fn opened_in(window: impl FnOnce(&Path, Arc<FakeSystem>) -> Ui) -> Option<Opened> {
    // Dictation holds the speech settings too, when it's on.
    let shipped = [plugins::TASKS, plugins::DICTATION, plugins::TRANSCRIPTION];
    opened_with(&shipped, window)
}

/// [`opened_in`] with the plugins `shipped` on.
fn opened_with(
    shipped: &[plugins::Shipped],
    window: impl FnOnce(&Path, Arc<FakeSystem>) -> Ui,
) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for (path, text) in [
        ("Meetings/Standup/Standup.md", STANDUP),
        ("Meetings/Standup/Transcript.md", TRANSCRIPT),
        ("Meetings/Retro/Retro.md", EMPTY),
        ("Tasks/Send the notes.md", TASK),
    ] {
        files::write(&folder, path, text);
    }
    // The recommended model, Parakeet Ultra, is on this computer.
    let model = app_data.path().join(MODEL);
    std::fs::create_dir_all(model.parent().unwrap()).unwrap();
    std::fs::write(model, b"GGUF").unwrap();
    plugins::install_shipped(app_data.path(), parent.path(), shipped, true)?;
    let system = FakeSystem::new(Platform::current());
    let mut harness = window(app_data.path(), system.clone());
    settle(&mut harness);
    Some(Opened {
        harness,
        system,
        folder,
        _folders: (app_data, parent),
    })
}

fn open(harness: &mut Ui, path: &str) {
    harness
        .state_mut()
        .app_mut()
        .open_file(path, app_core::OpenAs::Kept);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Group, "Properties")
            .is_some_and(|panel| {
                panel
                    .query_by_role_and_label(Role::Group, "Transcription")
                    .is_some()
            })
    });
}

/// Each node in the properties panel with a label, as `Role: label`, none
/// before the plugin drew it.
fn panel(harness: &Ui) -> Vec<String> {
    let mut found = Vec::new();
    // Its name in each language.
    let shown = ["Properties", "Propriétés", "Propiedades"]
        .into_iter()
        .find_map(|name| harness.query_by_role_and_label(Role::Group, name));
    let Some(panel) = shown else {
        return found;
    };
    for node in panel.query_all(egui_kittest::kittest::by()) {
        let access = node.accesskit_node();
        if let Some(label) = access.label().or(access.value()) {
            found.push(format!("{:?}: {label}", access.role()));
        }
    }
    found
}

fn has(found: &[String], expected: &str) -> bool {
    found.iter().any(|line| line == expected)
}

/// The tasks a meeting led to are in Tasks, not in its note.
#[test]
fn the_panel_shows_the_summary_and_the_project_picker() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Standup/Standup.md");
    wait_until(harness, |harness| {
        has(&panel(harness), "Label: Summary added")
    });
    let shown = panel(harness);
    for expected in [
        "Button: Summarize",
        "Button: Project",
        "TextInput: Attendees",
    ] {
        assert!(has(&shown, expected), "{expected}: {shown:?}");
    }
    assert!(!has(&shown, "Button: Start"), "{shown:?}");
    assert!(
        !shown.iter().any(|line| line.contains("Send the notes")),
        "{shown:?}"
    );
    let task = std::fs::read_to_string(opened.folder.join("Tasks/Send the notes.md")).unwrap();
    assert_eq!(task, TASK);
}

/// The note's text starts as far under its last row of details whether the
/// meeting has a Summary or not.
#[test]
fn the_text_keeps_its_distance_with_or_without_a_summary() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let mut gap = |path: &str, last: &str| {
        open(harness, path);
        let shown = format!("Button: {last}");
        wait_until(harness, |harness| has(&panel(harness), &shown));
        harness.run_steps(8);
        let last = harness.get_by_role_and_label(Role::Button, last).rect();
        let text = harness
            .get_by_role_and_label(Role::Document, "Note text")
            .rect();
        text.top() - last.bottom()
    };
    let without = gap("Meetings/Retro/Retro.md", "Project");
    let with = gap("Meetings/Standup/Standup.md", "Summarize");
    assert!((with - without).abs() < 0.5, "{with} {without}");
}

#[test]
fn start_records_and_shows_stop_and_the_timer() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Retro/Retro.md");
    wait_until(harness, |harness| has(&panel(harness), "Button: Start"));
    // A pointer click, which once reached the editor's toolbar under
    // the panel and made the note a checklist.
    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .get_by_role_and_label(Role::Button, "Start")
        .click();
    wait_until(harness, |harness| has(&panel(harness), "Button: Stop"));
    let shown = panel(harness);
    assert!(has(&shown, "Label: 00:00:00"), "{shown:?}");
    assert!(!has(&shown, "Button: Start"), "{shown:?}");
    let tab = harness
        .state()
        .app()
        .active_tab()
        .map(|tab| tab.id())
        .unwrap();
    assert_eq!(harness.state().app().note(tab).unwrap().text(), "Agenda.\n");

    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .get_by_role_and_label(Role::Button, "Stop")
        .click_accesskit();
    // Nothing was said, so the Transcription waits for another recording.
    wait_until(harness, |harness| has(&panel(harness), "Button: Start"));
}

#[test]
fn the_settings_page_holds_each_setting() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("plugin-settings:transcription");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Summary prompt")
            .is_some()
    });
    // The prompt waits behind its heading, and with no provider there's
    // none to choose.
    assert!(harness.query_by_label("Save prompt").is_none());
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, "Provider")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Summary prompt")
        .click_accesskit();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Save prompt")
            .is_some()
    });
    let mut labels = Vec::new();
    for node in harness.query_all(egui_kittest::kittest::by()) {
        let access = node.accesskit_node();
        if let Some(label) = access.label() {
            labels.push(format!("{:?}: {label}", access.role()));
        }
    }
    for expected in [
        "Folder",
        "Language",
        "System audio",
        "Keep audio",
        "Prompt",
        "Save prompt",
    ] {
        assert!(
            labels
                .iter()
                .any(|line| line.ends_with(&format!(": {expected}"))),
            "{expected}: {labels:?}"
        );
    }
    let system_audio = harness.get_by_role_and_label(Role::CheckBox, "System audio");
    assert_eq!(
        system_audio.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    harness.get_by_role_and_label(Role::MultilineTextInput, "Prompt");
    // Long choice lists render as a compact scrollable dropdown rather than radio buttons.
    assert!(
        harness
            .query_by_role_and_label(Role::RadioButton, "Bulgarian")
            .is_none()
    );
    harness
        .query_all_by_role_and_label(Role::ComboBox, "Language")
        .find(|node| node.accesskit_node().value().as_deref() == Some("Same as the speech model"))
        .expect("Transcription Language dropdown")
        .click();
    settle(harness);
    let item = harness.get_by_role_and_label(Role::MenuItem, "Bulgarian");
    assert!(
        item.rect().width() <= 290.0,
        "Language menu item should stay compact, got {:?}",
        item.rect()
    );
    harness.key_press(egui::Key::Escape);
    settle(harness);

    // Your own prompt lands in the workspace's settings, out of your
    // folders.
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Prompt")
        .focus();
    settle(harness);
    harness
        .query_all(egui_kittest::kittest::by())
        .find(|node| node.is_focused())
        .expect("the prompt has focus")
        .type_text(" Keep it short.");
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Save prompt")
        .click_accesskit();
    let settings = opened.folder.join(".noura/settings/transcription.yaml");
    wait_until(&mut opened.harness, |_| settings.exists());
    let saved = std::fs::read_to_string(&settings).unwrap();
    assert!(saved.contains("Keep it short."), "{saved}");
    assert!(
        !opened
            .folder
            .join("Meetings/Transcription settings.md")
            .exists()
    );
}

/// The labels of the file tree's rows.
fn rows(harness: &Ui) -> Vec<String> {
    harness
        .get_all_by_role(Role::TreeItem)
        .filter_map(|row| row.accesskit_node().label())
        .collect()
}

#[test]
fn clicking_the_transcript_in_the_tree_shows_it_in_the_editor() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Standup/Standup.md");
    // The Transcript sits in the Transcription's folder.
    for folder in ["Meetings", "Standup"] {
        harness
            .get_by_role_and_label(Role::TreeItem, folder)
            .click();
        harness.run_steps(4);
    }
    wait_until(harness, |harness| {
        rows(harness).iter().any(|row| row == "Transcript")
    });
    harness
        .get_by_role_and_label(Role::TreeItem, "Transcript")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::TextInput, "File name")
            .is_some_and(|name| name.accesskit_node().value().as_deref() == Some("Transcript"))
    });
    let text = harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .accesskit_node()
        .value()
        .unwrap_or_default();
    assert!(text.contains("Ship on Friday."), "{text}");
    assert!(!text.contains("Agenda."), "{text}");
    // The Transcription's panel goes with it.
    harness.run_steps(20);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Transcription")
            .is_none()
    );
    let tab = harness.state().app().active_tab().unwrap();
    assert!(tab.is_preview());
    assert_eq!(
        tab.file().map(|file| file.relative_path.as_str()),
        Some("Meetings/Standup/Transcript.md")
    );
}

/// Say `text` into the microphone for a second, then wait.
fn say(system: &FakeSystem, text: &str) {
    system.engine.texts.lock().push(text.to_owned());
    let second = SAMPLE_RATE as usize;
    let loud = (0..second).map(|n| (n as f32 * 0.05).sin() * 0.3);
    let samples: Vec<f32> = loud.chain(std::iter::repeat_n(0.0, 2 * second)).collect();
    for piece in samples.chunks(480) {
        system.audio.feed(Source::Microphone, piece);
    }
}

/// The live Transcript, when one shows.
fn live(harness: &Ui) -> Option<Rect> {
    harness
        .get_by_role_and_label(Role::Group, "Properties")
        .query_by_role_and_label(Role::Document, "Transcription")
        .map(|node| node.rect())
}

/// Start the recording of Retro and say `sentences`.
fn record(opened: &mut Opened, sentences: &[&str]) {
    let harness = &mut opened.harness;
    open(harness, "Meetings/Retro/Retro.md");
    wait_until(harness, |harness| has(&panel(harness), "Button: Start"));
    harness
        .get_by_role_and_label(Role::Button, "Start")
        .click_accesskit();
    wait_until(harness, |harness| has(&panel(harness), "Button: Stop"));
    for sentence in sentences {
        say(&opened.system, sentence);
        wait_until(harness, |harness| {
            panel(harness).iter().any(|line| line.contains(sentence))
        });
    }
}

const SENTENCES: [&str; 14] = [
    "Good morning, let's look back at the launch.",
    "The new landing page went live on Tuesday.",
    "Sign-ups doubled in the first two days.",
    "The import from other apps broke for large folders.",
    "We fixed it on Wednesday and wrote a test.",
    "Support answered every message within a day.",
    "The videos took longer than we planned.",
    "Next time we record them a week earlier.",
    "Grace offered to keep the list of questions.",
    "We should thank the people who tried the beta.",
    "The budget holds until the end of the month.",
    "Ada will compare the two hosting offers.",
    "The next release needs a shorter checklist.",
    "Let's meet again on Friday at ten.",
];

/// Say each of [`SENTENCES`] a few times, more than fits at any width.
fn talk_on(opened: &mut Opened) {
    for round in 1..=3 {
        for sentence in SENTENCES {
            say(&opened.system, &format!("{sentence} {round}"));
        }
    }
    wait_until(&mut opened.harness, |harness| {
        panel(harness).iter().any(|line| line.contains(LAST))
    });
}

/// What [`talk_on`] ends with.
const LAST: &str = "Let's meet again on Friday at ten. 3";

/// Move the keyboard with Tab until the widget with this role and name has
/// it.
fn tab_to(harness: &mut Ui, role: Role, name: &str) {
    for _ in 0..80 {
        press(harness, Key::Tab);
        if harness
            .query_all_by_role_and_label(role, name)
            .any(|node| node.is_focused())
        {
            return;
        }
    }
    panic!("Tab never reached {name}");
}

/// The note has its whole width, under the panel, whose parts keep to the
/// text's width.
fn is_above_the_text(harness: &Ui) {
    let panel = harness
        .get_by_role_and_label(Role::Group, "Properties")
        .rect();
    let text = harness
        .get_by_role_and_label(Role::Document, "Note text")
        .rect();
    assert!(panel.bottom() <= text.top() + 1.0, "{panel:?} {text:?}");
    assert!(text.x_range().contains(panel.left()), "{panel:?} {text:?}");
    assert!(text.x_range().contains(panel.right()), "{panel:?} {text:?}");
    // It leaves the text at least a third of the note.
    assert!(text.height() > panel.height() * 0.5, "{panel:?} {text:?}");
}

/// Before, while and after it records, in a wide and a narrow window, the
/// top of the note holds what the recording needs, which the keyboard
/// reaches.
#[test]
fn the_keyboard_reaches_every_control_in_each_state_at_two_widths() {
    for size in [[1200.0, 760.0], [560.0, 620.0]] {
        let Some(mut opened) = opened() else {
            return;
        };
        opened.harness.set_size(size.into());
        settle(&mut opened.harness);
        open(&mut opened.harness, "Meetings/Retro/Retro.md");
        is_above_the_text(&opened.harness);
        let harness = &mut opened.harness;
        for (role, name) in [
            (Role::Button, "Start"),
            (Role::Button, "Project"),
            (Role::TextInput, "Attendees"),
        ] {
            tab_to(harness, role, name);
        }

        record(&mut opened, &[]);
        talk_on(&mut opened);
        is_above_the_text(&opened.harness);
        let harness = &mut opened.harness;
        for (role, name) in [
            (Role::Button, "Stop"),
            (Role::Button, "Project"),
            (Role::TextInput, "Attendees"),
            (Role::Document, "Transcription"),
        ] {
            tab_to(harness, role, name);
        }
        tab_to(harness, Role::Button, "Stop");
        press(harness, Key::Enter);
        wait_until(harness, |harness| has(&panel(harness), "Button: Summarize"));
        is_above_the_text(harness);
        for (role, name) in [
            (Role::Button, "Project"),
            (Role::TextInput, "Attendees"),
            (Role::Button, "Summarize"),
        ] {
            tab_to(harness, role, name);
        }
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

        open(harness, "Meetings/Standup/Standup.md");
        wait_until(harness, |harness| has(&panel(harness), "Button: Summarize"));
        is_above_the_text(harness);
    }
}

/// A long live Transcript scrolls in its place and shows its end, so Stop
/// and the note's text stay on screen. The keyboard scrolls it back.
#[test]
fn a_long_live_transcript_scrolls_under_stop() {
    let Some(mut opened) = opened() else {
        return;
    };
    record(&mut opened, &SENTENCES[..2]);
    let short = live(&opened.harness).expect("the live Transcript shows");
    talk_on(&mut opened);
    let harness = &mut opened.harness;
    let line = |harness: &Ui, text: &str| {
        harness
            .query_all(egui_kittest::kittest::by())
            .find(|node| {
                let access = node.accesskit_node();
                access.role() == Role::Label
                    && access
                        .value()
                        .or(access.label())
                        .is_some_and(|said| said.contains(text))
            })
            .map(|node| node.rect())
    };
    let tall = live(harness).unwrap();
    assert!(tall.height() > short.height(), "{short:?} {tall:?}");
    assert!(tall.height() <= 241.0, "{tall:?}");
    let window = harness.ctx.viewport_rect();
    let stop = harness.get_by_role_and_label(Role::Button, "Stop").rect();
    assert!(window.contains_rect(stop), "{stop:?}");
    assert!(stop.bottom() <= tall.top(), "{stop:?} {tall:?}");
    let end = line(harness, LAST).expect("the end shows");
    // One speaker's turn is one text, which ends at the bottom.
    assert!(
        (end.bottom() - tall.bottom()).abs() < 1.0,
        "{end:?} {tall:?}"
    );
    assert!(end.top() < tall.top(), "{end:?} {tall:?}");
    let text = harness
        .get_by_role_and_label(Role::Document, "Note text")
        .rect();
    assert!(text.height() > 150.0, "{text:?}");

    tab_to(harness, Role::Document, "Transcription");
    press(harness, Key::Home);
    let start = line(harness, SENTENCES[0]).expect("the start shows");
    assert!((start.top() - tall.top()).abs() < 1.0, "{start:?} {tall:?}");
    // Reading back, it stays where you are when more is said.
    say(&opened.system, "One more thing.");
    let harness = &mut opened.harness;
    wait_until(harness, |harness| {
        panel(harness)
            .iter()
            .any(|line| line.contains("One more thing."))
    });
    let now = line(harness, SENTENCES[0]).unwrap();
    assert!((now.top() - start.top()).abs() < 1.0, "{now:?} {start:?}");
}

/// Turn the mouse wheel by `delta` over the live Transcript.
fn wheel(harness: &mut Ui, delta: f32) {
    let over = live(harness).unwrap().center();
    harness.event(egui::Event::PointerMoved(over));
    harness.step();
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(40);
}

/// In a narrow window, where the first words already fill the room, the
/// live Transcript follows the newest ones, stays where you scroll it, and
/// follows again once you scroll back to its end.
#[test]
fn a_live_transcript_follows_the_newest_words_unless_you_scroll_away() {
    let Some(mut opened) = opened() else {
        return;
    };
    opened.harness.set_size([600.0, 760.0].into());
    settle(&mut opened.harness);
    record(&mut opened, &[&SENTENCES.join(" ")]);
    // One speaker's turn is one text, which ends where the newest words do.
    let turn = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Group, "Properties")
            .query_all_by_role(Role::Label)
            .find(|node| {
                let node = node.accesskit_node();
                node.value()
                    .or(node.label())
                    .is_some_and(|said| said.contains(SENTENCES[0]))
            })
            .map(|node| node.rect())
            .unwrap()
    };
    let add = |opened: &mut Opened, words: &str| {
        say(&opened.system, words);
        wait_until(&mut opened.harness, |harness| {
            panel(harness).iter().any(|line| line.contains(words))
        });
        opened.harness.run_steps(4);
        (turn(&opened.harness), live(&opened.harness).unwrap())
    };
    let at_end = |(turn, room): (Rect, Rect)| (turn.bottom() - room.bottom()).abs() < 1.0;

    let first = add(&mut opened, "Who takes the notes next time?");
    assert!(first.0.height() > first.1.height(), "{first:?}");
    assert!(at_end(first), "{first:?}");

    wheel(&mut opened.harness, 60.0);
    let away = turn(&opened.harness);
    assert!(away.top() > first.0.top() + 20.0, "{away:?} {first:?}");
    let more = add(&mut opened, "Grace does, and Ada the time after that one.");
    assert!((more.0.top() - away.top()).abs() < 1.0, "{more:?} {away:?}");
    assert!(!at_end(more), "{more:?}");

    wheel(&mut opened.harness, -2000.0);
    let back = add(&mut opened, "Then we're done for today, thank you all.");
    assert!(at_end(back), "{back:?}");
}

/// You take notes while it records, and what you type stays when the panel
/// draws again.
#[test]
fn you_type_in_the_note_while_it_records() {
    let Some(mut opened) = opened() else {
        return;
    };
    record(&mut opened, &SENTENCES[..1]);
    let harness = &mut opened.harness;
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .focus();
    settle(harness);
    press_with(harness, Modifiers::COMMAND, Key::End);
    for (typed, said) in [("Ask ", SENTENCES[1]), ("Ada.", SENTENCES[2])] {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .type_text(typed);
        settle(harness);
        say(&opened.system, said);
        wait_until(harness, |harness| {
            panel(harness).iter().any(|line| line.contains(said))
        });
        assert!(
            harness
                .get_by_role_and_label(Role::MultilineTextInput, "Note text")
                .is_focused()
        );
    }
    let file = opened.folder.join("Meetings/Retro/Retro.md");
    wait_until(harness, |_| {
        std::fs::read_to_string(&file).unwrap().contains("Ask Ada.")
    });
    assert!(has(&panel(harness), "Button: Stop"));
}

/// The names you type in the attendees line reach the file when you press
/// Return.
#[test]
fn the_attendees_line_saves_on_return() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Retro/Retro.md");
    tab_to(harness, Role::TextInput, "Attendees");
    harness
        .get_by_role_and_label(Role::TextInput, "Attendees")
        .type_text("Ada, Grace");
    settle(harness);
    press(harness, Key::Enter);
    let file = opened.folder.join("Meetings/Retro/Retro.md");
    wait_until(harness, |_| {
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("attendees:\n- Ada\n- Grace\n")
    });
}

/// Without a speech model, one button leads to the plugin's own page in
/// Settings, where you download one, and Start takes its place once a model
/// is there.
#[test]
fn without_a_speech_model_a_button_leads_to_the_download_until_there_is_one() {
    let Some(mut opened) = opened() else {
        return;
    };
    let model = opened._folders.0.path().join(MODEL);
    std::fs::remove_file(&model).unwrap();
    let harness = &mut opened.harness;
    open(harness, "Meetings/Retro/Retro.md");
    let get = "Button: Download speech model";
    wait_until(harness, |harness| has(&panel(harness), get));
    assert!(!has(&panel(harness), "Button: Start"));
    is_above_the_text(harness);
    tab_to(harness, Role::Button, "Download speech model");
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness.state().app().settings().is_some()
    });
    assert_eq!(
        harness
            .state()
            .app()
            .settings()
            .unwrap()
            .plugin_details
            .as_deref(),
        Some("transcription")
    );
    harness.state_mut().app_mut().close_settings();
    settle(harness);

    std::fs::write(&model, b"GGUF").unwrap();
    // As the end of a download does, this has each speech plugin look again.
    let app = harness.state_mut().app_mut();
    app.set_speech_language(Some("en")).unwrap();
    wait_until(harness, |harness| has(&panel(harness), "Button: Start"));
    assert!(!has(&panel(harness), get));
}

/// The states of a Transcription in light and dark, wide and narrow.
/// `renders.rs` says how to run it.
#[test]
#[ignore = "draws PNGs into NOURA_RENDERS"]
fn a_transcription_renders_before_while_and_after_it_records() {
    use crate::renders::save;
    for theme in [Theme::Light, Theme::Dark] {
        for (width, size) in [("wide", [1280.0, 800.0]), ("narrow", [600.0, 760.0])] {
            let Some(mut opened) = opened_in(|app_data, system| {
                let app = App::launch_with(app_data, system);
                scenes::window(app, Platform::current(), theme, true, 0.25, ())
            }) else {
                return;
            };
            opened.harness.set_size(size.into());
            settle(&mut opened.harness);
            let name = |state: &str| format!("transcription-{width}-{state}");
            let harness = &mut opened.harness;
            let model = opened._folders.0.path().join(MODEL);
            std::fs::remove_file(&model).unwrap();
            open(harness, "Meetings/Retro/Retro.md");
            wait_until(harness, |harness| {
                has(&panel(harness), "Button: Download speech model")
            });
            harness.run_steps(20);
            save(harness, &name("0-no-model"), theme);
            std::fs::write(&model, b"GGUF").unwrap();
            let app = harness.state_mut().app_mut();
            app.set_speech_language(Some("en")).unwrap();
            wait_until(harness, |harness| has(&panel(harness), "Button: Start"));
            harness.run_steps(20);
            save(harness, &name("1-before"), theme);
            record(&mut opened, &[]);
            save(&mut opened.harness, &name("2-started"), theme);
            for sentence in &SENTENCES[..2] {
                say(&opened.system, sentence);
            }
            step_until(&mut opened.harness, |harness| {
                panel(harness)
                    .iter()
                    .any(|line| line.contains(SENTENCES[1]))
            });
            opened.harness.run_steps(20);
            save(&mut opened.harness, &name("3-live"), theme);
            talk_on(&mut opened);
            opened.harness.run_steps(20);
            save(&mut opened.harness, &name("4-long"), theme);
            let harness = &mut opened.harness;
            harness
                .get_by_role_and_label(Role::Button, "Stop")
                .click_accesskit();
            wait_until(harness, |harness| has(&panel(harness), "Button: Summarize"));
            harness.run_steps(20);
            save(harness, &name("5-stopped"), theme);
            open(harness, "Meetings/Standup/Standup.md");
            wait_until(harness, |harness| has(&panel(harness), "Button: Summarize"));
            harness.run_steps(20);
            save(harness, &name("6-summarized"), theme);
            let app = harness.state_mut().app_mut();
            app.set_language(app_core::LanguageChoice::Fr);
            wait_until(harness, |harness| has(&panel(harness), "Button: Résumer"));
            harness.run_steps(20);
            save(harness, &name("7-french"), theme);
        }
    }
}

/// The toolbar in an ordinary note, a project's and a meeting's, and over
/// the find bar. `renders.rs` says how to run it.
#[test]
#[ignore = "draws PNGs into NOURA_RENDERS"]
fn the_toolbar_renders_in_the_same_place_in_every_note() {
    use crate::renders::save;
    let shipped = [plugins::TASKS, plugins::PROJECTS, plugins::TRANSCRIPTION];
    for theme in [Theme::Light, Theme::Dark] {
        let Some(mut opened) = opened_with(&shipped, |app_data, system| {
            let app = App::launch_with(app_data, system);
            scenes::window(app, Platform::current(), theme, true, 0.25, ())
        }) else {
            return;
        };
        let project = "---\nid: project_01jbcdefghjkmnpqrstvwxyz0e\ntype: project\n\
                       status: active\ncreated: 2026-11-16T14:00:00Z\n\
                       updated: 2026-11-16T14:00:00Z\n---\nWhat we ship this spring.\n";
        files::write(&opened.folder, "Projects/Launch.md", project);
        files::write(
            &opened.folder,
            "Ideas.md",
            "A list of ideas for the spring.\n",
        );
        let harness = &mut opened.harness;
        harness.state_mut().app_mut().rescan();
        harness.set_size([1280.0, 800.0].into());
        settle(harness);
        for (path, name) in [
            ("Ideas.md", "toolbar-ordinary"),
            ("Projects/Launch.md", "toolbar-project"),
        ] {
            let app = harness.state_mut().app_mut();
            app.open_file(path, app_core::OpenAs::Kept);
            harness.run_steps(8);
            wait_until(harness, |harness| {
                !harness.state().app().is_plugin_work_pending()
                    && harness.query_by_role(Role::Toolbar).is_some()
            });
            harness.run_steps(20);
            save(harness, name, theme);
        }
        open(harness, "Meetings/Standup/Standup.md");
        wait_until(harness, |harness| has(&panel(harness), "Button: Summarize"));
        harness.run_steps(20);
        save(harness, "toolbar-meeting", theme);
        harness
            .get_by_role(Role::Toolbar)
            .get_by_role_and_label(Role::Button, "Find")
            .click();
        harness.run_steps(8);
        harness
            .get_by_role_and_label(Role::TextInput, "Find in note")
            .type_text("Friday");
        harness.run_steps(20);
        save(harness, "toolbar-meeting-find", theme);
    }
}

/// The words the panel shows for a meeting with a Summary: no project, no
/// attendees, the button and its status.
const WORDS: [(app_core::LanguageChoice, [&str; 4]); 3] = [
    (
        app_core::LanguageChoice::En,
        ["No project", "Attendees", "Summarize", "Summary added"],
    ),
    (
        app_core::LanguageChoice::Fr,
        ["Aucun projet", "Participants", "Résumer", "Résumé ajouté"],
    ),
    (
        app_core::LanguageChoice::Es,
        [
            "Sin proyecto",
            "Participantes",
            "Resumir",
            "Resumen agregado",
        ],
    ),
];

/// Where `words` start in `within`: the left edge of the first letter's
/// place, on the line the letters stand on.
fn starts(harness: &Ui, words: &str, within: Rect) -> egui::Pos2 {
    fn visit(shape: &egui::Shape, words: &str, within: Rect, found: &mut Vec<egui::Pos2>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, words, within, found);
                }
            }
            egui::Shape::Text(text) if text.galley.text().starts_with(words) => {
                let row = &text.galley.rows[0];
                let start = text.pos + row.pos.to_vec2() + row.glyphs[0].pos.to_vec2();
                if within.contains(start) {
                    found.push(start);
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        visit(&clipped.shape, words, within, &mut found);
    }
    found.dedup();
    assert_eq!(found.len(), 1, "{words}: {found:?}");
    found[0]
}

/// What a meeting shows over its text starts where the text does, and what
/// shares a row stands on one line, in each language.
#[test]
fn a_meetings_details_line_up_with_each_other_and_its_text() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Standup/Standup.md");
    for size in [[1200.0, 760.0], [760.0, 760.0]] {
        harness.set_size(size.into());
        for (language, [project, attendees, summarize, added]) in WORDS {
            harness.state_mut().app_mut().set_language(language);
            let button = format!("Button: {summarize}");
            wait_until(harness, |harness| has(&panel(harness), &button));
            harness.run_steps(8);
            let note = harness.ctx.viewport_rect();
            let note = note.with_min_x(harness.get_by_role(Role::Toolbar).rect().left());
            // The editor paints its own text, and says where each run of it is.
            let text = harness
                .get_by_role(Role::Document)
                .query_all_by_role(Role::TextRun)
                .next()
                .expect("the note has text")
                .rect()
                .min;
            let project = starts(harness, project, note);
            let attendees = starts(harness, attendees, note);
            let words = starts(harness, summarize, note);
            let added = starts(harness, added, note);
            let button = harness
                .get_by_role_and_label(Role::Button, summarize)
                .rect();
            let at = format!("{size:?} {language:?}");
            assert!(
                (project.x - text.x).abs() < 0.01,
                "{at}: {project:?} {text:?}"
            );
            assert!(
                (button.left() - text.x).abs() < 0.01,
                "{at}: {button:?} {text:?}"
            );
            assert!(
                (project.y - attendees.y).abs() < 0.01,
                "{at}: {project:?} {attendees:?}"
            );
            assert!(
                (words.y - added.y).abs() < 0.01,
                "{at}: {words:?} {added:?}"
            );
        }
    }
}

/// Names you type for one meeting never show or save in the next one that
/// takes its tab, though neither had any.
#[test]
fn attendees_never_go_to_the_meeting_that_takes_the_tab() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let show = |harness: &mut Ui, path: &str| {
        harness
            .state_mut()
            .app_mut()
            .open_file(path, app_core::OpenAs::Preview);
        settle(harness);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::TextInput, "Attendees")
                .is_some()
        });
    };
    let (own, other) = ("Meetings/Retro/Retro.md", "Meetings/Standup/Standup.md");
    show(harness, own);
    let field = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::TextInput, "Attendees")
            .value()
            .unwrap_or_default()
    };
    harness
        .get_by_role_and_label(Role::TextInput, "Attendees")
        .click();
    settle(harness);
    harness.event(egui::Event::Text("Ada".to_owned()));
    settle(harness);
    show(harness, other);
    assert_eq!(field(harness), "");
    harness
        .get_by_role_and_label(Role::TextInput, "Attendees")
        .click();
    settle(harness);
    press(harness, Key::Tab);
    let read = |path: &str| std::fs::read_to_string(opened.folder.join(path)).unwrap();
    assert_eq!(read(other), STANDUP);
    wait_until(harness, |_| read(own).contains("- Ada\n"));
}

/// Opening a note that is actively recording keeps following the live end
/// instead of jumping to the beginning, and preserves a scrolled position
/// across closing and reopening the note.
#[test]
fn opening_a_recording_note_follows_live_and_preserves_scroll_position() {
    let Some(mut opened) = opened() else {
        return;
    };
    opened.harness.set_size([600.0, 760.0].into());
    settle(&mut opened.harness);
    record(&mut opened, &[&SENTENCES.join(" ")]);
    talk_on(&mut opened);

    let turn = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Group, "Properties")
            .query_all_by_role(Role::Label)
            .find(|node| {
                let node = node.accesskit_node();
                node.value()
                    .or(node.label())
                    .is_some_and(|said| said.contains(SENTENCES[0]))
            })
            .map(|node| node.rect())
            .unwrap()
    };
    let at_end = |harness: &Ui| {
        let content = turn(harness);
        let room = live(harness).unwrap();
        assert!(content.height() > room.height(), "{content:?} {room:?}");
        (content.bottom() - room.bottom()).abs() < 1.0
    };
    assert!(at_end(&opened.harness));

    // Close the recording tab and reopen the note in a fresh tab while
    // recording continues: it must stay at the live end, NOT jump to the top.
    let active = opened.harness.state().app().active_tab().unwrap().id();
    opened.harness.state_mut().app_mut().close_tab(active);
    opened
        .harness
        .state_mut()
        .app_mut()
        .open_file("Meetings/Retro/Retro.md", app_core::OpenAs::Kept);
    settle(&mut opened.harness);
    wait_until(&mut opened.harness, |harness| live(harness).is_some());
    opened.harness.run_steps(4);
    assert!(
        at_end(&opened.harness),
        "reopening a recording note jumped away from the live end"
    );

    // Scroll away from the end, then close and reopen the note: it must
    // preserve the scrolled position instead of jumping back to the top.
    wheel(&mut opened.harness, 80.0);
    let scrolled_top = turn(&opened.harness).top();
    let room_top = live(&opened.harness).unwrap().top();
    assert!(
        scrolled_top < room_top - 5.0,
        "test should be scrolled mid-transcript, not at the very top: {scrolled_top} vs {room_top}"
    );
    assert!(!at_end(&opened.harness));

    let active = opened.harness.state().app().active_tab().unwrap().id();
    opened.harness.state_mut().app_mut().close_tab(active);
    opened
        .harness
        .state_mut()
        .app_mut()
        .open_file("Meetings/Retro/Retro.md", app_core::OpenAs::Kept);
    settle(&mut opened.harness);
    wait_until(&mut opened.harness, |harness| live(harness).is_some());
    opened.harness.run_steps(4);
    let reopened_top = turn(&opened.harness).top();
    assert!(
        (reopened_top - scrolled_top).abs() < 2.0,
        "reopening jumped transcript from {scrolled_top} to {reopened_top}"
    );
}
