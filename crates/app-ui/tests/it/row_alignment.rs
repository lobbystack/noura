//! Rows with text on one side and controls on the other, by where they
//! really draw: the text block's middle meets the controls' middle in
//! each of Settings' lists, and the speech models' column titles share
//! their columns' edges.

use std::sync::Arc;

use app_core::{Platform, i18n::Lang, settings_section};
use egui::{Rect, accesskit::Role};
use egui_kittest::{
    Node,
    kittest::{By, NodeT, Queryable},
};

use crate::support::{
    FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, settle, wait_until,
};

/// The rectangle around every line of text in `row`, but those in
/// `other`.
fn text_block(row: &Node<'_>, other: &[&str]) -> Rect {
    row.query_all(By::new().role(Role::Label))
        .filter(|node| {
            let node = node.accesskit_node();
            let value = node.value().unwrap_or_default();
            node.label().is_none() && !other.iter().any(|other| value.starts_with(other))
        })
        .map(|node| node.rect())
        .reduce(|block, line| block.union(line))
        .expect("the row has text")
}

fn assert_level(what: &str, text: Rect, middle: f32) {
    assert!(
        (text.center().y - middle).abs() <= 1.0,
        "{what}: the text's middle is {} and the row's is {middle}",
        text.center().y
    );
}

struct Speech {
    harness: Ui,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// Settings > Speech in `lang`, with one model on this computer, one
/// whose file is broken, and the grades for French when `french`.
fn speech(lang: Lang, french: bool, system: Arc<FakeSystem>) -> Speech {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let models = app_data.path().join("speech/models");
    std::fs::create_dir_all(&models).unwrap();
    std::fs::write(models.join("whisper-small-Q8_0.gguf"), b"GGUF").unwrap();
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    let app = harness.state_mut().app_mut();
    app.set_language(match lang {
        Lang::En => app_core::LanguageChoice::En,
        Lang::Fr => app_core::LanguageChoice::Fr,
        Lang::Es => app_core::LanguageChoice::Es,
    });
    if french {
        app.set_speech_language(Some("fr")).unwrap();
    }
    app.open_settings_at("speech");
    settle(&mut harness);
    Speech {
        harness,
        _folders: (app_data, parent),
    }
}

/// A model's rows, in every section.
fn model_rows(harness: &Ui) -> Vec<Node<'_>> {
    harness
        .query_all(By::new().role(Role::Group))
        // A section with one model holds one meter too.
        .filter(|row| {
            row.query_all(By::new().role(Role::Meter)).count() == 1
                && row.query_all(By::new().role(Role::Group)).count() == 0
        })
        .collect()
}

const GRADES: [&str; 6] = ["English", "French", "No ", "anglais", "français", "Sans "];

/// A row's text without its grades and its size, which stand in columns.
fn model_text(row: &Node<'_>) -> Rect {
    let columns = row
        .query_all(By::new().role(Role::Meter))
        .next()
        .unwrap()
        .rect()
        .left();
    row.query_all(By::new().role(Role::Label))
        .filter(|node| {
            let value = node.accesskit_node().value().unwrap_or_default();
            node.rect().left() < columns - 1.0
                && !GRADES
                    .iter()
                    .any(|grade| value.starts_with(grade) && node.rect().width() < 40.0)
        })
        .map(|node| node.rect())
        .reduce(|block, line| block.union(line))
        .unwrap()
}

#[test]
fn a_speech_model_s_text_sits_in_the_middle_of_its_row() {
    let speech = speech(Lang::En, false, FakeSystem::new(Platform::current()));
    let rows = model_rows(&speech.harness);
    assert!(rows.len() > 5, "{} rows", rows.len());
    for row in rows {
        let name = row.accesskit_node().label().unwrap();
        assert_level(&name, model_text(&row), row.rect().center().y);
    }
}

#[test]
fn a_downloading_model_s_text_and_bar_sit_in_the_middle_of_its_row() {
    // A server that takes the connection and never answers.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let system = FakeSystem::new(Platform::current());
    *system.speech_endpoint.lock().unwrap() = format!("http://{}", listener.local_addr().unwrap());
    let mut speech = speech(Lang::En, false, system);
    speech
        .harness
        .get_by_role_and_label(Role::Button, "Download Parakeet Ultra")
        .click_accesskit();
    speech.harness.run_steps(6);
    let row = speech
        .harness
        .get_by_role_and_label(Role::Group, "Parakeet Ultra");
    // The bar under the text takes its gap and its own height.
    let mut block = model_text(&row);
    block.max.y += 2.0 + 3.0;
    assert_level("downloading", block, row.rect().center().y);
    // Its spinner takes the room of the button it replaced.
    let columns = |row: &Node<'_>| {
        let meter = row.get_by_role(Role::Meter).rect();
        (model_text(row).left(), meter.left(), meter.right())
    };
    let still = speech
        .harness
        .get_by_role_and_label(Role::Group, "Whisper Small");
    assert_eq!(columns(&row), columns(&still));
    drop(listener);
}

#[test]
fn a_model_that_failed_to_download_keeps_its_problem_in_the_middle_of_its_row() {
    // Nothing answers at the test system's own address.
    let mut speech = speech(Lang::En, false, FakeSystem::new(Platform::current()));
    speech
        .harness
        .get_by_role_and_label(Role::Button, "Download Parakeet Ultra")
        .click_accesskit();
    let failed = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Group, "Parakeet Ultra")
            .query_by_role(Role::Alert)
            .is_some()
    };
    wait_until(&mut speech.harness, failed);
    let row = speech
        .harness
        .get_by_role_and_label(Role::Group, "Parakeet Ultra");
    let block = model_text(&row).union(row.get_by_role(Role::Alert).rect());
    assert_level("failed", block, row.rect().center().y);
}

