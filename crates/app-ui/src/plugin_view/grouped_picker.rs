//! A grouped picker: a compact button that shows the chosen option and
//! opens a popup with a search field over sections of options, each under
//! a dimmed heading, as a model picker lists each provider's models.
//!
//! Typing keeps the options whose label, detail or section heading holds
//! every word typed, and drops the sections left empty. Up and Down move
//! the highlight among the options while the keyboard stays in the field,
//! Return picks the highlighted option, and Escape closes the popup. Only
//! the rows in view draw, so a picker of hundreds of options stays fast.
//! A pick sends `changed` with a `choice` value, as a picker's does.

use std::sync::Arc;

use app_core::{Field, InputValue, PluginEvent, ViewKind, ViewNode};
use egui::{
    Align2, Color32, EventFilter, Galley, Id, Key, Margin, Modifiers, Popup, PopupCloseBehavior,
    PopupKind, Pos2, Rect, RectAlign, Response, ScrollArea, Sense, TextEdit, TextWrapMode, Ui,
    UiBuilder, WidgetInfo, WidgetText,
    accesskit::{HasPopup, Role},
    pos2, vec2,
};

use super::Kit;
use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_6, SPACE_8, control_radius, control_sm_radius, margin, popover_frame,
};
use crate::{
    common::{self, NodeBounds, mix},
    icons,
    theme::{BODY_SIZE, ICON_SMALL, ICON_XS, MENU_ROW, Palette, SUPPORTING_SIZE, Weight, font},
};

/// How wide the popup is, its frame included.
const WIDTH: f32 = 304.0;

/// The tallest the options grow before they scroll.
const LIST_HEIGHT: f32 = 320.0;

/// Every row's height, a heading's included, so the list knows where
/// each row sits without drawing the rows above it.
const ROW: f32 = MENU_ROW;

/// An option as the popup draws it.
struct Choice<'a> {
    id: &'a str,
    label: &'a str,
    detail: Option<&'a str>,
}

struct Section<'a> {
    heading: &'a str,
    options: Vec<Choice<'a>>,
}

/// What the open popup remembers between frames, in egui's memory under
/// the picker's ID. The popup is closed while there is none.
#[derive(Clone, Default)]
struct Search {
    query: String,
    /// The highlighted option, counted among the options that match.
    highlight: usize,
    /// The highlight moved, so the list scrolls to show it.
    reveal: bool,
    /// How far the list scrolled, as it last drew.
    offset: f32,
    /// The popup opened this frame, so the field takes the keyboard.
    opening: bool,
}

/// A row of the filtered list.
#[derive(Clone, Copy)]
enum Line {
    /// The heading of the section at this index.
    Heading(usize),
    /// The option at `option` of the section at `section`, the `index`th
    /// option that matches.
    Option {
        section: usize,
        option: usize,
        index: usize,
    },
}

/// A grouped picker. In a side panel, its label starts the line and the
/// button ends it, as a choice input's setting does.
pub(super) fn grouped_picker(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::GroupedPicker {
        label,
        search,
        sections,
        chosen,
    } = &node.kind
    else {
        return;
    };
    let sections: Vec<Section> = sections
        .iter()
        .map(|section| Section {
            heading: &section.heading,
            options: section
                .options
                .iter()
                .map(|option| Choice {
                    id: &option.id,
                    label: &option.label,
                    detail: option.detail.as_deref(),
                })
                .collect(),
        })
        .collect();
    let parts = Parts {
        label,
        search,
        sections: &sections,
        chosen: chosen.as_deref(),
    };
    if !kit.side {
        picker(ui, node, &parts, kit, RectAlign::BOTTOM_START);
        return;
    }
    let palette = Palette::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_min_height(ROW);
        ui.label(
            egui::RichText::new(label.as_str())
                .size(BODY_SIZE)
                .color(palette.foreground),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            picker(ui, node, &parts, kit, RectAlign::BOTTOM_END);
        });
    });
}

/// What the picker draws.
struct Parts<'a> {
    label: &'a str,
    search: &'a str,
    sections: &'a [Section<'a>],
    chosen: Option<&'a str>,
}

