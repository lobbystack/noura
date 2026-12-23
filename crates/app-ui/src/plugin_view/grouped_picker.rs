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
//!
//! In a composer the button reads as the whole choice, such as
//! "Provider / Model High": the provider dim, the model bright and the
//! choice input the picker holds, such as an effort, muted. The popup
//! opens upward and draws that choice as segments along its bottom. A
//! click on a model applies it and keeps the popup open so the effort can
//! follow, and the popup keeps its size while open, so no row moves under
//! the pointer when the segments come or go.

use std::sync::Arc;

use app_core::{App, Choice as InputChoice, Field, InputValue, PluginEvent, ViewKind, ViewNode};
use egui::{
    Align2, Color32, EventFilter, FontId, Galley, Id, Key, Margin, Modifiers, Popup,
    PopupCloseBehavior, PopupKind, Pos2, Rect, RectAlign, Response, ScrollArea, Sense, Stroke,
    TextEdit, TextWrapMode, Ui, UiBuilder, WidgetInfo, WidgetText,
    accesskit::{HasPopup, Role, Toggled},
    pos2, vec2,
};

use super::Kit;
use crate::theme::{
    HAIRLINE, ROW_HEIGHT, SPACE_2, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, control_radius,
    control_sm_radius, margin, popover_frame,
};
use crate::{
    common::{self, NodeBounds, mix},
    icons,
    theme::{BODY_SIZE, ICON_SMALL, ICON_XS, MENU_ROW, Palette, SUPPORTING_SIZE, Weight, font},
};

/// How wide the popup is, its frame included.
const WIDTH: f32 = 304.0;

/// How wide the popup is in a composer, its frame included, when the
/// window has room.
const COMPOSER_WIDTH: f32 = 360.0;

/// The tallest the options grow before they scroll.
const LIST_HEIGHT: f32 = 320.0;

/// Every row's height, a heading's included, so the list knows where
/// each row sits without drawing the rows above it.
const ROW: f32 = MENU_ROW;

/// A segment's height in the popup's bottom bar.
const SEGMENT: f32 = 24.0;

/// The bottom bar's height: the room above its line, the room under it
/// and the segments.
const BAR: f32 = SPACE_4 + SPACE_4 + SEGMENT;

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

/// The choice input a picker in a composer holds, such as an effort.
struct Extra<'a> {
    node: &'a str,
    label: &'a str,
    choices: &'a [InputChoice],
    /// The chosen option, a pick not yet drawn by the plugin included.
    chosen: Option<String>,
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
    /// In a composer, the height the list and the bar under it share,
    /// set as the popup first draws, so the popup keeps its size.
    room: Option<f32>,
    /// In a composer, where the keyboard goes when a key closes the
    /// popup: the message box if it had the keyboard as the popup opened,
    /// or else the button.
    back: Option<Id>,
}

/// A pick sent to the plugin that it hasn't answered yet, in egui's
/// memory. It shows until the plugin draws another value, or answers
/// without one because it refused the pick.
#[derive(Clone)]
struct Pending {
    drawn: Option<String>,
    picked: String,
}

/// The value to show for a control the plugin drew with `drawn`: a pick
/// it hasn't answered yet, or `drawn`.
fn pending(ui: &Ui, app: &App, key: Id, drawn: Option<&str>) -> Option<String> {
    let kept: Option<Pending> = ui.data(|data| data.get_temp(key));
    if let Some(kept) = kept {
        if kept.drawn.as_deref() == drawn && app.plugin_frame().is_working() {
            return Some(kept.picked);
        }
        ui.data_mut(|data| data.remove::<Pending>(key));
    }
    drawn.map(str::to_owned)
}

