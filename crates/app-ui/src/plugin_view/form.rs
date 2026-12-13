//! Forms and their labeled inputs: single-line and multi-line text, a
//! checkbox, a single choice drawn as radio buttons like Settings' choices,
//! a date, and a date and time. Each change sends the input's typed value;
//! the submit button, or Enter in a single-line text input, sends every
//! input of the form, once each text input the form requires holds more
//! than spaces.
//!
//! What you type stays until the plugin draws the input with a value other
//! than the one it drew before, so a plugin that ignores a change doesn't
//! wipe your typing. A date field sends nothing until it holds a whole
//! `YYYY-MM-DD` date, and says so meanwhile.
//!
//! A name field takes the keyboard each time it appears, holding the name
//! the plugin drew it with. Enter or leaving it sends the name it holds,
//! and Escape, or leaving it empty or unchanged, cancels. `app-core` keeps
//! what you type in it meanwhile, and after a name it sent while the field
//! stays, so a name still in the field when the window closes reaches the
//! plugin first.

use app_core::{
    Choice, Field, InputValue, PluginEvent, PluginNaming, Submission, ViewKind, ViewNode,
    date_time_fields, date_time_value, date_value,
};
use egui::{
    Id, Key, Margin, Modifiers, RichText, TextEdit, Ui, UiBuilder, accesskit::Role,
    text_edit::TextEditState, vec2,
};

use super::{Kit, boxed};
use crate::{
    common::{self, NodeBounds, primary_button},
    theme::{Palette, SUPPORTING_SIZE},
};

/// What an input remembers between frames, in egui's memory under its ID.
#[derive(Clone)]
struct Draft {
    /// The value the plugin drew last.
    drawn: InputValue,
    /// The value the input shows, which changes and submits send.
    shown: InputValue,
    /// The text field's text: the text, or the date.
    text: String,
    /// A date and time's time field.
    time: String,
    /// The fields hold text that isn't a whole value yet.
    invalid: bool,
}

impl Draft {
    fn of(value: &InputValue) -> Self {
        let (text, time) = match value {
            InputValue::Text(text) | InputValue::Multiline(text) => (text.clone(), String::new()),
            InputValue::Date(date) => (date.clone().unwrap_or_default(), String::new()),
            InputValue::DateTime(Some(at)) => date_time_fields(at).unwrap_or_default(),
            _ => (String::new(), String::new()),
        };
        Self {
            drawn: value.clone(),
            shown: value.clone(),
            text,
            time,
            invalid: false,
        }
    }

    /// The draft of the input `id`, or a new one when the plugin drew it
    /// with another value since.
    fn load(ui: &Ui, id: Id, value: &InputValue) -> Self {
        ui.data(|data| data.get_temp::<Self>(id))
            .filter(|draft| draft.drawn == *value)
            .unwrap_or_else(|| Self::of(value))
    }
}

/// A form, given its label, its submit button's label and the text
/// inputs that need more than spaces before it submits.
pub(super) fn form(
    ui: &mut Ui,
    node: &ViewNode,
    (label, submit, required): (&str, &str, &[String]),
    kit: &mut Kit,
) {
    let single = matches!(
        node.children.as_slice(),
        [ViewNode {
            kind: ViewKind::Input {
                value: InputValue::Text(_),
                ..
            },
            ..
        }]
    );
    let submit_with = |ui: &mut Ui, kit: &mut Kit, entered: bool| {
        let ready = required
            .iter()
            .all(|input| holds_text(ui, node, input, kit));
        let pressed = if single {
            common::Btn::new(submit)
                .variant(common::Variant::Default)
                .size(common::Size::Sm)
                .enabled(ready)
                .show(ui)
                .clicked()
        } else {
            primary_button(ui, submit, ready).clicked()
        };
        if (pressed || entered) && ready {
            let mut fields = Vec::new();
            let mut whole = true;
            inputs(ui, node, kit, &mut fields, &mut whole);
            if whole {
                kit.events.push(PluginEvent::Submitted(Submission {
                    node: node.id.clone(),
                    fields,
                }));
            }
        }
    };
    if single {
        // One text field and its button on one line, the field's label
        // as its placeholder.
        let builder = UiBuilder::new()
            .accessibility_role(Role::Form)
            .accessibility_label(label);
        ui.bounded_scope(builder, |ui| {
            ui.horizontal(|ui| {
                let outer = std::mem::take(&mut kit.entered);
                let inline = std::mem::replace(&mut kit.inline, true);
                // The field leaves the button exactly its room, so the row
                // never runs past the column the rest of the view fills.
                let button = common::Btn::new(submit).size(common::Size::Sm).measure(ui)
                    + ui.spacing().item_spacing.x;
                ui.allocate_ui(vec2(ui.available_width() - button, 32.0), |ui| {
                    super::node(ui, &node.children[0], kit);
                });
                kit.inline = inline;
                let entered = std::mem::replace(&mut kit.entered, outer);
                submit_with(ui, kit, entered);
            });
        });
        return;
    }
    boxed(ui, Role::Form, Some(label), |ui| {
        let outer = std::mem::take(&mut kit.entered);
        for child in &node.children {
            super::node(ui, child, kit);
        }
        let entered = std::mem::replace(&mut kit.entered, outer);
        ui.add_space(8.0);
        submit_with(ui, kit, entered);
    });
}