fn picker(ui: &mut Ui, node: &ViewNode, parts: &Parts, kit: &mut Kit, align: RectAlign) {
    let id = kit.id(&node.id);
    let mut state: Option<Search> = ui.data(|data| data.get_temp(id));
    kit.popup_open |= state.is_some();
    let current = parts.chosen.and_then(|chosen| {
        parts
            .sections
            .iter()
            .flat_map(|section| &section.options)
            .find(|option| option.id == chosen)
    });
    let response = trigger(
        ui,
        current.map_or(parts.label, |option| option.label),
        kit.side,
    );
    let value = current.map(|option| option.label.to_owned());
    let spoken = parts.label.to_owned();
    let expanded = state.is_some() != response.clicked();
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_role(Role::ComboBox);
        builder.set_label(spoken);
        if let Some(value) = value {
            builder.set_value(value);
        }
        builder.set_has_popup(HasPopup::Listbox);
        builder.set_expanded(expanded);
    });
    if response.clicked() {
        state = match state {
            Some(_) => None,
            None => Some(Search {
                opening: true,
                reveal: true,
                highlight: first_chosen(parts),
                ..Search::default()
            }),
        };
    }
    let Some(mut search) = state else {
        ui.data_mut(|data| data.remove::<Search>(id));
        return;
    };
    let mut open = true;
    let mut outcome = Outcome::default();
    Popup::from_response(&response)
        .id(id.with("popup"))
        .kind(PopupKind::Popup)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .style(crate::theme::menu_style)
        .frame(popover_frame(ui.ctx()))
        .align(align)
        .gap(SPACE_4)
        .width(WIDTH)
        .open_bool(&mut open)
        .accessible_name(parts.label.to_owned())
        .show(|ui| {
            ui.set_width(WIDTH - 8.0);
            outcome = body(ui, id, &mut search, parts);
        });
    // The search field took Escape, so it closes only the popup.
    if outcome.escaped {
        open = false;
    }
    if let Some(picked) = &outcome.picked {
        open = false;
        if Some(picked.as_str()) != parts.chosen {
            kit.events.push(PluginEvent::Changed(Field {
                node: node.id.clone(),
                value: InputValue::Choice(Some(picked.clone())),
            }));
        }
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, search));
    } else {
        ui.data_mut(|data| data.remove::<Search>(id));
        if outcome.picked.is_some() || outcome.escaped {
            response.request_focus();
        }
    }
}

/// Where the chosen option first shows among all the options, or the
/// first option.
fn first_chosen(parts: &Parts) -> usize {
    parts
        .sections
        .iter()
        .flat_map(|section| &section.options)
        .position(|option| Some(option.id) == parts.chosen)
        .unwrap_or(0)
}

/// The button: the chosen option's label, or the picker's, then a caret
/// that says it opens a popup. In a side panel it renders as a bordered
/// secondary control; elsewhere it fills on hover as a ghost button.
fn trigger(ui: &mut Ui, text: &str, bordered: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let (pad, caret, gap) = (12.0, ICON_XS, 6.0);
    let room = (ui.available_width() - pad * 2.0 - caret - gap).max(24.0);
    let galley = line(ui, text, font(ui.ctx(), BODY_SIZE, Weight::Medium), room);
    let width = pad + galley.size().x + gap + caret + pad - 2.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        if bordered {
            let (fill, border) = if pressed {
                (
                    mix(palette.control_hover, palette.foreground, 0.08),
                    mix(palette.border, palette.foreground, 0.14),
                )
            } else if hovered {
                (palette.control_hover, palette.border)
            } else {
                (palette.control, palette.border)
            };
            painter.rect_filled(rect, control_sm_radius(), fill);
            painter.rect_stroke(
                rect,
                control_sm_radius(),
                egui::Stroke::new(HAIRLINE, border),
                egui::StrokeKind::Inside,
            );
        } else if hovered || pressed {
            let fill = if pressed {
                mix(palette.accent, palette.foreground, 0.05)
            } else {
                palette.accent
            };
            painter.rect_filled(rect, control_sm_radius(), fill);
        }
        if response.has_focus() {
            common::focus_ring(painter, rect, control_sm_radius(), &palette);
        }
        let at = pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, palette.foreground);
        let mark = Rect::from_center_size(
            pos2(rect.right() - pad + 2.0 - caret / 2.0, rect.center().y),
            vec2(caret, caret),
        );
        icons::paint(
            painter,
            icons::CARET_DOWN,
            mark,
            palette.muted_foreground,
            false,
        );
    }
    response
}

/// What happened in the popup this frame.
#[derive(Default)]
struct Outcome {
    /// The ID of the option you picked.
    picked: Option<String>,
    /// Escape closed the popup.
    escaped: bool,
}

