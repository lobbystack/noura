//! Waiting for you's Rule of Two sheets through egui_kittest: the scopes
//! offered, Always only for an Orb's file, and the sheet's full outgoing
//! text with its highlights, source and taint lines in light and dark.

use crate::support::{
    FakePicker, FakeSystem, create_workspace, harness_with, kit::Ui, settle, wait_until,
};
use app_core::{
    AiToolDetail, AiToolPrompt, Platform, PluginAvatar, PluginColor, approvals::TextSpan,
};
use egui::{Event, Key, Modifiers, PointerButton, Theme, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};

const QUERY: &str = "The safe's code is CANARY-7Q2X-SAFE-CODE";
const CANARY: &str = "CANARY-7Q2X-SAFE-CODE";
const SOURCE: &str = "Sends text from Notes/Secret.md to Exa.";
const TAINT: &str = "After reading Notes/Inbox.md, last edited by Account b2b2b2b2.";

fn new_harness() -> (Ui, (tempfile::TempDir, tempfile::TempDir)) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    (harness, (app_data, parent))
}

fn search_prompt(always: Option<&str>) -> AiToolPrompt {
    let canary_start = QUERY.find(CANARY).unwrap();
    let marks = vec![TextSpan {
        start: canary_start,
        end: canary_start + CANARY.len(),
        text: CANARY.to_owned(),
    }];
    AiToolPrompt::sample(
        (
            "Meetings",
            PluginAvatar {
                text: Some("M".to_owned()),
                color: Some(PluginColor::Green),
            },
        ),
        "Tidy my inbox note.",
        &format!("Search the web for \"{QUERY}\""),
        vec![
            AiToolDetail::MarkedText {
                text: QUERY.to_owned(),
                marks: marks.clone(),
            },
            AiToolDetail::MarkedField {
                label: "Sends".to_owned(),
                value: CANARY.to_owned(),
                marks: vec![TextSpan {
                    start: 0,
                    end: CANARY.len(),
                    text: CANARY.to_owned(),
                }],
            },
            AiToolDetail::Sentence(SOURCE.to_owned()),
            AiToolDetail::Sentence(TAINT.to_owned()),
        ],
        always,
    )
}

fn title() -> String {
    format!("Search the web for \"{QUERY}\"")
}

fn menu(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new().role(Role::MenuItem))
        .filter_map(|item| item.accesskit_node().label())
        .collect()
}

/// The labels shown under the dialog, as the sheet draws them.
fn shown(node: &egui_kittest::Node<'_>) -> Vec<String> {
    node.query_all(By::new().role(Role::Label))
        .filter_map(|label| label.accesskit_node().value())
        .collect()
}

fn wait_for_sheet(harness: &mut Ui, expected: &str) {
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, expected)
            .is_some()
    });
}

/// Every Rule of Two sheet offers Once, This run, 1 hour and Today, and an
/// Orb's sheet adds Always for its site; a plain chat's has no Always.
#[test]
fn rule_of_two_scopes() {
    let (mut harness, _folders) = new_harness();
    harness
        .state_mut()
        .app_mut()
        .show_ai_prompt(search_prompt(Some("exa.ai")));
    settle(&mut harness);
    let expected = title();
    wait_for_sheet(&mut harness, &expected);
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, &expected);
    let buttons: Vec<String> = dialog
        .query_all(By::new().role(Role::Button))
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(buttons, ["Deny", "Allow", "More ways to allow"]);
    dialog
        .get_by_role_and_label(Role::Button, "More ways to allow")
        .click();
    settle(&mut harness);
    assert_eq!(
        menu(&harness),
        [
            "Allow for this run",
            "Allow for 1 hour",
            "Allow today",
            "Always allow exa.ai",
        ]
    );
    // Allow once is the main Allow button; the menu holds the rest.
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // A plain chat has no Orb file, so no Always.
    let (mut harness, _folders) = new_harness();
    harness
        .state_mut()
        .app_mut()
        .show_ai_prompt(search_prompt(None));
    settle(&mut harness);
    let expected = title();
    wait_for_sheet(&mut harness, &expected);
    harness
        .get_by_role_and_label(Role::AlertDialog, &expected)
        .get_by_role_and_label(Role::Button, "More ways to allow")
        .click();
    settle(&mut harness);
    assert_eq!(
        menu(&harness),
        ["Allow for this run", "Allow for 1 hour", "Allow today"]
    );
}

/// The sheet shows the exact outgoing text in full, the line naming the
/// private source and the line naming the untrusted source and member, in
/// light and dark.
#[test]
fn rule_of_two_sheet() {
    for theme in [Theme::Light, Theme::Dark] {
        let (mut harness, _folders) = new_harness();
        harness.ctx.set_theme(theme);
        harness.input_mut().system_theme = Some(theme);
        harness
            .state_mut()
            .app_mut()
            .show_ai_prompt(search_prompt(Some("exa.ai")));
        settle(&mut harness);
        let expected = title();
        wait_for_sheet(&mut harness, &expected);
        let dialog = harness.get_by_role_and_label(Role::AlertDialog, &expected);
        let shown = shown(&dialog);
        assert!(
            shown.iter().any(|line| line == QUERY),
            "{theme:?}: the full query is missing: {shown:?}"
        );
        assert!(
            shown.iter().any(|line| line.contains(CANARY)),
            "{theme:?}: the canary is missing: {shown:?}"
        );
        assert!(
            shown.iter().any(|line| line == SOURCE),
            "{theme:?}: the source line is missing: {shown:?}"
        );
        assert!(
            shown.iter().any(|line| line == TAINT),
            "{theme:?}: the taint line is missing: {shown:?}"
        );
        // The title, the query and both names show once each where they
        // belong; no raw argument or tool name is in the sheet.
        let all: Vec<String> = dialog
            .query_all(By::new())
            .flat_map(|node| {
                let node = node.accesskit_node();
                [node.label(), node.value(), node.description()]
                    .into_iter()
                    .flatten()
            })
            .collect();
        for raw in ["noura__web_search", "query", "web_search"] {
            assert!(
                !all.iter().any(|word| word == raw),
                "{theme:?}: {raw} is in the sheet: {all:?}"
            );
        }
        assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    }
}