fn remember(ui: &Ui, key: Id, drawn: Option<&str>, picked: &str) {
    let kept = Pending {
        drawn: drawn.map(str::to_owned),
        picked: picked.to_owned(),
    };
    ui.data_mut(|data| data.insert_temp(key, kept));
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

/// Where a picker sits in a composer.
pub(super) struct Composed {
    /// The composer's message box.
    pub(super) text: Id,
    /// The message box had the keyboard as the frame began.
    pub(super) typing: bool,
    /// The widest the button may grow, so the send button keeps its
    /// place.
    pub(super) room: f32,
    /// The access menu beside it shrank to its icon, so the button shows
    /// the model alone.
    pub(super) terse: bool,
}

/// A grouped picker. In a side panel, its label starts the line and the
/// button ends it, as a choice input's setting does.
pub(super) fn grouped_picker(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    draw(ui, node, kit, None);
}

/// A grouped picker in a composer's row.
pub(super) fn in_composer(ui: &mut Ui, node: &ViewNode, kit: &mut Kit, composed: &Composed) {
    draw(ui, node, kit, Some(composed));
}

fn draw(ui: &mut Ui, node: &ViewNode, kit: &mut Kit, composed: Option<&Composed>) {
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
    let id = kit.id(&node.id);
    let extra = composed.and(node.children.first()).and_then(|child| {
        let ViewKind::Input {
            label,
            value: InputValue::Choice(drawn),
            choices,
        } = &child.kind
        else {
            return None;
        };
        Some(Extra {
            node: &child.id,
            label,
            choices,
            chosen: pending(ui, kit.app, id.with("extra-picked"), drawn.as_deref()),
        })
    });
    // Only a composer's picker stays open after a pick, so only it shows
    // a pick before the plugin draws it.
    let chosen_now = match composed {
        Some(_) => pending(ui, kit.app, id.with("picked"), chosen.as_deref()),
        None => chosen.clone(),
    };
    let parts = Parts {
        label,
        search,
        sections: &sections,
        chosen: chosen_now,
        drawn: chosen.as_deref(),
        extra,
    };
    if let Some(composed) = composed {
        picker(ui, node, &parts, kit, Some(composed));
        return;
    }
    if !kit.side {
        picker(ui, node, &parts, kit, None);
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
            picker(ui, node, &parts, kit, None);
        });
    });
}

/// What the picker draws.
struct Parts<'a> {
    label: &'a str,
    search: &'a str,
    sections: &'a [Section<'a>],
    /// The chosen option, a pick not yet drawn by the plugin included.
    chosen: Option<String>,
    /// The chosen option as the plugin drew it.
    drawn: Option<&'a str>,
    extra: Option<Extra<'a>>,
}

impl Parts<'_> {
    fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }

    /// The chosen option and the provider the composer's button shows
    /// before it: its detail, or else the heading of its section.
    fn current(&self) -> Option<(&Choice<'_>, &str)> {
        let chosen = self.chosen()?;
        let mut found = self.sections.iter().flat_map(|section| {
            section
                .options
                .iter()
                .filter(move |option| option.id == chosen)
                .map(move |option| (option, section.heading))
        });
        let (first, heading) = found.next()?;
        let detailed = std::iter::once((first, heading))
            .chain(found)
            .find_map(|(option, _)| option.detail);
        Some((first, detailed.unwrap_or(heading)))
    }

    /// The label of the chosen option of the choice the picker holds.
    fn extra_label(&self) -> Option<&str> {
        let extra = self.extra.as_ref()?;
        let chosen = extra.chosen.as_deref()?;
        extra
            .choices
            .iter()
            .find(|choice| choice.id == chosen)
            .map(|choice| choice.label.as_str())
    }
}