/// The popup's search field and options.
fn body(ui: &mut Ui, id: Id, search: &mut Search, parts: &Parts) -> Outcome {
    let palette = Palette::of(ui.ctx());
    let mut outcome = Outcome::default();
    // The keys the list answers to, taken before the field sees them, so
    // the keyboard stays in the field.
    let (down, up, enter, escape) = ui.input_mut(|input| {
        (
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
            input.consume_key(Modifiers::NONE, Key::Enter),
            input.consume_key(Modifiers::NONE, Key::Escape),
        )
    });
    outcome.escaped = escape;
    ui.spacing_mut().item_spacing.y = 0.0;
    let field_id = id.with("search");
    // The field sits 4 points further in than the rows, so its focus ring
    // stays clear of the popup's edge, as search's field does.
    let field = egui::Frame::new()
        .inner_margin(margin(SPACE_4))
        .show(ui, |ui| {
            ui.add(
                TextEdit::singleline(&mut search.query)
                    .id(field_id)
                    .hint_text(parts.search)
                    .margin(Margin {
                        left: 32,
                        right: 10,
                        top: 6,
                        bottom: 6,
                    })
                    .desired_width(f32::INFINITY),
            )
            .accessible_name(parts.search)
        })
        .inner;
    let glass = Rect::from_center_size(
        pos2(field.rect.left() + 16.0, field.rect.center().y),
        vec2(ICON_SMALL, ICON_SMALL),
    );
    icons::paint(
        ui.painter(),
        icons::SEARCH,
        glass,
        palette.foreground.gamma_multiply(0.5),
        false,
    );
    // The click that opened the popup lands on the button, which keeps the
    // keyboard for a frame, so the field asks until it has it.
    if search.opening {
        if field.has_focus() {
            search.opening = false;
        } else {
            field.request_focus();
        }
    }
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            field.id,
            EventFilter {
                tab: false,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: false,
            },
        );
    });
    if field.changed() {
        search.highlight = 0;
        search.offset = 0.0;
        search.reveal = true;
    }
    ui.add_space(SPACE_4);

    let (lines, options) = filter(parts.sections, &search.query);
    if options == 0 {
        ui.add_space(SPACE_6); // half-step: centers No results in a menu row
        ui.horizontal(|ui| {
            ui.add_space(SPACE_8);
            ui.label(
                egui::RichText::new("No results")
                    .size(SUPPORTING_SIZE)
                    .color(palette.muted_foreground),
            );
        });
        ui.add_space(SPACE_6); // half-step: centers No results in a menu row
        return outcome;
    }
    let last = options - 1;
    search.highlight = search.highlight.min(last);
    if down > 0 || up > 0 {
        search.highlight = (search.highlight + down).saturating_sub(up).min(last);
        search.reveal = true;
    }
    let highlighted = lines
        .iter()
        .position(|line| matches!(line, Line::Option { index, .. } if *index == search.highlight));
    if enter
        && let Some(Line::Option {
            section, option, ..
        }) = highlighted.map(|at| lines[at])
    {
        outcome.picked = Some(parts.sections[section].options[option].id.to_owned());
    }

    let mut area = ScrollArea::vertical()
        .id_salt(id.with("options"))
        .max_height(LIST_HEIGHT)
        .auto_shrink([false, true]);
    if std::mem::take(&mut search.reveal)
        && let Some(at) = highlighted
    {
        let view = (lines.len() as f32 * ROW).min(LIST_HEIGHT);
        // A section's first option shows its heading above it too.
        let above = at - usize::from(at > 0 && matches!(lines[at - 1], Line::Heading(_)));
        let top = above as f32 * ROW;
        let bottom = (at + 1) as f32 * ROW;
        let offset = if top < search.offset {
            top
        } else if bottom > search.offset + view {
            bottom - view
        } else {
            search.offset
        };
        area = area.vertical_scroll_offset(offset);
    }
    let mut active = None;
    let output = area.show_rows(ui, ROW, lines.len(), |ui, range| {
        let builder = UiBuilder::new()
            .accessibility_role(Role::ListBox)
            .accessibility_label(parts.label);
        ui.bounded_scope(builder, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut start = range.start;
            while start < range.end {
                let section = section_of(lines[start]);
                let end = (start..range.end)
                    .find(|&at| section_of(lines[at]) != section)
                    .unwrap_or(range.end);
                let heading = parts.sections[section].heading;
                let builder = UiBuilder::new()
                    .accessibility_role(Role::Group)
                    .accessibility_label(heading);
                ui.bounded_scope(builder, |ui| {
                    for &line in &lines[start..end] {
                        match line {
                            Line::Heading(_) => heading_row(ui, heading, &palette),
                            Line::Option { option, index, .. } => {
                                let choice = &parts.sections[section].options[option];
                                let row = Row {
                                    choice,
                                    chosen: Some(choice.id) == parts.chosen,
                                    highlighted: index == search.highlight,
                                };
                                let response = option_row(ui, id, &row, (section, option));
                                if row.highlighted {
                                    active = Some(response.id);
                                }
                                let moved =
                                    ui.input(|input| input.pointer.delta() != vec2(0.0, 0.0));
                                if response.hovered() && moved {
                                    search.highlight = index;
                                }
                                if response.clicked() {
                                    outcome.picked = Some(choice.id.to_owned());
                                }
                            }
                        }
                    }
                });
                start = end;
            }
        });
    });
    search.offset = output.state.clamped_offset().y;
    // Screen readers follow the highlight while the keyboard stays in the
    // field.
    if let Some(active) = active {
        ui.ctx().accesskit_node_builder(field.id, |builder| {
            builder.set_active_descendant(active.accesskit_id());
        });
    }
    outcome
}