#[test]
fn the_speech_column_titles_line_up_with_their_columns() {
    for (lang, french) in [
        (Lang::En, false),
        (Lang::En, true),
        (Lang::Fr, false),
        (Lang::Fr, true),
        (Lang::Es, true),
    ] {
        let speech = speech(lang, french, FakeSystem::new(Platform::current()));
        let harness = &speech.harness;
        let rows = model_rows(harness);
        let row = rows.first().expect("a model");
        let meter = row
            .query_all(By::new().role(Role::Meter))
            .next()
            .unwrap()
            .rect();
        let title = |text: &str| {
            harness
                .query_all_by_label(text)
                .map(|node| node.rect())
                .filter(|title| title.bottom() <= row.rect().top() + 1.0)
                .max_by(|a, b| a.top().total_cmp(&b.top()))
                .unwrap_or_else(|| panic!("no {text} title"))
        };
        let speed = title(lang.pick("Speed", "Vitesse", "Velocidad"));
        assert!(
            (speed.center().x - meter.center().x).abs() <= 1.0,
            "{lang:?}: {speed:?} is over {meter:?}"
        );
        let size = row
            .query_all(By::new().role(Role::Label))
            .map(|node| node.rect())
            .filter(|rect| rect.left() >= meter.right())
            .max_by(|a, b| a.right().total_cmp(&b.right()))
            .unwrap();
        let size_title = title(lang.pick("Size", "Taille", "Tamaño"));
        assert!(
            (size_title.right() - size.right()).abs() <= 1.0,
            "{lang:?}: {size_title:?} is over {size:?}"
        );
        let mut grades: Vec<Rect> = row
            .query_all(By::new().role(Role::Label))
            .map(|node| node.rect())
            .filter(|rect| (rect.width() - 30.0).abs() < 0.5 && rect.right() <= meter.left())
            .collect();
        grades.sort_by(|a, b| b.left().total_cmp(&a.left()));
        // Until you set a speech language, Noura's adds its column.
        let codes: &[&str] = match lang {
            Lang::Fr => &["EN", "FR"],
            _ if french => &["EN", "FR"],
            Lang::Es => &["EN", "ES"],
            Lang::En => &["EN"],
        };
        assert_eq!(grades.len(), codes.len(), "{lang:?}");
        let mut titles: Vec<Rect> = codes.iter().map(|code| title(code)).collect();
        titles.sort_by(|a, b| b.left().total_cmp(&a.left()));
        for (title, grade) in titles.iter().zip(&grades) {
            assert!(
                (title.center().x - grade.center().x).abs() <= 1.0,
                "{lang:?}: {title:?} is over {grade:?}"
            );
        }
        // No title runs into its neighbor.
        assert!(titles[0].right() < speed.left() && speed.right() < size_title.left());
    }
}

#[test]
fn a_plugin_page_s_switch_and_icon_meet_the_middle_of_its_title() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    let app = harness.state_mut().app_mut();
    app.open_settings_at(settings_section::PLUGINS);
    app.show_plugin_details(Some("calendar"));
    settle(&mut harness);
    let switch = harness
        .get_by_role_and_label(Role::Switch, "Calendar")
        .rect();
    // The page behind the dialog has no line on the switch's level.
    let block = ["Calendar", "Not installed on this computer"]
        .into_iter()
        .map(|line| {
            harness
                .query_all_by_label(line)
                .filter(|node| node.accesskit_node().role() == Role::Label)
                .map(|node| node.rect())
                .find(|line| (line.center().y - switch.center().y).abs() < 40.0)
                .unwrap()
        })
        .reduce(|block, line| block.union(line))
        .unwrap();
    assert_level("the plugin's title", block, switch.center().y);
}

#[test]
fn a_switch_meets_the_middle_of_its_text_when_a_problem_shows() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at(settings_section::GENERAL);
    settle(&mut harness);
    let switch = harness.get_by_role_and_label(Role::Switch, "Open at login");
    let group = harness.get_by_role_and_label(Role::Group, "Behavior");
    let text = text_block(&group, &["Behavior"]);
    assert_level("Open at login", text, switch.rect().center().y);
}

#[test]
fn a_member_s_and_a_device_s_text_meets_the_middle_of_its_buttons() {
    let rows = |harness: &Ui, texts: &[&str], buttons: &[&str]| {
        for text in texts {
            let lines: Vec<Rect> = text
                .split('|')
                .map(|line| harness.query_all_by_label(line).last().unwrap().rect())
                .collect();
            let block = lines.into_iter().reduce(|a, b| a.union(b)).unwrap();
            let button = buttons
                .iter()
                .flat_map(|button| harness.query_all_by_role_and_label(Role::Button, button))
                .map(|button| button.rect())
                .min_by(|a, b| {
                    let far = |rect: &Rect| (rect.center().y - block.center().y).abs();
                    far(a).total_cmp(&far(b))
                })
                .unwrap();
            assert_level(text, block, button.center().y);
        }
    };
    let app_data = tempfile::tempdir().unwrap();
    let members = crate::members::with_every_row(app_data.path());
    rows(
        &members,
        &[
            "Account 02020202, editor, 1 device",
            "Account 03030303, viewer, 1 device",
            "Account 02020202, can read",
            "Account 03030303",
            "Salaries.md seems to come from a restricted folder. Moving it shows it to 1 more person.",
            "2 files in Old wait for you. Confirming shows them to 3 more people.",
        ],
        &["Remove", "Remove access", "Move", "Confirm", "Can edit"],
    );
    let app_data = tempfile::tempdir().unwrap();
    let account = crate::account::with_devices(app_data.path());
    rows(&account, &["Device|Added by This computer"], &["Remove"]);
}