fn picker(ui: &mut Ui, node: &ViewNode, parts: &Parts, kit: &mut Kit, composed: Option<&Composed>) {
    let id = kit.id(&node.id);
    let mut state: Option<Search> = ui.data(|data| data.get_temp(id));
    kit.popup_open |= state.is_some();
    let current = parts.current();
    let response = match composed {
        Some(composed) => {
            let words = Words {
                provider: current.map(|(_, provider)| provider),
                model: current.map_or(parts.label, |(option, _)| option.label),
                extra: parts.extra_label(),
            };
            let (response, shortened) = composer_trigger(ui, &words, composed, state.is_some());
            let whole = words.whole();
            let value = current.is_some().then(|| whole.clone());
            speak(ui, &response, parts.label, value, state.is_some());
            if shortened && state.is_none() {
                response.on_hover_text(whole)
            } else {
                response
            }
        }
        None => {
            let text = current.map_or(parts.label, |(option, _)| option.label);
            let response = trigger(ui, text, kit.side);
            let value = current.map(|(option, _)| option.label.to_owned());
            speak(ui, &response, parts.label, value, state.is_some());
            response
        }
    };
    if response.clicked() {
        state = match state {
            Some(_) => None,
            None => Some(Search {
                opening: true,
                reveal: true,
                highlight: first_chosen(parts),
                back: composed.and_then(|composed| composed.typing.then_some(composed.text)),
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
    let (align, width) = match composed {
        Some(_) => (
            RectAlign::TOP_START,
            COMPOSER_WIDTH.min(ui.ctx().content_rect().width() - SPACE_16),
        ),
        None if kit.side => (RectAlign::BOTTOM_END, WIDTH),
        None => (RectAlign::BOTTOM_START, WIDTH),
    };
    let mut popup = Popup::from_response(&response)
        .id(id.with("popup"))
        .kind(PopupKind::Popup)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .style(crate::theme::menu_style)
        .frame(popover_frame(ui.ctx()))
        .align(align)
        .gap(SPACE_4)
        .width(width)
        .open_bool(&mut open)
        .accessible_name(parts.label.to_owned());
    if composed.is_some() {
        // It opens above the button, at the size it opened with.
        popup = popup.align_alternatives(&[]);
    }
    let above = response.rect.top() - SPACE_4 - ui.ctx().content_rect().top();
    popup.show(|ui| {
        // The frame's margin on each side.
        let inner = width - SPACE_8;
        ui.set_width(inner);
        let room = composed.map(|_| above);
        outcome = body(ui, id, &mut search, parts, room);
    });
    if outcome.escaped {
        open = false;
    }
    let mut keyed = outcome.escaped;
    if let Some(picked) = &outcome.picked {
        let again = parts.chosen() == Some(picked.as_str());
        if !again {
            kit.events.push(PluginEvent::Changed(Field {
                node: node.id.clone(),
                value: InputValue::Choice(Some(picked.clone())),
            }));
            if composed.is_some() {
                remember(ui, id.with("picked"), parts.drawn, picked);
            }
        }
        // In a composer, a click on another model keeps the popup open,
        // so the effort can follow.
        if composed.is_none() || again || outcome.entered {
            open = false;
            keyed |= composed.is_none() || outcome.entered;
        }
    }
    if let (Some(picked), Some(extra)) = (&outcome.extra, &parts.extra)
        && extra.chosen.as_deref() != Some(picked.as_str())
    {
        kit.events.push(PluginEvent::Changed(Field {
            node: extra.node.to_owned(),
            value: InputValue::Choice(Some(picked.clone())),
        }));
        let drawn = node.children.first().and_then(|child| match &child.kind {
            ViewKind::Input {
                value: InputValue::Choice(drawn),
                ..
            } => drawn.as_deref(),
            _ => None,
        });
        remember(ui, id.with("extra-picked"), drawn, picked);
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, search));
    } else {
        ui.data_mut(|data| data.remove::<Search>(id));
        if keyed {
            match search.back {
                Some(text) => ui.memory_mut(|memory| memory.request_focus(text)),
                None => response.request_focus(),
            }
        }
    }
}

/// The button's node for screen readers: a combo box named `label` whose
/// value reads the choice.
fn speak(ui: &Ui, response: &Response, label: &str, value: Option<String>, open: bool) {
    let expanded = open != response.clicked();
    let spoken = label.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_role(Role::ComboBox);
        builder.set_label(spoken);
        if let Some(value) = value {
            builder.set_value(value);
        }
        builder.set_has_popup(HasPopup::Listbox);
        builder.set_expanded(expanded);
    });
}

/// Where the chosen option first shows among all the options, or the
/// first option.
fn first_chosen(parts: &Parts) -> usize {
    parts
        .sections
        .iter()
        .flat_map(|section| &section.options)
        .position(|option| Some(option.id) == parts.chosen())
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

/// What the composer's button says: the provider, the model and the
/// picker's choice, such as an effort.
struct Words<'a> {
    provider: Option<&'a str>,
    model: &'a str,
    extra: Option<&'a str>,
}

impl Words<'_> {
    /// The whole choice in words, as screen readers and the tooltip read
    /// it.
    fn whole(&self) -> String {
        let mut whole = String::new();
        if let Some(provider) = self.provider {
            whole.push_str(provider);
            whole.push_str(" / ");
        }
        whole.push_str(self.model);
        if let Some(extra) = self.extra {
            whole.push(' ');
            whole.push_str(extra);
        }
        whole
    }
}

/// The composer button's text from its start, laid out to fit.
struct Fitted {
    provider: Option<(Arc<Galley>, Arc<Galley>)>,
    model: Arc<Galley>,
    extra: Option<Arc<Galley>>,
    /// Some of the words don't show.
    shortened: bool,
    width: f32,
}

/// The composer button's side paddings, the gap before the caret, and
/// the caret.
pub(super) const FRAME: f32 = SPACE_12 + SPACE_4 + ICON_XS + SPACE_8;

/// How far the model's name shortens before the access menu beside it
/// gives up its own words.
const SHORT_MODEL: f32 = 80.0;

