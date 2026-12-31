//! Forms and their labeled inputs: single-line and multi-line text, a
//! checkbox, a single choice drawn as radio buttons like Settings' choices,
//! a date, and a date and time. Each change sends the input's typed value;
//! the submit button, or Enter in a single-line text input, sends every
//! input of the form, once each text input the form requires holds more
//! than spaces.
//!
//! What you type stays until the plugin draws the input with a value other
//! than the one it drew before, so a plugin that ignores a change doesn't
//! wipe your typing. A date or date-and-time field uses the date picker's
//! popover and a menu of times, and sends a canonical value only when you
//! pick one.
//!
//! A name field takes the keyboard each time it appears, holding the name
//! the plugin drew it with. Enter or leaving it sends the name it holds,
//! and Escape, or leaving it empty or unchanged, cancels. `app-core` keeps
//! what you type in it meanwhile, and after a name it sent while the field
//! stays, so a name still in the field when the window closes reaches the
//! plugin first.

use app_core::{
    Choice, Field, InputValue, PluginEvent, PluginNaming, Submission, ViewKind, ViewNode,
    date_time_fields, date_time_value,
};
use egui::{
    Align2, Color32, Id, Key, Modifiers, Rect, Sense, Stroke, TextEdit, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, pos2, text_edit::TextEditState, vec2,
};

