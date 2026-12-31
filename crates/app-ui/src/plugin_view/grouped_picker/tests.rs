//! The grouped picker in a composer, drawn as a conversation draws it.

use app_core::{
    App, Choice, GroupedPickerOption, InputValue, PickerSection, PluginEvent, ViewKind, ViewNode,
};
use egui::{Id, Key, Rect, Vec2, accesskit::Role, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::super::{Kit, Place};

pub(in super::super) fn leaf(id: &str, kind: ViewKind) -> ViewNode {
    ViewNode {
        id: id.to_owned(),
        icon: None,
        kind,
        children: Vec::new(),
    }
}

fn option(id: &str, label: &str, detail: Option<&str>) -> GroupedPickerOption {
    GroupedPickerOption {
        id: id.to_owned(),
        label: label.to_owned(),
        detail: detail.map(str::to_owned),
    }
}

/// The model picker as Chat draws it, with an effort for the models
/// that have one.
pub(in super::super) fn picker(chosen: &str, effort: Option<&str>) -> ViewNode {
    let named = |id: &str| match id {
        "agent/haiku" => "Claude Haiku 4.5",
        "openai/gpt" => "GPT-5.5",
        _ => "Claude Opus 5.6",
    };
    let recent = option(chosen, named(chosen), Some("Claude Agent"));
    let mut node = leaf(
        "model",
        ViewKind::GroupedPicker {
            label: "Model".into(),
            search: "Search models".into(),
            sections: vec![
                PickerSection {
                    heading: "Recent".into(),
                    options: vec![recent],
                },
                PickerSection {
                    heading: "Claude Agent".into(),
                    options: vec![
                        option("agent/opus", "Claude Opus 5.6", None),
                        option("agent/haiku", "Claude Haiku 4.5", None),
                    ],
                },
                PickerSection {
                    heading: "OpenAI".into(),
                    options: vec![option("openai/gpt", "GPT-5.5", None)],
                },
            ],
            chosen: Some(chosen.into()),
        },
    );
    if let Some(effort) = effort {
        let choices = [("low", "Low"), ("medium", "Medium"), ("high", "High")]
            .map(|(id, label)| Choice {
                id: id.into(),
                label: label.into(),
            })
            .to_vec();
        node.children.push(leaf(
            "effort",
            ViewKind::Input {
                label: "Effort".into(),
                value: InputValue::Choice(Some(effort.into())),
                choices,
            },
        ));
    }
    node
}

/// A chat with one message and a composer holding `picker`, and the
/// other children of the composer after it.
pub(in super::super) fn chat(draft: &str, picker: ViewNode, others: Vec<ViewNode>) -> ViewNode {
    let mut composer = leaf(
        "composer",
        ViewKind::Composer {
            label: "Ask anything".into(),
            value: draft.into(),
            send: "Send".into(),
            stop: None,
        },
    );
    composer.children.push(picker);
    composer.children.extend(others);
    ViewNode {
        id: "chat".into(),
        icon: None,
        kind: ViewKind::Conversation {
            label: "Chat".into(),
        },
        children: vec![
            leaf(
                "asked",
                ViewKind::Message {
                    author: app_core::MessageAuthor::You,
                    label: "You".into(),
                    text: "Hello".into(),
                    detail: None,
                    warning: None,
                },
            ),
            composer,
        ],
    }
}

/// What the harness draws and what came back from it.
pub(in super::super) struct Shown {
    pub(in super::super) view: ViewNode,
    pub(in super::super) events: Vec<PluginEvent>,
    pub(in super::super) app: App,
}

pub(in super::super) fn harness(
    view: ViewNode,
    size: Vec2,
) -> (tempfile::TempDir, Harness<'static, Shown>) {
    let app_data = tempfile::tempdir().unwrap();
    let app = App::launch(app_data.path());
    let mut themed = false;
    let window = Id::unique("window");
    let harness = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 120.0)
        .with_max_steps(240)
        .build_ui_state(
            move |ui, shown: &mut Shown| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                }
                let mut kit = Kit {
                    object: None,
                    acts: 0,
                    redraws: 0,
                    window,
                    place: Place::Page("chat"),
                    view: None,
                    app: &mut shown.app,
                    events: Vec::new(),
                    overs: Vec::new(),
                    moves: Vec::new(),
                    link_to_confirm: None,
                    entered: false,
                    depth: 0,
                    inline: false,
                    page_heading: false,
                    page_period: false,
                    quiet: false,
                    side: false,
                    anchors: Vec::new(),
                    popup_open: false,
                    in_popover: false,
                    in_column: false,
                    motion: super::super::conversation::Motion::default(),
                    ends: true,
                    bottom: 0.0,
                    panel_name: String::new(),
                    in_row: false,
                    leading: None,
                    settings_list: false,
                    in_settings_row: false,
                };
                let page = crate::theme::Palette::of(ui.ctx()).background;
                ui.painter().rect_filled(ui.clip_rect(), 0.0, page);
                let view = shown.view.clone();
                super::super::conversation::conversation(ui, &view, "Chat", &mut kit);
                shown.events.extend(kit.events);
            },
            Shown {
                view,
                events: Vec::new(),
                app,
            },
        );
    (app_data, harness)
}