/// The room on each side of the slash after the provider.
const SLASH_GAP: f32 = SPACE_6; // half-step: room around the slash

/// The room between the model and the choice after it.
const EXTRA_GAP: f32 = SPACE_6; // half-step: the choice sits close to its model

/// The least room the grouped picker `node` takes in a composer before
/// the access menu beside it shrinks to its icon.
pub(super) fn least(ui: &Ui, node: &ViewNode) -> f32 {
    let ViewKind::GroupedPicker {
        label,
        sections,
        chosen,
        ..
    } = &node.kind
    else {
        return 0.0;
    };
    let model = sections
        .iter()
        .flat_map(|section| &section.options)
        .find(|option| Some(&option.id) == chosen.as_ref())
        .map_or(label.as_str(), |option| option.label.as_str());
    let bright = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    FRAME
        + line(ui, model, bright, f32::INFINITY)
            .size()
            .x
            .min(SHORT_MODEL)
}

/// Lay `words` out in the room there is: the provider goes first when
/// they don't fit, then the choice, and then the model is cut short.
fn fit(ui: &Ui, words: &Words, composed: &Composed) -> Fitted {
    let room = composed.room;
    let quiet = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let bright = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let wide = |text: &str, font: &FontId| line(ui, text, font.clone(), f32::INFINITY);
    let provider = words
        .provider
        .map(|provider| (wide(provider, &quiet), wide("/", &quiet)));
    let provider_width = provider.as_ref().map_or(0.0, |(name, slash)| {
        name.size().x + SLASH_GAP + slash.size().x + SLASH_GAP
    });
    let extra = words.extra.map(|extra| wide(extra, &quiet));
    let extra_width = extra
        .as_ref()
        .map_or(0.0, |extra| EXTRA_GAP + extra.size().x);
    let model = wide(words.model, &bright);
    let model_width = model.size().x;
    let mut shown_provider = provider_width;
    let mut shown_extra = extra_width;
    if composed.terse || FRAME + shown_provider + model_width + shown_extra > room {
        shown_provider = 0.0;
    }
    if composed.terse || FRAME + model_width + shown_extra > room {
        shown_extra = 0.0;
    }
    let model_room = (room - FRAME - shown_provider - shown_extra).max(SPACE_16);
    let cut = model_width > model_room;
    let model = if cut {
        line(ui, words.model, bright, model_room)
    } else {
        model
    };
    let provider = provider.filter(|_| shown_provider > 0.0);
    let extra = extra.filter(|_| shown_extra > 0.0);
    let shortened = cut
        || (words.provider.is_some() && provider.is_none())
        || (words.extra.is_some() && extra.is_none());
    Fitted {
        width: FRAME + shown_provider + model.size().x + shown_extra,
        provider,
        model,
        extra,
        shortened,
    }
}

/// A ghost button `width` wide in a composer's row. It fills on hover, and
/// while its popup is `open` as when pressed.
pub(super) fn composer_button(ui: &mut Ui, width: f32, open: bool) -> (Rect, Response) {
    let palette = Palette::of(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if open || response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                control_sm_radius(),
                mix(palette.accent, palette.foreground, 0.05),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, control_sm_radius(), palette.accent);
        }
        if response.has_focus() {
            common::focus_ring(painter, rect, control_sm_radius(), &palette);
        }
    }
    (rect, response)
}

/// The composer's model button: the provider dim, a dimmer slash, the
/// model bright and the choice muted, then a caret.
/// Returns its response and whether some of the words don't show.
fn composer_trigger(
    ui: &mut Ui,
    words: &Words,
    composed: &Composed,
    open: bool,
) -> (Response, bool) {
    let palette = Palette::of(ui.ctx());
    let fitted = fit(ui, words, composed);
    let shortened = fitted.shortened;
    let (rect, response) = composer_button(ui, fitted.width, open);
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, words.model));
    if !ui.is_rect_visible(rect) {
        return (response, shortened);
    }
    let painter = ui.painter();
    let middle = rect.center().y;
    let mut x = rect.left() + SPACE_12;
    let mut put = |galley: Arc<Galley>, color: Color32, after: f32| {
        let width = galley.size().x;
        painter.galley(pos2(x, middle - galley.size().y / 2.0), galley, color);
        x += width + after;
    };
    if let Some((name, slash)) = fitted.provider {
        put(name, palette.muted_foreground, SLASH_GAP);
        put(
            slash,
            mix(palette.muted_foreground, palette.surface, 0.45),
            SLASH_GAP,
        );
    }
    put(fitted.model, palette.foreground, EXTRA_GAP);
    if let Some(extra) = fitted.extra {
        put(extra, palette.muted_foreground, 0.0);
    }
    let mark = Rect::from_center_size(
        pos2(rect.right() - SPACE_8 - ICON_XS / 2.0, middle),
        vec2(ICON_XS, ICON_XS),
    );
    icons::paint(
        painter,
        icons::CARET_DOWN,
        mark,
        palette.muted_foreground,
        false,
    );
    (response, shortened)
}