use super::{Kit, boxed};
use crate::common::{self, NodeBounds, mix, primary_button};
use crate::theme::{
    BODY_SIZE, HAIRLINE, ICON_XS, Palette, ROW_HEIGHT, SPACE_4, SPACE_8, SPACE_12, Weight, font,
    margin_xy, popover_frame, spacing,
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
        ui.add_space(crate::theme::spacing(ui.ctx()).gap_stack);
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

/// How wide [`segments`] draws `choices`.
pub(super) fn segments_width(ui: &Ui, choices: &[Choice]) -> f32 {
    let options: Vec<((), &str, Option<crate::icons::Icon>)> = choices
        .iter()
        .map(|choice| ((), choice.label.as_str(), None))
        .collect();
    common::segmented_toggles_width(ui, &options)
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

/// A choice input as a chip in a composer's row: a light pill that shows
/// the chosen option and opens a menu of the options. Each pick sends the
/// input's new value.
pub(super) fn chip(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    picker_at(
        ui,
        node,
        kit,
        egui::RectAlign::TOP_START,
        common::Variant::Ghost,
    );
}

/// A choice input in a side panel or Settings row, as a setting: its label
/// at the start of the line and, at its end, the button that opens a menu
/// of its options below it.
pub(super) fn setting(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Input { label, .. } = &node.kind else {
        return;
    };
    let variant = if matches!(kit.place, super::Place::Settings(_)) {
        common::Variant::Ghost
    } else {
        common::Variant::Secondary
    };
    common::centered_row(ui, ROW_HEIGHT, |ui| {
        common::field_label(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            picker_at(ui, node, kit, egui::RectAlign::BOTTOM_END, variant);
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
    let popup_id = id.with("popup");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let palette = crate::theme::Palette::of(ui.ctx());
    // The option's name, then a caret that says the button opens a menu.
    let mut button = common::Btn::new(shown)
        .variant(variant)
        .size(common::Size::Sm);
    if open && variant == common::Variant::Ghost {
        button = button.fill(palette.accent);
    }
    let width = button.measure(ui) + 16.0;
    let trigger = button.width(width).show(ui);
    let caret = egui::Rect::from_center_size(
        egui::pos2(trigger.rect.right() - 16.0, trigger.rect.center().y),
        vec2(ICON_XS, ICON_XS),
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
    kit.popup_open |= open;
    let mut shown_popup = false;
    let label_font = crate::theme::font(
        ui.ctx(),
        crate::theme::BODY_SIZE,
        crate::theme::Weight::Regular,
    );
    let widest = choices
        .iter()
        .map(|choice| {
            ui.painter()
                .layout_no_wrap(
                    choice.label.clone(),
                    label_font.clone(),
                    egui::Color32::PLACEHOLDER,
                )
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let inner_width = (widest + 44.0).ceil().clamp(180.0, 280.0);
    egui::Popup::menu(&trigger)
        .id(popup_id)
        .width(inner_width + crate::theme::SPACE_8)
        .frame(popover_frame(ui.ctx()))
        .align(align)
        .gap(SPACE_4)
        .show(|ui| {
            shown_popup = true;
            ui.set_width(inner_width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut draw_choices = |ui: &mut Ui| {
                for choice in choices {
                    let checked = chosen.is_some_and(|chosen| chosen.id == choice.id);
                    if common::menu_item(ui, None, &choice.label, None, checked, true).clicked() {
                        picked = Some(choice.id.clone());
                        ui.close();
                    }
                }
            };
            if choices.len() > 8 {
                egui::ScrollArea::vertical()
                    .max_height(300.0)
                    .show(ui, draw_choices);
            } else {
                draw_choices(ui);
            }
        });
    kit.popup_open |= shown_popup;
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
    let lang = crate::common::lang(ui.ctx());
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
    // A checkbox in a popover is a row like the ones around it.
    let row = kit.in_popover && matches!(value, InputValue::Checkbox(_));
    if !ui.layout().is_horizontal() && !row && !matches!(kit.place, super::Place::Settings(_)) {
        ui.add_space(SPACE_4);
    }
    match value {
        InputValue::Checkbox(_) => {
            let mut checked = matches!(draft.shown, InputValue::Checkbox(true));
            if kit.in_settings_row {
                common::centered_row(ui, ROW_HEIGHT, |ui| {
                    common::field_label(ui, label.as_str());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if common::switch(ui, &mut checked, label.as_str(), true).changed() {
                            draft.shown = InputValue::Checkbox(checked);
                        }
                    });
                });
            } else {
                let gap = if row {
                    super::edit::CHIP_LEAD - CHECKBOX
                } else {
                    spacing(ui.ctx()).gap_icon
                };
                if checkbox_spaced(ui, &mut checked, label.as_str(), gap).changed() {
                    draft.shown = InputValue::Checkbox(checked);
                }
            }
        }
        InputValue::Choice(_) => {
            if matches!(
                kit.place,
                super::Place::Settings("plugin-settings:dictation")
            ) && node.id == "activation"
            {
                if let Some(id) =
                    crate::shortcut_mode_modal::row(ui, kit.app, label, value, choices)
                {
                    kit.events.push(PluginEvent::Changed(Field {
                        node: node.id.clone(),
                        value: InputValue::Choice(Some(id)),
                    }));
                }
                return;
            }
            if matches!(kit.place, super::Place::Settings(_)) || choices.len() > 6 {
                setting(ui, node, kit);
                return;
            }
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
                            if radio(ui, chosen, choice.label.as_str()).clicked() && !chosen {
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
                    .align(Align2::LEFT_TOP)
                    .desired_rows(3)
                    .lock_focus(false)
            } else if kit.inline {
                TextEdit::singleline(&mut draft.text)
                    .hint_text(label.as_str())
                    .margin(margin_xy(
                        SPACE_12,
                        crate::theme::centered(crate::theme::CONTROL_HEIGHT, crate::theme::ICON),
                    ))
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
            common::field_label(ui, label);
            let held = match &draft.shown {
                InputValue::Date(date) => date.clone(),
                _ => None,
            };
            if let Some(day) = super::edit::date_control(
                ui,
                kit,
                id.with("date"),
                label,
                lang.pick("Choose date", "Choisir une date", "Elegir fecha"),
                held.as_deref(),
            ) {
                let next = InputValue::Date(day.map(|day| day.to_string()));
                if next != draft.shown {
                    draft.shown = next;
                }
            }
        }
        InputValue::DateTime(_) => {
            common::field_label(ui, label);
            let held = match &draft.shown {
                InputValue::DateTime(at) => at.clone(),
                _ => None,
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = crate::theme::spacing(ui.ctx()).gap_inline;
                let date_label =
                    app_core::format_in!(lang, "{label}, date", "{label}, date", "{label}, fecha");
                if let Some(day) = super::edit::date_control(
                    ui,
                    kit,
                    id.with("date"),
                    &date_label,
                    lang.pick("Choose date", "Choisir une date", "Elegir fecha"),
                    (!draft.text.is_empty()).then_some(draft.text.as_str()),
                ) {
                    match day {
                        Some(day) => {
                            draft.text = day.to_string();
                            if let Some(at) =
                                date_time_value(&draft.text, &draft.time, held.as_deref())
                            {
                                draft.shown = InputValue::DateTime(at);
                            }
                        }
                        None => {
                            draft.text.clear();
                            draft.time.clear();
                            draft.shown = InputValue::DateTime(None);
                        }
                    }
                }
                let time_label =
                    app_core::format_in!(lang, "{label}, time", "{label}, heure", "{label}, hora");
                if let Some(time) = super::edit::time_control(
                    ui,
                    kit,
                    id.with("time"),
                    &time_label,
                    lang.pick("Choose time", "Choisir une heure", "Elegir hora"),
                    (!draft.time.is_empty()).then_some(draft.time.as_str()),
                ) {
                    draft.time = time;
                    if let Some(at) = date_time_value(&draft.text, &draft.time, held.as_deref()) {
                        draft.shown = InputValue::DateTime(at);
                    }
                }
            });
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
    /// The name the plugin drew the field with when you began, whatever it
    /// draws while you type.
    drawn: String,
    text: String,
    /// The field sent its name or its cancel since you last typed in it
    /// or gave it the keyboard, so leaving it again sends nothing.
    sent: bool,
    /// The pass that drew the field last. A field that a pass left out
    /// went away, and starts afresh when it shows again.
    pass: u64,
}

impl NameDraft {
    /// Whether you typed a new name that the plugin doesn't have.
    fn is_unsent(&self) -> bool {
        let name = self.text.trim();
        !self.sent && !name.is_empty() && name != self.drawn.trim()
    }
}

/// A name field: it takes the keyboard each time it appears, and leaving
/// it sends the name it holds, or cancels on Escape or with no new name.
pub(super) fn name_field(ui: &mut Ui, node: &ViewNode, label: &str, value: &str, kit: &mut Kit) {
    name_field_layout(ui, node, label, value, kit, false);
}

/// A name field inside a 28 px list row, sized to fit without overflowing.
pub(super) fn name_field_in_row(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    value: &str,
    kit: &mut Kit,
) {
    name_field_layout(ui, node, label, value, kit, true);
}

fn name_field_layout(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    value: &str,
    kit: &mut Kit,
    compact: bool,
) {
    let id = kit.id(&node.id);
    let field_id = id.with("name");
    let pass = ui.ctx().cumulative_pass_nr();
    let focused = ui.memory(|memory| memory.has_focus(field_id));
    let held = ui
        .data(|data| data.get_temp::<NameDraft>(id))
        .filter(|draft| {
            draft.pass.saturating_add(1) >= pass
                && (draft.drawn == value || (focused && draft.is_unsent()))
        });
    let appeared = held.is_none();
    let mut draft = held.unwrap_or_else(|| NameDraft {
        drawn: value.to_owned(),
        text: value.to_owned(),
        sent: false,
        pass,
    });
    draft.pass = pass;
    if !compact {
        ui.add_space(SPACE_4);
    }
    if appeared {
        // The cursor and the undo history of a field that went away, such
        // as one holding a name you cancelled, don't carry over.
        ui.data_mut(|data| data.remove::<TextEditState>(field_id));
    }
    let edit = if compact {
        TextEdit::singleline(&mut draft.text)
            .id(field_id)
            .hint_text(label)
            .margin(margin_xy(SPACE_8, SPACE_4))
            .desired_width(f32::INFINITY)
    } else {
        TextEdit::singleline(&mut draft.text)
            .id(field_id)
            .hint_text(label)
            .desired_width(f32::INFINITY)
    };
    let response = if compact {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(edit).accessible_name(label)
        })
        .inner
    } else {
        ui.add(edit).accessible_name(label)
    };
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
            .set_plugin_name_draft(place.clone(), &node.id, &draft.drawn, &draft.text);
    }
    if response.lost_focus() && !draft.sent {
        draft.sent = true;
        let escaped = ui.input(|input| input.key_pressed(Key::Escape));
        if escaped {
            // The field takes the key, so a popover around it stays.
            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        }
        let name = draft.text.trim();
        let event = if escaped || name.is_empty() || name == draft.drawn.trim() {
            value.clone_into(&mut draft.drawn);
            value.clone_into(&mut draft.text);
            PluginEvent::Cancelled(node.id.clone())
        } else {
            kit.overs.push((node.id.clone(), draft.drawn.clone()));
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

/// How wide a checkbox's box is.
const CHECKBOX: f32 = 16.0;

/// A Noura checkbox with its 16 px rounded box and label.
pub(crate) fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> egui::Response {
    let gap = spacing(ui.ctx()).gap_icon;
    checkbox_spaced(ui, checked, label, gap)
}

/// [`checkbox`] with its label `gap` after its box.
fn checkbox_spaced(ui: &mut Ui, checked: &mut bool, label: &str, gap: f32) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Regular),
        palette.foreground,
    );
    let box_side = CHECKBOX;
    let width = (box_side + gap + galley.size().x).min(ui.available_width());
    let height = ROW_HEIGHT.max(galley.size().y);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), sense);
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *checked, label));
    if ui.is_rect_visible(rect) {
        let box_rect = Rect::from_center_size(
            pos2(rect.left() + box_side / 2.0, rect.center().y),
            vec2(box_side, box_side),
        );
        super::rows::paint_checkbox_box(ui, box_rect, &response, *checked, None, &palette);
        let at = Align2::LEFT_CENTER
            .anchor_size(pos2(box_rect.right() + gap, rect.center().y), galley.size());
        let ink = if enabled {
            palette.foreground
        } else {
            palette.foreground.gamma_multiply(0.5)
        };
        ui.painter().galley(at.min, galley, ink);
    }
    response
}

/// A Noura radio button with its 16 px ring and label.
fn radio(ui: &mut Ui, chosen: bool, label: &str) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let gap = spacing(ui.ctx()).gap_icon;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Regular),
        palette.foreground,
    );
    let side = 16.0;
    let width = (side + gap + galley.size().x).min(ui.available_width());
    let height = ROW_HEIGHT.max(galley.size().y);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, chosen, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let center = pos2(rect.left() + side / 2.0, rect.center().y);
        let circle = Rect::from_center_size(center, vec2(side, side));
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        if response.has_focus() {
            common::focus_ring(painter, circle, crate::theme::pill(), &palette);
        }
        if chosen {
            let fill = if pressed {
                mix(palette.brand, Color32::BLACK, 0.16)
            } else if hovered {
                mix(palette.brand, Color32::WHITE, 0.12)
            } else {
                palette.brand
            };
            painter.circle_filled(center, side / 2.0, fill);
            painter.circle_filled(center, 3.0, crate::theme::contrast_ink(fill));
        } else {
            let fill = if pressed {
                palette.control_hover
            } else if hovered {
                palette.accent
            } else {
                palette.control
            };
            let stroke_color = if pressed || hovered {
                palette.brand
            } else {
                palette.box_edge
            };
            let stroke_width = if pressed || hovered { 1.5 } else { HAIRLINE };
            painter.circle(
                center,
                side / 2.0 - stroke_width / 2.0,
                fill,
                Stroke::new(stroke_width, stroke_color),
            );
        }
        let at = Align2::LEFT_CENTER
            .anchor_size(pos2(circle.right() + gap, rect.center().y), galley.size());
        let ink = if enabled {
            palette.foreground
        } else {
            palette.foreground.gamma_multiply(0.5)
        };
        painter.galley(at.min, galley, ink);
    }
    response
}