fn changed(shown: &Shown) -> Vec<(String, String)> {
    shown
        .events
        .iter()
        .filter_map(|event| match event {
            PluginEvent::Changed(field) => match &field.value {
                InputValue::Choice(Some(id)) => Some((field.node.clone(), id.clone())),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn button(harness: &Harness<'_, Shown>) -> Rect {
    harness
        .get_by_role_and_label(Role::ComboBox, "Model")
        .rect()
}

fn open(harness: &mut Harness<'_, Shown>) {
    harness
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    harness.run();
    assert!(popup_open(harness), "the popup opens");
}

fn popup_open(harness: &Harness<'_, Shown>) -> bool {
    harness
        .query_by_role_and_label(Role::ListBox, "Model")
        .is_some()
}

fn value(harness: &Harness<'_, Shown>) -> String {
    harness
        .get_by_role_and_label(Role::ComboBox, "Model")
        .value()
        .unwrap_or_default()
}

#[test]
fn the_button_reads_the_provider_the_model_and_the_effort() {
    let (_data, harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    assert_eq!(value(&harness), "Claude Agent / Claude Opus 5.6 High");
    let send = harness.get_by_role_and_label(Role::Button, "Send").rect();
    let model = button(&harness);
    assert!(model.right() < send.left());
    assert_eq!(model.height(), crate::theme::ROW_HEIGHT);
    // The button's text starts where the message box's does.
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    let start = text.rect().left() + crate::theme::SPACE_12;
    assert!((model.left() + crate::theme::SPACE_12 - start).abs() < 1.0);
}

#[test]
fn a_short_room_drops_the_provider_then_the_effort_then_cuts_the_model() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut fits = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let words = super::Words {
            provider: Some("Claude Agent"),
            model: "Claude Opus 5.6",
            extra: Some("High"),
        };
        for room in [400.0, 200.0, 150.0, 80.0] {
            let composed = super::Composed {
                text: Id::NULL,
                typing: false,
                room,
                terse: false,
            };
            let fitted = super::fit(ui, &words, &composed);
            fits.push((
                fitted.provider.is_some(),
                fitted.extra.is_some(),
                fitted.shortened,
                fitted.width <= room,
            ));
        }
    });
    output.textures_delta.clear();
    assert_eq!(
        fits,
        [
            (true, true, false, true),
            (false, true, true, true),
            (false, false, true, true),
            (false, false, true, true),
        ]
    );
}

#[test]
fn a_narrow_composer_keeps_the_picker_out_of_more_and_send_in_place() {
    let attach = leaf(
        "attach",
        ViewKind::Button {
            label: "Attach".into(),
        },
    );
    // Two buttons share a menu; a lone one keeps its place.
    let dictate = leaf(
        "dictate",
        ViewKind::Button {
            label: "Dictate".into(),
        },
    );
    for width in [300.0, 360.0, 460.0] {
        let (_data, mut harness) = harness(
            chat(
                "",
                picker("agent/opus", Some("high")),
                vec![attach.clone(), dictate.clone()],
            ),
            vec2(width, 420.0),
        );
        harness.run();
        let send = harness.get_by_role_and_label(Role::Button, "Send").rect();
        let model = button(&harness);
        assert!(
            model.right() <= send.left(),
            "at {width}: {model:?} {send:?}"
        );
        assert!(send.right() <= width, "at {width}, Send shows");
        assert!(
            (send.center().y - model.center().y).abs() < 1.0,
            "one row at {width}"
        );
        if width < 400.0 {
            harness.get_by_role_and_label(Role::Button, "More");
        }
    }
    // Screen readers still read the whole choice.
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(300.0, 420.0),
    );
    harness.run();
    assert_eq!(value(&harness), "Claude Agent / Claude Opus 5.6 High");
    assert!(button(&harness).width() < 220.0);
}

#[test]
fn a_click_on_another_model_applies_it_and_keeps_the_popup_open() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    open(&mut harness);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "GPT-5.5")
        .click();
    harness.run();
    assert_eq!(
        changed(harness.state()),
        [("model".to_owned(), "openai/gpt".to_owned())]
    );
    assert!(popup_open(&harness));
    // No plugin works on the pick, as after one that refused it, so the
    // button still reads the model it has.
    assert_eq!(value(&harness), "Claude Agent / Claude Opus 5.6 High");
    harness.state_mut().view = chat("", picker("openai/gpt", None), vec![]);
    harness.run();
    assert!(popup_open(&harness));
    // A click on the chosen model closes it and picks nothing.
    harness
        .get_by_role_and_label(Role::ListBox, "Model")
        .get_by_role_and_label(Role::Group, "OpenAI")
        .get_by_role_and_label(Role::ListBoxOption, "GPT-5.5")
        .click();
    harness.run();
    assert!(!popup_open(&harness));
    assert_eq!(changed(harness.state()).len(), 1);
}