/// What happened in the popup this frame.
#[derive(Default)]
struct Outcome {
    /// The ID of the option you picked.
    picked: Option<String>,
    /// Return picked it.
    entered: bool,
    /// The option you picked of the choice the picker holds.
    extra: Option<String>,
    /// Escape closed the popup.
    escaped: bool,
}

/// The popup's search field and options, and in a composer the bar of
/// the picker's choice under them. `above`, in a composer, is the room
/// over the button the popup must fit in.
fn body(ui: &mut Ui, id: Id, search: &mut Search, parts: &Parts, above: Option<f32>) -> Outcome {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let mut outcome = Outcome::default();
    // The keys the list answers to, taken before the field sees them, so
    // the keyboard stays in the field. Left and Right step the choice
    // while the field is empty.
    let steps = parts.extra.is_some() && search.query.is_empty();
    let (down, up, enter, escape, left, right) = ui.input_mut(|input| {
        let mut sideways = |key| {
            if steps {
                input.count_and_consume_key(Modifiers::NONE, key)
            } else {
                0
            }
        };
        let (left, right) = (sideways(Key::ArrowLeft), sideways(Key::ArrowRight));
        (
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
            input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
            input.consume_key(Modifiers::NONE, Key::Enter),
            input.consume_key(Modifiers::NONE, Key::Escape),
            left,
            right,
        )
    });
    outcome.escaped = escape;
    if let Some(extra) = &parts.extra
        && (left > 0 || right > 0)
        && !extra.choices.is_empty()
    {
        let last = extra.choices.len() - 1;
        let at = extra
            .chosen
            .as_deref()
            .and_then(|chosen| extra.choices.iter().position(|choice| choice.id == chosen));
        let to = match at {
            Some(at) => (at + right).saturating_sub(left).min(last),
            None if right > 0 => 0,
            None => last,
        };
        outcome.extra = Some(extra.choices[to].id.clone());
    }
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
        });
    let field_height = field.response.rect.height();
    let field = field.inner;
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
    let bar = parts
        .extra
        .as_ref()
        .is_some_and(|extra| !extra.choices.is_empty());
    // In a composer the list and the bar share the room the popup opened
    // with: as tall as the rows, at most the list's height, and no taller
    // than fits above the button.
    let list_height = above.map(|above| {
        let room = *search.room.get_or_insert_with(|| {
            let chrome = SPACE_8 + HAIRLINE * 2.0 + field_height + SPACE_4 + SPACE_8;
            let fits = (above - chrome - if bar { BAR } else { 0.0 }).max(ROW * 2.0);
            let rows = (lines.len().max(1) as f32 * ROW).min(LIST_HEIGHT).min(fits);
            rows + if bar { BAR } else { 0.0 }
        });
        (room - if bar { BAR } else { 0.0 }).max(ROW)
    });
    let view = list_height.unwrap_or_else(|| (lines.len() as f32 * ROW).min(LIST_HEIGHT));
    if options == 0 {
        let top = ui.cursor().top();
        ui.add_space(SPACE_6); // half-step: centers No results in a menu row
        ui.horizontal(|ui| {
            ui.add_space(SPACE_8);
            ui.label(
                egui::RichText::new(lang.pick("No results", "Aucun résultat", "Sin resultados"))
                    .size(SUPPORTING_SIZE)
                    .color(palette.muted_foreground),
            );
        });
        ui.add_space(SPACE_6); // half-step: centers No results in a menu row
        if let Some(height) = list_height {
            let used = ui.cursor().top() - top;
            ui.add_space((height - used).max(0.0));
        }
    } else {
        let last = options - 1;
        search.highlight = search.highlight.min(last);
        if down > 0 || up > 0 {
            search.highlight = (search.highlight + down).saturating_sub(up).min(last);
            search.reveal = true;
        }
        let highlighted = lines.iter().position(
            |line| matches!(line, Line::Option { index, .. } if *index == search.highlight),
        );
        if enter
            && let Some(Line::Option {
                section, option, ..
            }) = highlighted.map(|at| lines[at])
        {
            outcome.picked = Some(parts.sections[section].options[option].id.to_owned());
            outcome.entered = true;
        }
        let mut area = ScrollArea::vertical()
            .id_salt(id.with("options"))
            .max_height(view);
        area = match list_height {
            Some(height) => area.min_scrolled_height(height).auto_shrink([false, false]),
            None => area.auto_shrink([false, true]),
        };
        if std::mem::take(&mut search.reveal)
            && let Some(at) = highlighted
        {
            let view = view.min(lines.len() as f32 * ROW);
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
                                        chosen: Some(choice.id) == parts.chosen(),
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
        // Screen readers follow the highlight while the keyboard stays in
        // the field.
        if let Some(active) = active {
            ui.ctx().accesskit_node_builder(field.id, |builder| {
                builder.set_active_descendant(active.accesskit_id());
            });
        }
    }
    if let Some(extra) = parts.extra.as_ref().filter(|_| bar)
        && let Some(picked) = segments(ui, id, extra, &palette)
    {
        outcome.extra = Some(picked);
    }
    outcome
}