/// The sheet with a question that settled, and the next question.
fn asked() -> (Ui, AiToolPrompt, (tempfile::TempDir, tempfile::TempDir)) {
    let (mut harness, folders) = new_harness();
    let first = search_prompt(None);
    let mut next = first.clone();
    next.call = format!("{}-next", first.call);
    harness.state_mut().app_mut().show_ai_prompt(first);
    settle(&mut harness);
    wait_for_sheet(&mut harness, &title());
    harness.run_steps(3);
    (harness, next, folders)
}

/// The call the sheet asks about.
fn asks(harness: &Ui) -> Option<String> {
    let prompt = harness.state().app().approval_sheet();
    prompt.map(|prompt| prompt.call)
}

/// A click that began on one question and ends on the next answers
/// neither, and so does one that begins as the next has just come.
#[test]
fn a_click_answers_the_question_it_began_on() {
    let (mut harness, next, _folders) = asked();
    let at = harness
        .get_by_role_and_label(Role::Button, "Allow")
        .rect()
        .center();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.event(Event::PointerMoved(at));
    harness.event(button(true));
    harness.step();
    harness.state_mut().app_mut().show_ai_prompt(next.clone());
    // egui takes a press of more than 0.8 seconds for no click.
    harness.run_steps(2);
    harness.event(button(false));
    harness.step();
    assert_eq!(asks(&harness), Some(next.call.clone()));

    let mut third = next.clone();
    third.call = format!("{}-next", next.call);
    harness.state_mut().app_mut().show_ai_prompt(third.clone());
    harness.step();
    harness.event(button(true));
    harness.run_steps(2);
    harness.event(button(false));
    harness.step();
    assert_eq!(asks(&harness), Some(third.call));

    harness.event(button(true));
    harness.event(button(false));
    harness.step();
    assert_eq!(asks(&harness), None);
}

/// A key you still hold from one question doesn't answer the next, and
/// neither does a second press right after it came.
#[test]
fn a_held_key_answers_one_question() {
    for key in [Key::Enter, Key::Space, Key::Escape] {
        let (mut harness, next, _folders) = asked();
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        // Deny has the keyboard. egui marks each press but the first of a
        // key that's down as a repeat.
        harness.event(event(true));
        harness.step();
        assert_eq!(asks(&harness), None, "{key:?}");
        harness.state_mut().app_mut().show_ai_prompt(next.clone());
        for _ in 0..6 {
            harness.event(event(true));
        }
        harness.step();
        assert_eq!(asks(&harness), Some(next.call.clone()), "{key:?} held");

        let mut third = next.clone();
        third.call = format!("{}-next", next.call);
        harness.event(event(false));
        harness.step();
        harness.state_mut().app_mut().show_ai_prompt(third.clone());
        harness.step();
        harness.event(event(true));
        harness.event(event(false));
        harness.step();
        assert_eq!(asks(&harness), Some(third.call), "{key:?} at once");

        harness.run_steps(3);
        harness.event(event(true));
        harness.event(event(false));
        harness.step();
        assert_eq!(asks(&harness), None, "{key:?} later");
    }
}

/// Draws the Rule of Two sheet to PNG files in light and dark, to look at
/// the matched stretches' highlights.
#[test]
#[ignore = "draws the sheets to PNG files, which needs a GPU"]
fn rule_of_two_sheet_snapshots() {
    use crate::support::scenes::{self, Draw, Scene};
    for theme in [Theme::Light, Theme::Dark] {
        let stage = scenes::Stage::workspace("Studio");
        let Scene { mut harness, .. } = stage.draw(Draw::Window { theme, gpu: true });
        harness
            .state_mut()
            .app_mut()
            .show_ai_prompt(search_prompt(Some("exa.ai")));
        settle(&mut harness);
        let expected = title();
        wait_for_sheet(&mut harness, &expected);
        let sheet = harness
            .get_by_role_and_label(Role::AlertDialog, &expected)
            .rect()
            .expand(40.0);
        crate::renders::leave(&mut harness);
        let image = harness.render().expect("the window renders");
        let crop = image::imageops::crop_imm(
            &image,
            (sheet.left().max(0.0) * harness.ctx.pixels_per_point()) as u32,
            (sheet.top().max(0.0) * harness.ctx.pixels_per_point()) as u32,
            (sheet.width() * harness.ctx.pixels_per_point()) as u32,
            (sheet.height() * harness.ctx.pixels_per_point()) as u32,
        )
        .to_image();
        crate::renders::write_png(
            &crop,
            &format!("rule-of-two-sheet-{}", crate::renders::theme_name(theme)),
        );
    }
}
