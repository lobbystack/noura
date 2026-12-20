//! The Transcription plugin through AccessKit: the panel beside a
//! Transcription holds Start, then Stop with the timer while it records,
//! and the project picker; after a recording it holds Summarize, the
//! Summary's status, the tasks whose source is the Transcription and the
//! suggested project. The settings page holds the folder rule, the
//! provider, the language, system audio, the audio retention and the
//! prompt.

use crate::support;

use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, create_workspace, files, harness, plugins, settle, wait_until};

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

struct Opened {
    harness: Ui,
    folder: std::path::PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with Standup, its Transcript and a task it created, and
/// the Tasks and Transcription plugins on. `None` when they aren't built.
fn opened() -> Option<Opened> {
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
    let models = app_data.path().join("speech/models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("parakeet-ultra-Q8_0.gguf"), b"GGUF").unwrap();
    let shipped = [plugins::TASKS, plugins::TRANSCRIPTION];
    plugins::install_shipped(app_data.path(), parent.path(), &shipped, true)?;
    let mut harness = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    Some(Opened {
        harness,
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

/// Each node in the properties panel with a label, as `Role: label`.
fn panel(harness: &Ui) -> Vec<String> {
    let mut found = Vec::new();
    for node in harness
        .get_by_role_and_label(Role::Group, "Properties")
        .query_all(egui_kittest::kittest::by())
    {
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

#[test]
fn the_panel_shows_the_summary_the_tasks_and_the_project_picker() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    open(harness, "Meetings/Standup/Standup.md");
    wait_until(harness, |harness| {
        has(&panel(harness), "ListBoxOption: Send the notes")
    });
    let shown = panel(harness);
    for expected in [
        "Button: Summarize",
        "Label: Summary added",
        "ListBoxOption: Send the notes",
        "Label: Summary",
        "Label: Tasks",
    ] {
        assert!(has(&shown, expected), "{expected}: {shown:?}");
    }
    assert!(
        shown
            .iter()
            .any(|line| line.ends_with(": Project") && !line.starts_with("Label")),
        "{shown:?}"
    );
    assert!(!has(&shown, "Button: Start"), "{shown:?}");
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
        "Provider",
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
    harness.get_by_role_and_label(Role::CheckBox, "System audio");
    harness.get_by_role_and_label(Role::MultilineTextInput, "Prompt");
    // Long choice lists render as a compact scrollable dropdown rather than radio buttons.
    assert!(
        harness
            .query_by_role_and_label(Role::RadioButton, "Bulgarian")
            .is_none()
    );
    harness
        .query_all_by_role_and_label(Role::ComboBox, "Language")
        .find(|node| node.accesskit_node().value().as_deref() == Some("Same as Speech"))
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