#[test]
fn return_picks_the_highlighted_model_and_closes() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    open(&mut harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Search models")
        .type_text("haiku");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(
        changed(harness.state()),
        [("model".to_owned(), "agent/haiku".to_owned())]
    );
    assert!(!popup_open(&harness));
    harness.state_mut().view = chat("", picker("agent/haiku", None), vec![]);
    harness.run();
    assert_eq!(value(&harness), "Claude Agent / Claude Haiku 4.5");
}

#[test]
fn an_effort_click_or_arrow_applies_it_to_the_choice_and_keeps_the_popup_open() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    open(&mut harness);
    harness.get_by_role_and_label(Role::RadioGroup, "Effort");
    let high = harness.get_by_role_and_label(Role::RadioButton, "High");
    assert_eq!(
        high.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    harness
        .get_by_role_and_label(Role::RadioButton, "Low")
        .click();
    harness.run();
    assert_eq!(
        changed(harness.state()),
        [("effort".to_owned(), "low".to_owned())]
    );
    assert!(popup_open(&harness));
    harness.state_mut().view = chat("", picker("agent/opus", Some("low")), vec![]);
    harness.state_mut().events.clear();
    harness.run();
    assert_eq!(value(&harness), "Claude Agent / Claude Opus 5.6 Low");
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(
        changed(harness.state()),
        [("effort".to_owned(), "medium".to_owned())]
    );
    assert!(popup_open(&harness));
}

#[test]
fn rows_stay_put_when_the_effort_bar_goes() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    open(&mut harness);
    let gpt = harness
        .get_by_role_and_label(Role::ListBoxOption, "GPT-5.5")
        .rect();
    let list = harness.get_by_role_and_label(Role::ListBox, "Model").rect();
    let field = harness
        .get_by_role_and_label(Role::TextInput, "Search models")
        .rect();
    harness
        .get_by_role_and_label(Role::ListBoxOption, "GPT-5.5")
        .click();
    harness.run();
    // The plugin draws GPT, which has no effort.
    harness.state_mut().view = chat("", picker("openai/gpt", None), vec![]);
    for _ in 0..4 {
        harness.step();
        let now = harness
            .get_all_by_role_and_label(Role::ListBoxOption, "GPT-5.5")
            .last()
            .expect("GPT under OpenAI")
            .rect();
        assert_eq!(now, gpt, "the row stays put");
        let field_now = harness
            .get_by_role_and_label(Role::TextInput, "Search models")
            .rect();
        assert_eq!(field_now, field, "the field stays put");
    }
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, "Effort")
            .is_none()
    );
    let list_now = harness.get_by_role_and_label(Role::ListBox, "Model").rect();
    assert_eq!(list_now.top(), list.top());
}

#[test]
fn the_popup_fits_above_the_button_in_a_small_window() {
    let mut long = picker("agent/opus", Some("high"));
    if let ViewKind::GroupedPicker { sections, .. } = &mut long.kind {
        sections[2].options = (0..40)
            .map(|n| option(&format!("openai/{n}"), &format!("Model {n}"), None))
            .collect();
    }
    for width in [640.0, 300.0] {
        let (_data, mut harness) = harness(chat("", long.clone(), vec![]), vec2(width, 420.0));
        open(&mut harness);
        let field = harness
            .get_by_role_and_label(Role::TextInput, "Search models")
            .rect();
        let bar = harness
            .get_by_role_and_label(Role::RadioGroup, "Effort")
            .rect();
        let model = button(&harness);
        assert!(field.top() >= 8.0, "the field shows: {field:?}");
        assert!(bar.bottom() <= model.top(), "it sits above the button");
        assert!(field.left() >= model.left(), "it starts at the button");
        assert!(bar.right() <= width - 8.0, "it fits across: {bar:?}");
        assert!(bar.width() <= super::COMPOSER_WIDTH);
    }
}

#[test]
fn a_draft_survives_a_pick_and_escape_hands_the_message_box_back_the_keyboard() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    text.focus();
    text.type_text("Plant beans");
    harness.run();
    open(&mut harness);
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Claude Haiku 4.5")
        .click();
    harness.run();
    harness.state_mut().view = chat("", picker("agent/haiku", None), vec![]);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!popup_open(&harness));
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    assert_eq!(text.value().as_deref(), Some("Plant beans"));
    assert!(text.is_focused(), "the message box has the keyboard again");
}