/// Whether the text input `id` under `node` holds more than spaces now.
fn holds_text(ui: &Ui, node: &ViewNode, id: &str, kit: &Kit) -> bool {
    node.children.iter().any(|child| {
        if child.id == id
            && let ViewKind::Input { value, .. } = &child.kind
        {
            return !Draft::load(ui, kit.id(&child.id), value)
                .text
                .trim()
                .is_empty();
        }
        holds_text(ui, child, id, kit)
    })
}

/// The value of each input under `node`, in view order. `whole` turns
/// false when one holds text that isn't a whole value.
pub(super) fn inputs(
    ui: &Ui,
    node: &ViewNode,
    kit: &Kit,
    fields: &mut Vec<Field>,
    whole: &mut bool,
) {
    for child in &node.children {
        if let ViewKind::Input { value, .. } = &child.kind {
            let draft = Draft::load(ui, kit.id(&child.id), value);
            *whole &= !draft.invalid;
            fields.push(Field {
                node: child.id.clone(),
                value: draft.shown,
            });
        }
        inputs(ui, child, kit, fields, whole);
    }
}

/// Whether a choice input draws as a segmented control: a few short
/// choices in one row, where the choices name themselves.
pub(super) fn segmented(value: &InputValue, choices: &[Choice]) -> bool {
    matches!(value, InputValue::Choice(_))
        && (2..=5).contains(&choices.len())
        && choices
            .iter()
            .all(|choice| choice.label.chars().count() <= 14)
}

/// A row of joined buttons, one per choice. Returns the choice picked.
fn segments(ui: &mut Ui, choices: &[Choice], chosen: Option<&str>) -> Option<String> {
    let options: Vec<(Option<&str>, &str)> = choices
        .iter()
        .map(|choice| (Some(choice.id.as_str()), choice.label.as_str()))
        .collect();
    let mut picked = chosen;
    common::segmented(ui, &options, &mut picked).then(|| picked.unwrap_or_default().to_owned())
}

/// A choice input as a small button that shows the chosen option and
/// opens a menu of the options, as a composer's model picker does. Each
/// pick sends the input's new value.
pub(super) fn picker(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    picker_at(
        ui,
        node,
        kit,
        egui::RectAlign::TOP_START,
        common::Variant::Ghost,
    );
}

/// A choice input as a chip in a composer's row: a light pill that shows
/// the chosen option and opens a menu of the options.
pub(super) fn chip(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    picker_at(
        ui,
        node,
        kit,
        egui::RectAlign::TOP_START,
        common::Variant::Secondary,
    );
}

/// A choice input in a side panel, as a setting: its label at the start
/// of the line and, at its end, the button that opens a menu of its
/// options below it.
pub(super) fn setting(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Input { label, .. } = &node.kind else {
        return;
    };
    let palette = crate::theme::Palette::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        ui.label(
            RichText::new(label)
                .size(crate::theme::BODY_SIZE)
                .color(palette.muted_foreground),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            picker_at(
                ui,
                node,
                kit,
                egui::RectAlign::BOTTOM_END,
                common::Variant::Ghost,
            );
        });
    });
}