/// The picker's choice as a row of segments under a line across the
/// popup. Returns the option clicked.
fn segments(ui: &mut Ui, id: Id, extra: &Extra, palette: &Palette) -> Option<String> {
    ui.add_space(SPACE_4);
    // The line runs to the popup's edges, through the frame's margin.
    let edge = ui.max_rect().expand2(vec2(SPACE_4, 0.0));
    ui.painter().hline(
        edge.x_range(),
        ui.cursor().top(),
        Stroke::new(HAIRLINE, palette.border),
    );
    ui.add_space(SPACE_4);
    let builder = UiBuilder::new()
        .accessibility_role(Role::RadioGroup)
        .accessibility_label(extra.label);
    let mut picked = None;
    ui.bounded_scope(builder, |ui| {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), SEGMENT), Sense::hover());
        let count = extra.choices.len() as f32;
        let gap = SPACE_2; // half-step: segments sit close, as one control
        let text = font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium);
        let words: Vec<f32> = extra
            .choices
            .iter()
            .map(|choice| {
                line(ui, &choice.label, text.clone(), f32::INFINITY)
                    .size()
                    .x
            })
            .collect();
        let widths = segment_widths(&words, row.width() - gap * (count - 1.0));
        let mut left = row.left();
        for (at, choice) in extra.choices.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(left, row.top()), vec2(widths[at], SEGMENT));
            left += widths[at] + gap;
            let response = ui.interact(rect, id.with(("segment", at)), Sense::click());
            let checked = extra.chosen.as_deref() == Some(choice.id.as_str());
            response.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, checked, &choice.label)
            });
            ui.ctx().accesskit_node_builder(response.id, |builder| {
                builder.set_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                });
            });
            if response.clicked() {
                picked = Some(choice.id.clone());
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let painter = ui.painter();
            let radius = control_sm_radius();
            if checked || response.is_pointer_button_down_on() {
                let fill = mix(palette.accent, palette.foreground, 0.06);
                painter.rect_filled(rect, radius, fill);
            } else if response.hovered() {
                painter.rect_filled(rect, radius, palette.accent);
            }
            if response.has_focus() {
                common::focus_ring(painter, rect, radius, palette);
            }
            let color = if checked {
                palette.foreground
            } else {
                palette.muted_foreground
            };
            let galley = line(ui, &choice.label, text.clone(), rect.width() - SPACE_8);
            paint(ui, galley, rect.center(), Align2::CENTER_CENTER, color);
        }
    });
    picked
}

/// How wide each segment of a row `room` wide is, for labels `words` wide:
/// all the same, or when a label doesn't fit in that, as wide as each label
/// needs with the rest shared out.
fn segment_widths(words: &[f32], room: f32) -> Vec<f32> {
    let count = words.len() as f32;
    let same = room / count;
    let spare = (room - words.iter().sum::<f32>()) / count;
    let fits = words.iter().all(|word| word + SPACE_8 <= same);
    if fits || spare < SPACE_8 {
        return vec![same; words.len()];
    }
    words.iter().map(|word| word + spare).collect()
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
pub(super) fn line(ui: &Ui, text: &str, font: egui::FontId, width: f32) -> Arc<Galley> {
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

#[cfg(test)]
pub(super) mod tests;