#[test]
fn sending_holds_the_effort_inside_the_picker() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    text.focus();
    text.type_text("Hi");
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    let submitted = harness
        .state()
        .events
        .iter()
        .find_map(|event| match event {
            PluginEvent::Submitted(submission) => Some(submission.clone()),
            _ => None,
        })
        .expect("a submission");
    let nodes: Vec<&str> = submitted
        .fields
        .iter()
        .map(|field| field.node.as_str())
        .collect();
    assert_eq!(nodes, ["composer", "effort"]);
}

#[test]
fn the_popup_opens_in_place_and_holds_still() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(640.0, 420.0),
    );
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Model")
        .click();
    let mut seen: Option<(Rect, Rect)> = None;
    for frame in 0..12 {
        harness.step();
        let field = harness.query_by_role_and_label(Role::TextInput, "Search models");
        let bar = harness.query_by_role_and_label(Role::RadioGroup, "Effort");
        let (Some(field), Some(bar)) = (field, bar) else {
            assert!(seen.is_none(), "the popup stays at frame {frame}");
            continue;
        };
        let now = (field.rect(), bar.rect());
        if let Some(seen) = seen {
            assert_eq!(seen, now, "the popup holds still at frame {frame}");
        }
        seen = Some(now);
    }
    assert!(seen.is_some(), "the popup opened");
}

#[test]
fn a_click_in_the_message_box_closes_the_popup_and_types_there() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", Some("high")), vec![]),
        vec2(900.0, 600.0),
    );
    open(&mut harness);
    // Beside the menu, in the message box.
    let text = harness
        .get_by_role_and_label(Role::MultilineTextInput, "Ask anything")
        .rect();
    let at = egui::pos2(text.right() - 20.0, text.center().y);
    harness.hover_at(at);
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.run();
    assert!(!popup_open(&harness), "a click outside closes the menu");
    harness.event(egui::Event::Text("Plant beans".into()));
    harness.run();
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    assert!(text.is_focused(), "the click took the keyboard there");
    assert_eq!(text.value().as_deref(), Some("Plant beans"));
}

#[test]
fn another_chats_message_box_takes_over_the_keyboard() {
    let (_data, mut harness) = harness(
        chat("", picker("agent/opus", None), vec![]),
        vec2(900.0, 600.0),
    );
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    text.focus();
    text.type_text("Plant beans");
    harness.run();
    harness.state_mut().view.children[1].id = "composer:new-1".into();
    harness.run();
    harness.event(egui::Event::Text("Which pots?".into()));
    harness.run();
    let text = harness.get_by_role_and_label(Role::MultilineTextInput, "Ask anything");
    assert!(text.is_focused());
    assert_eq!(text.value().as_deref(), Some("Which pots?"));
}

/// Six levels, the most a model has, read in full in each language in the
/// narrowest window.
#[test]
fn every_level_fits_in_the_narrowest_window() {
    for labels in [
        ["Off", "Low", "Medium", "High", "Extra high", "Max"],
        ["Désactivé", "Faible", "Moyen", "Élevé", "Très élevé", "Max"],
        ["Desactivado", "Bajo", "Medio", "Alto", "Muy alto", "Máx."],
    ] {
        let mut picker = picker("agent/opus", Some("off"));
        let ViewKind::Input { choices, .. } = &mut picker.children[0].kind else {
            unreachable!();
        };
        *choices = ["off", "low", "medium", "high", "xhigh", "max"]
            .iter()
            .zip(labels)
            .map(|(id, label)| Choice {
                id: (*id).into(),
                label: label.into(),
            })
            .collect();
        let (_data, mut harness) = harness(chat("", picker, Vec::new()), vec2(360.0, 640.0));
        open(&mut harness);
        let mut right = 0.0;
        for label in labels {
            let segment = harness
                .get_by_role_and_label(Role::RadioButton, label)
                .rect();
            let text = {
                let text = crate::theme::font(
                    &harness.ctx,
                    crate::theme::SUPPORTING_SIZE,
                    crate::theme::Weight::Medium,
                );
                harness.ctx.fonts_mut(|fonts| {
                    fonts
                        .layout_no_wrap(label.to_owned(), text, egui::Color32::WHITE)
                        .size()
                        .x
                })
            };
            assert!(
                segment.width() >= text + 8.0,
                "{label}: {segment} for {text}"
            );
            assert!(segment.left() >= right, "{label} overlaps");
            right = segment.right();
        }
        assert!(right <= 360.0);
    }
}