fn section_of(line: Line) -> usize {
    match line {
        Line::Heading(section) | Line::Option { section, .. } => section,
    }
}

/// The rows left once `query` filters `sections`, and how many of them
/// are options. A section shows its heading above the options of it that
/// match, and doesn't show when none does.
fn filter(sections: &[Section], query: &str) -> (Vec<Line>, usize) {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut lines = Vec::new();
    let mut index = 0;
    for (at, section) in sections.iter().enumerate() {
        let heading = section.heading.to_lowercase();
        let mut first = true;
        for (option, choice) in section.options.iter().enumerate() {
            let matches = words.is_empty() || {
                let label = choice.label.to_lowercase();
                let detail = choice.detail.map(str::to_lowercase).unwrap_or_default();
                words.iter().all(|word| {
                    label.contains(word.as_str())
                        || detail.contains(word.as_str())
                        || heading.contains(word.as_str())
                })
            };
            if !matches {
                continue;
            }
            if std::mem::take(&mut first) {
                lines.push(Line::Heading(at));
            }
            lines.push(Line::Option {
                section: at,
                option,
                index,
            });
            index += 1;
        }
    }
    (lines, index)
}

/// A section's heading: supporting text in the muted color, low in its
/// row, so it sits with the options under it.
fn heading_row(ui: &mut Ui, heading: &str, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    if ui.is_rect_visible(rect) {
        let galley = line(
            ui,
            heading,
            font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
            rect.width() - 16.0,
        );
        paint(
            ui,
            galley,
            pos2(rect.left() + 8.0, rect.bottom() - 5.0),
            Align2::LEFT_BOTTOM,
            palette.muted_foreground,
        );
    }
}

struct Row<'a> {
    choice: &'a Choice<'a>,
    /// The picker's chosen option, which shows a check.
    chosen: bool,
    /// The option Return picks.
    highlighted: bool,
}

/// An option: its label, its detail dimmed after it, and a check when
/// it's the chosen one. It fills while highlighted.
fn option_row(ui: &mut Ui, picker: Id, row: &Row, at: (usize, usize)) -> Response {
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
    let response = ui.interact(rect, picker.with(("option", at)), Sense::click());
    let choice = row.choice;
    response
        .widget_info(|| WidgetInfo::selected(Role::ListBoxOption, true, row.chosen, choice.label));
    let detail = choice.detail.map(str::to_owned);
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_selected(row.chosen);
        if let Some(detail) = detail {
            builder.set_description(detail);
        }
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            control_radius(),
            mix(palette.accent, palette.foreground, 0.05),
        );
    } else if row.highlighted {
        ui.painter()
            .rect_filled(rect, control_radius(), palette.accent);
    }
    // Room for the check at the end.
    let inner = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top()),
        pos2(rect.right() - 32.0, rect.bottom()),
    );
    let body = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let label = line(ui, choice.label, body.clone(), inner.width());
    let label_width = label.size().x;
    paint(
        ui,
        label,
        pos2(inner.left(), inner.center().y),
        Align2::LEFT_CENTER,
        palette.foreground,
    );
    if let Some(detail) = choice.detail {
        let room = inner.width() - label_width - 6.0;
        if room > 24.0 {
            let galley = line(ui, detail, body, room);
            paint(
                ui,
                galley,
                pos2(inner.left() + label_width + 6.0, inner.center().y),
                Align2::LEFT_CENTER,
                palette.muted_foreground,
            );
        }
    }
    if row.chosen {
        let square = Rect::from_center_size(
            pos2(rect.right() - 16.0, rect.center().y),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(
            ui.painter(),
            icons::CHECK,
            square,
            palette.foreground,
            false,
        );
    }
    response
}

/// `text` on one line in `font`, cut short with an ellipsis past `width`.
fn line(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> Arc<Galley> {
    WidgetText::from(egui::RichText::new(text).font(font)).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        width.max(0.0),
        egui::TextStyle::Body,
    )
}

fn paint(ui: &Ui, galley: Arc<Galley>, at: Pos2, align: Align2, color: Color32) {
    let rect = align.anchor_size(at, galley.size());
    ui.painter().galley(rect.min, galley, color);
}