fn picker_at(
    ui: &mut Ui,
    node: &ViewNode,
    kit: &mut Kit,
    align: egui::RectAlign,
    variant: common::Variant,
) {
    let ViewKind::Input {
        label,
        value,
        choices,
    } = &node.kind
    else {
        return;
    };
    let id = kit.id(&node.id);
    let mut draft = Draft::load(ui, id, value);
    let chosen = match &draft.shown {
        InputValue::Choice(Some(chosen)) => choices.iter().find(|choice| choice.id == *chosen),
        _ => None,
    };
    let shown = chosen.map_or(label.as_str(), |choice| choice.label.as_str());
    // The option's name, then a caret that says the button opens a menu.
    let button = common::Btn::new(shown)
        .variant(variant)
        .size(common::Size::Sm);
    let width = button.measure(ui) + 16.0;
    let trigger = button.width(width).show(ui);
    let palette = crate::theme::Palette::of(ui.ctx());
    let caret = egui::Rect::from_center_size(
        egui::pos2(trigger.rect.right() - 16.0, trigger.rect.center().y),
        vec2(12.0, 12.0),
    );
    crate::icons::paint(
        ui.painter(),
        crate::icons::CARET_DOWN,
        caret,
        palette.muted_foreground,
        false,
    );
    let spoken = label.clone();
    let value_label = chosen.map(|choice| choice.label.clone());
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        node.set_role(Role::ComboBox);
        node.set_label(spoken);
        if let Some(value) = value_label {
            node.set_value(value);
        }
        node.set_has_popup(egui::accesskit::HasPopup::Listbox);
    });
    let mut picked = None;
    egui::Popup::menu(&trigger)
        .frame(common::menu_frame(ui.ctx()))
        .align(align)
        .gap(4.0)
        .show(|ui| {
            ui.set_min_width(200.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for choice in choices {
                let checked = chosen.is_some_and(|chosen| chosen.id == choice.id);
                if common::menu_item(ui, None, &choice.label, None, checked, true).clicked() {
                    picked = Some(choice.id.clone());
                    ui.close();
                }
            }
        });
    if let Some(picked) = picked
        && draft.shown != InputValue::Choice(Some(picked.clone()))
    {
        draft.shown = InputValue::Choice(Some(picked));
        kit.events.push(PluginEvent::Changed(Field {
            node: node.id.clone(),
            value: draft.shown.clone(),
        }));
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}

/// A labeled input.
pub(super) fn input(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Input {
        label,
        value,
        choices,
    } = &node.kind
    else {
        return;
    };
    let id = kit.id(&node.id);
    let mut draft = Draft::load(ui, id, value);
    let before = draft.shown.clone();
    // The gap above an input in a column; in a row, such as a heading's
    // end, it would push the input sideways.
    if !ui.layout().is_horizontal() {
        ui.add_space(4.0);
    }
    match value {
        InputValue::Checkbox(_) => {
            let mut checked = matches!(draft.shown, InputValue::Checkbox(true));
            if ui.checkbox(&mut checked, label.as_str()).changed() {
                draft.shown = InputValue::Checkbox(checked);
            }
        }
        InputValue::Choice(_) => {
            let builder = UiBuilder::new()
                .accessibility_role(Role::RadioGroup)
                .accessibility_label(label.as_str());
            let short = segmented(value, choices);
            let show_label = !short || matches!(kit.place, super::Place::Settings(_));
            ui.bounded_scope(builder, |ui| {
                if show_label {
                    common::field_label(ui, label);
                }
                let chosen_id = match &draft.shown {
                    InputValue::Choice(Some(id)) => Some(id.clone()),
                    _ => None,
                };
                let picked = if short {
                    segments(ui, choices, chosen_id.as_deref())
                } else {
                    ui.horizontal_wrapped(|ui| {
                        let mut picked = None;
                        for choice in choices {
                            let chosen = chosen_id.as_deref() == Some(choice.id.as_str());
                            if ui.radio(chosen, choice.label.as_str()).clicked() && !chosen {
                                picked = Some(choice.id.clone());
                            }
                        }
                        picked
                    })
                    .inner
                };
                if let Some(id) = picked {
                    draft.shown = InputValue::Choice(Some(id));
                }
            });
        }
        InputValue::Text(_) | InputValue::Multiline(_) => {
            if !kit.inline {
                common::field_label(ui, label);
            }
            let multiline = matches!(value, InputValue::Multiline(_));
            let field = if multiline {
                TextEdit::multiline(&mut draft.text)
                    .desired_rows(3)
                    .lock_focus(false)
            } else if kit.inline {
                TextEdit::singleline(&mut draft.text)
                    .hint_text(label.as_str())
                    .margin(Margin::symmetric(12, 7))
            } else {
                TextEdit::singleline(&mut draft.text)
            };
            let response = ui
                .add(field.id(id.with("text")).desired_width(f32::INFINITY))
                .accessible_name(label);
            if response.changed() {
                draft.shown = if multiline {
                    InputValue::Multiline(draft.text.clone())
                } else {
                    InputValue::Text(draft.text.clone())
                };
            }
            if !multiline
                && response.lost_focus()
                && ui.input(|input| input.key_pressed(Key::Enter))
            {
                kit.entered = true;
            }
        }
        InputValue::Date(_) => {
            ui.label(RichText::new(label).strong());
            let response = ui
                .add(
                    TextEdit::singleline(&mut draft.text)
                        .id(id.with("date"))
                        .hint_text("YYYY-MM-DD")
                        .desired_width(120.0),
                )
                .accessible_name(label);
            if response.changed() {
                match date_value(&draft.text) {
                    Some(date) => {
                        draft.invalid = false;
                        draft.shown = InputValue::Date(date);
                    }
                    None => draft.invalid = true,
                }
            }
            if draft.invalid {
                problem(ui, response.id, "Type a date as YYYY-MM-DD.");
            }
        }
        InputValue::DateTime(_) => {
            ui.label(RichText::new(label).strong());
            let held = match &draft.shown {
                InputValue::DateTime(at) => at.clone(),
                _ => None,
            };
            let (date, time) = ui
                .horizontal(|ui| {
                    let date = ui
                        .add(
                            TextEdit::singleline(&mut draft.text)
                                .id(id.with("date"))
                                .hint_text("YYYY-MM-DD")
                                .desired_width(120.0),
                        )
                        .accessible_name(format!("{label}, date"));
                    let time = ui
                        .add(
                            TextEdit::singleline(&mut draft.time)
                                .id(id.with("time"))
                                .hint_text("HH:MM")
                                .desired_width(64.0),
                        )
                        .accessible_name(format!("{label}, time"));
                    (date, time)
                })
                .inner;
            if date.changed() || time.changed() {
                match date_time_value(&draft.text, &draft.time, held.as_deref()) {
                    Some(at) => {
                        draft.invalid = false;
                        draft.shown = InputValue::DateTime(at);
                    }
                    None => draft.invalid = true,
                }
            }
            if draft.invalid {
                problem(
                    ui,
                    date.id,
                    "Type a date as YYYY-MM-DD and a time as HH:MM.",
                );
            }
        }
    }
    if draft.shown != before {
        kit.events.push(PluginEvent::Changed(Field {
            node: node.id.clone(),
            value: draft.shown.clone(),
        }));
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}

/// What a name field remembers between frames, in egui's memory under its
/// ID.
#[derive(Clone)]
struct NameDraft {
    /// The name the plugin drew the field with.
    drawn: String,
    text: String,
    /// The field sent its name or its cancel since you last typed in it
    /// or gave it the keyboard, so leaving it again sends nothing.
    sent: bool,
    /// The pass that drew the field last. A field that a pass left out
    /// went away, and starts afresh when it shows again.
    pass: u64,
}

/// A name field: it takes the keyboard each time it appears, and leaving
/// it sends the name it holds, or cancels on Escape or with no new name.
pub(super) fn name_field(ui: &mut Ui, node: &ViewNode, label: &str, value: &str, kit: &mut Kit) {
    let id = kit.id(&node.id);
    let pass = ui.ctx().cumulative_pass_nr();
    let held = ui
        .data(|data| data.get_temp::<NameDraft>(id))
        .filter(|draft| draft.drawn == value && draft.pass.saturating_add(1) >= pass);
    let appeared = held.is_none();
    let mut draft = held.unwrap_or_else(|| NameDraft {
        drawn: value.to_owned(),
        text: value.to_owned(),
        sent: false,
        pass,
    });
    draft.pass = pass;
    ui.add_space(4.0);
    let field_id = id.with("name");
    if appeared {
        // The cursor and the undo history of a field that went away, such
        // as one holding a name you cancelled, don't carry over.
        ui.data_mut(|data| data.remove::<TextEditState>(field_id));
    }
    let response = ui
        .add(
            TextEdit::singleline(&mut draft.text)
                .id(field_id)
                .hint_text(label)
                .desired_width(f32::INFINITY),
        )
        .accessible_name(label);
    if appeared {
        response.request_focus();
    }
    let place = kit.place.plugin_place();
    if response.gained_focus() {
        draft.sent = false;
    }
    if response.changed() {
        draft.sent = false;
        kit.app
            .set_plugin_name_draft(place.clone(), &node.id, value, &draft.text);
    }
    if response.lost_focus() && !draft.sent {
        draft.sent = true;
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        if escaped {
            // The field takes the key, so a popover around it stays.
            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        }
        let name = draft.text.trim();
        let event = if escaped || name.is_empty() || name == value.trim() {
            draft.text = value.to_owned();
            PluginEvent::Cancelled(node.id.clone())
        } else {
            // `app-core` keeps the name until the plugin answers, and
            // again while the field stays, as after a create that failed.
            PluginEvent::Named(PluginNaming {
                node: node.id.clone(),
                name: name.to_owned(),
            })
        };
        kit.events.push(event);
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
}

/// Why a field's text isn't a value yet, under the field and in its
/// description for screen readers.
fn problem(ui: &mut Ui, field: Id, text: &str) {
    let palette = Palette::of(ui.ctx());
    ui.label(
        RichText::new(text)
            .size(SUPPORTING_SIZE)
            .color(palette.destructive),
    );
    let text = text.to_owned();
    ui.ctx()
        .accesskit_node_builder(field, |node| node.set_description(text));
}
