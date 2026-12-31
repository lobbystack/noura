//! Compact controls a details pane lines up: text edited in place, a date
//! picker and a picker, as a task's title, notes, due date, status and
//! priority use.
//!
//! Editable text reads as plain text until you click or tab into it, a
//! line after its icon, as a chip shows its mark. A title, a line, a body
//! or an add field sends its text when you leave it; a title and a line
//! also send on Return, and an add field empties itself and keeps the
//! keyboard on Return. Escape puts back what the plugin drew. What you type
//! stays until the plugin draws another value, so a plugin that ignores a
//! change doesn't wipe your typing.
//!
//! The date picker and the picker are small buttons that show their value
//! and open a popup: a month with Today, Tomorrow and Next week, or a menu
//! of the options with a check by the chosen one. A pick sends `changed`.

use app_core::{
    ChipIcon, EditableStyle, Field, InputValue, PickerOption, PluginEvent, PluginIcon, ViewKind,
    ViewNode,
};
use egui::{
    Align2, Color32, FontId, Frame, Id, Key, Margin, Modifiers, PopupCloseBehavior, PopupKind,
    Rect, Response, Sense, Shape, Stroke, StrokeKind, TextEdit, TextWrapMode, Ui, Vec2, WidgetInfo,
    WidgetText,
    accesskit::{HasPopup, Role},
    pos2,
    text::CCursorRange,
    text_edit::TextEditState,
    vec2,
};
use jiff::{ToSpan, civil::Date};

use super::{
    Kit,
    text_links::{self, TextLinks},
};
use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_6, SPACE_8, control_radius, control_sm_radius, margin_xy, pill,
};
use crate::{
    common::{self, mix},
    dates::DateNames,
    icons,
    kit::{Button, Popover, Size, Variant},
    theme::{
        BODY_SIZE, ICON_SMALL, ICON_XS, Palette, SUBHEADING_SIZE, SUPPORTING_SIZE, Weight, font,
        plugin_color,
    },
};

/// What editable text remembers between frames, in egui's memory under
/// its ID.
#[derive(Clone)]
struct Draft {
    /// The value the plugin drew when this text began, which it takes the
    /// place of. While you type, the plugin may draw another one: your text
    /// stays, and what you typed it over still tells whether that changed.
    drawn: String,
    text: String,
    /// You typed text that the plugin hasn't had. Text it had and couldn't
    /// save counts again once you come back to it.
    typed: bool,
    /// The text the plugin got last. When it draws that, you type on over it.
    gave: Option<String>,
    /// Whether the plugin drew it with `focus` last time, so only a new
    /// `focus` takes the keyboard.
    focus: bool,
    /// The pass that drew it last, which tells whether it was on screen
    /// until now or shows again, as in a popover you reopen.
    pass: u64,
    /// How often the plugin had drawn the view by that pass.
    redraws: u64,
    /// The text the plugin got since the keyboard last came here.
    sent: Option<Sent>,
}

#[derive(Clone)]
struct Sent {
    text: String,
    /// How many times you had done something besides typing by then.
    acts: u64,
    /// How often the plugin had drawn the view when you next did.
    left: Option<u64>,
}

/// Text you edit in place, drawn as `style` says, a line after `icon`.
pub(super) fn editable(
    ui: &mut Ui,
    node: &ViewNode,
    (label, value, style, focus, icon): (&str, &str, EditableStyle, bool, Option<PluginIcon>),
    kit: &mut Kit,
) {
    let icon = icon
        .filter(|_| style == EditableStyle::Line)
        .map(super::heading::icon);
    let id = kit.id(&node.id);
    let mut held: Option<Draft> = ui.data(|data| data.get_temp(id));
    let pass = ui.ctx().cumulative_pass_nr();
    let typing = Typing::id(kit.window);
    if let Some(draft) = &mut held
        && Typing::is_in(ui, typing, id)
        && !kit
            .app
            .holds_plugin_text(&kit.place.plugin_place(), &node.id)
    {
        // It went to the plugin with the window that was about to close.
        if style == EditableStyle::Add {
            draft.text.clear();
            draft.typed = false;
        } else {
            draft.given(kit.acts);
        }
        ui.data_mut(|data| data.remove::<Typing>(typing));
    }
    let over = held.as_mut().is_some_and(|draft| {
        draft.is_over(&node.id, kit, pass) || draft.was_saved(node, kit, pass)
    });
    // Text that asks for the keyboard and wasn't on screen starts over.
    let mut held = held.filter(|draft| !focus || draft.pass + 1 >= pass);
    let take_focus = focus && !held.as_ref().is_some_and(|draft| draft.focus);
    let field_id = id.with("text");
    let focused = ui.memory(|memory| memory.has_focus(field_id));
    if let Some(draft) = &mut held
        && draft.typed
        && draft.gave.as_deref().map(str::trim) == Some(value.trim())
    {
        value.clone_into(&mut draft.drawn);
    }
    let stays = |draft: &Draft| draft.drawn == value || (focused && draft.is_unsent(style));
    if let Some(draft) = &held
        && draft.text != value
        && (!stays(draft) || over)
    {
        // The plugin shows other text, maybe another object's, so undo must
        // not bring back what you typed over the text before it.
        if let Some(mut state) = TextEditState::load(ui.ctx(), field_id) {
            state.clear_undoer();
            state.store(ui.ctx(), field_id);
        }
    }
    let mut draft = held
        .filter(|draft| stays(draft) && !over)
        .unwrap_or_else(|| Draft {
            drawn: value.to_owned(),
            text: value.to_owned(),
            typed: false,
            gave: None,
            focus,
            pass,
            redraws: kit.redraws,
            sent: None,
        });
    draft.focus = focus;
    draft.pass = pass;
    draft.redraws = kit.redraws;
    let palette = Palette::of(ui.ctx());
    // The fill goes under the text, so it takes its place before the field.
    let fill = ui.painter().add(Shape::Noop);
    // Only a body shows its links as links: a title or a name is one.
    let links = (style == EditableStyle::Body && draft.text.contains("[[")).then(|| {
        let targets = kit.app.plugin_links(&kit.place.plugin_place(), &node.id);
        let editing = ui.memory(|memory| memory.has_focus(field_id));
        TextLinks::new(&draft.text, targets, editing)
    });
    let mut layouter = links.as_ref().map(|links| {
        |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| links.layout(ui, text.as_str(), width)
    });
    // Beside chips, a line is as tall as they are.
    let line = if kit.in_row {
        let row = ui.fonts_mut(|fonts| fonts.row_height(&FontId::proportional(BODY_SIZE)));
        ((CHIP_HEIGHT - row) / 2.0).floor().max(0.0) as i8
    } else {
        4
    };
    let (field, margin) = match style {
        EditableStyle::Title => {
            // kit-ok: custom inline editor with layouter and link hit-testing
            let edit = TextEdit::singleline(&mut draft.text).font(font(
                ui.ctx(),
                SUBHEADING_SIZE,
                Weight::Semibold,
            ));
            let edit = if kit.side {
                edit.align(egui::Align2::CENTER_CENTER)
            } else {
                edit
            };
            (
                edit,
                margin_xy(TEXT_INSET, SPACE_4), // half-step: a title field's padding
            )
        }
        EditableStyle::Line => (
            // kit-ok: custom inline editor with layouter and link hit-testing
            TextEdit::singleline(&mut draft.text).font(FontId::proportional(BODY_SIZE)),
            // Its icon sits where a chip's mark does, and its text where a
            // chip's text starts.
            Margin {
                left: if icon.is_some() { 28 } else { 6 },
                right: 6,
                top: line,
                bottom: line,
            },
        ),
        EditableStyle::Body => (
            // kit-ok: custom inline editor with layouter and link hit-testing
            TextEdit::multiline(&mut draft.text)
                .align(Align2::LEFT_TOP)
                .font(FontId::proportional(BODY_SIZE))
                .desired_rows(3)
                .lock_focus(false),
            margin_xy(TEXT_INSET, SPACE_6), // half-step: a body field's padding
        ),
        EditableStyle::Add => (
            // kit-ok: custom inline editor with layouter and link hit-testing
            TextEdit::singleline(&mut draft.text).font(FontId::proportional(BODY_SIZE)),
            Margin {
                left: 32,
                right: 12,
                top: 8,
                bottom: 8,
            },
        ),
    };
    let field = field
        .id(field_id)
        .frame(Frame::NONE.inner_margin(margin))
        .hint_text(label)
        .desired_width(f32::INFINITY);
    let field = match &mut layouter {
        Some(layouter) => field.layouter(layouter),
        None => field,
    };
    let saved_interact_y = (style == EditableStyle::Line && kit.in_row)
        .then(|| std::mem::replace(&mut ui.spacing_mut().interact_size.y, CHIP_HEIGHT));
    let mut output = field.show(ui);
    if let Some(prev) = saved_interact_y {
        ui.spacing_mut().interact_size.y = prev;
    }
    // A title that takes the keyboard is selected, so typing replaces it.
    if take_focus && style == EditableStyle::Title {
        let all = CCursorRange::select_all(&output.galley);
        output.state.cursor.set_char_range(Some(all));
        output.state.store(ui.ctx(), field_id);
    }
    let response = output.response.response.accessible_name(label);
    if let Some(links) = &links {
        let missing = kit.app.lang().pick(
            "No file matches this link.",
            "Aucun fichier ne correspond à ce lien.",
            "Ningún archivo coincide con este enlace.",
        );
        let drawn = (&*output.galley, output.galley_pos);
        if let Some(followed) = links.interact(ui, &response, &draft.text, drawn, missing) {
            let place = kit.place.plugin_place();
            if let Some(url) = text_links::follow(kit.app, &place, &node.id, &followed) {
                kit.link_to_confirm = Some(url);
            }
        }
    }
    if take_focus {
        response.request_focus();
    }
    let rect = response.rect;
    let shape = match style {
        EditableStyle::Add if response.has_focus() => Shape::Rect(egui::epaint::RectShape::new(
            rect,
            control_radius(),
            palette.muted,
            Stroke::new(HAIRLINE, palette.brand),
            StrokeKind::Inside,
        )),
        EditableStyle::Add if response.hovered() => Shape::Rect(egui::epaint::RectShape::new(
            rect,
            control_radius(),
            palette.control_hover,
            Stroke::new(HAIRLINE, palette.border),
            StrokeKind::Inside,
        )),
        EditableStyle::Add => Shape::rect_filled(rect, control_radius(), palette.muted),
        _ if response.has_focus() => Shape::rect_stroke(
            rect,
            control_sm_radius(),
            Stroke::new(HAIRLINE, palette.ring),
            StrokeKind::Inside,
        ),
        _ if response.hovered() => Shape::rect_filled(rect, control_sm_radius(), palette.accent),
        _ => Shape::Noop,
    };
    ui.painter().set(fill, shape);
    if style == EditableStyle::Add {
        let icon = Rect::from_center_size(
            pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(ICON_SMALL),
        );
        icons::paint(
            ui.painter(),
            icons::PLUS,
            icon,
            palette.muted_foreground,
            false,
        );
    }
    if let Some(icon) = icon {
        // Muted while the line is empty, as a chip's mark is without a
        // value.
        let color = if draft.text.is_empty() {
            palette.muted_foreground
        } else {
            palette.foreground
        };
        let square = Rect::from_center_size(
            pos2(rect.left() + 15.0, rect.center().y),
            Vec2::splat(ICON_SMALL),
        );
        icons::paint(ui.painter(), icon, square, color, false);
    }
    if response.gained_focus() || response.changed() {
        draft.sent = None;
        draft.typed |= response.changed() || !kit.app.plugin_frame().is_working();
    }
    let escaped = ui.input(|input| input.key_pressed(Key::Escape));
    if response.lost_focus() {
        // Escape puts the text back, and the field takes the key, so it
        // doesn't also close the popover around it.
        if escaped {
            ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        }
        let sent = match style {
            _ if escaped && style != EditableStyle::Add => {
                value.clone_into(&mut draft.drawn);
                value.clone_into(&mut draft.text);
                None
            }
            EditableStyle::Add if escaped => {
                draft.text.clear();
                draft.typed = false;
                None
            }
            EditableStyle::Add => {
                let entered = ui.input(|input| input.key_pressed(Key::Enter));
                let text = draft.text.trim().to_owned();
                draft.text.clear();
                draft.typed = false;
                if entered {
                    // The keyboard stays for the next one.
                    response.request_focus();
                }
                (!text.is_empty()).then_some(InputValue::Text(text))
            }
            _ => draft.leave(style, kit),
        };
        if sent.is_some() && style != EditableStyle::Add {
            kit.overs.push((node.id.clone(), draft.drawn.clone()));
        }
        if let Some(value) = sent {
            kit.events.push(PluginEvent::Changed(Field {
                node: node.id.clone(),
                value,
            }));
        }
    }
    // `Response::has_focus` is false while another app is in front, where you
    // may change the file or quit Noura.
    let focused = ui.memory(|memory| memory.has_focus(field_id));
    Typing::note(ui, kit, node, &draft, focused);
    ui.data_mut(|data| data.insert_temp(id, draft));
}

/// The field you're typing in, in egui's memory, while the app holds text of
/// it that its plugin doesn't have. Only a field that is one object's.
#[derive(Clone, Copy)]
struct Typing {
    /// Where its draft is.
    draft: Id,
    /// The pass that drew it last.
    pass: u64,
    /// Whether sending the text clears the field, as an add field does.
    clears: bool,
}

impl Typing {
    fn id(window: Id) -> Id {
        window.with("plugin-typing")
    }

    /// Have the app hold what the field `node` sends if you leave it now,
    /// while it has the keyboard as `focused` says, for when it goes away
    /// before you do.
    fn note(ui: &Ui, kit: &mut Kit, node: &ViewNode, draft: &Draft, focused: bool) {
        let app_core::ViewKind::Editable { style, .. } = &node.kind else {
            return;
        };
        let (slot, id) = (Self::id(kit.window), kit.id(&node.id));
        let place = kit.place.plugin_place();
        // Any other field stands for what the plugin shows, which may be
        // another object by the time the text arrives.
        let own = kit.is_one_object(&node.id);
        let sends = (focused && own && !draft.is_sent())
            .then(|| left(*style, &mut draft.text.clone(), &draft.drawn))
            .flatten();
        if let Some(sends) = sends {
            let field = Field {
                node: node.id.clone(),
                value: sends,
            };
            let clears = *style == EditableStyle::Add;
            let over = (!clears).then_some(draft.drawn.as_str());
            kit.app.hold_plugin_text(&place, field, over);
            let pass = draft.pass;
            ui.data_mut(|data| {
                data.insert_temp(
                    slot,
                    Self {
                        draft: id,
                        pass,
                        clears,
                    },
                )
            });
        } else if Self::is_in(ui, slot, id) {
            // Text that goes now leaves the app's hold as it's sent.
            kit.app.drop_plugin_text(&place, &node.id);
            ui.data_mut(|data| data.remove::<Self>(slot));
        }
    }

    /// Whether the field with the draft `id` is the one in `slot`.
    fn is_in(ui: &Ui, slot: Id, id: Id) -> bool {
        ui.data(|data| data.get_temp::<Self>(slot))
            .is_some_and(|typing| typing.draft == id)
    }
}

/// Whether the field you were typing in, in the window with the salt
/// `window`, isn't in this pass, so its text goes to the plugin now: you left
/// its page, or the plugin took it away. You had done something besides
/// typing `acts` times.
pub(super) fn typing_left(ctx: &egui::Context, window: Id, acts: u64) -> bool {
    let slot = Typing::id(window);
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        let left: Option<Typing> = data
            .get_temp(slot)
            .filter(|typing: &Typing| typing.pass != pass);
        let Some(typing) = left else {
            return false;
        };
        data.remove::<Typing>(slot);
        if let Some(mut draft) = data.get_temp::<Draft>(typing.draft) {
            if typing.clears {
                draft.text.clear();
                draft.typed = false;
            } else {
                draft.given(acts);
            }
            data.insert_temp(typing.draft, draft);
        }
        true
    })
}

impl Draft {
    /// What the field sends as you leave it. Once: a field says it lost the
    /// keyboard for two frames, and by the second one the plugin may show
    /// another object there, which must not get the text.
    fn leave(&mut self, style: EditableStyle, kit: &Kit) -> Option<InputValue> {
        let sends = left(style, &mut self.text, &self.drawn)?;
        if self.is_sent() {
            return None;
        }
        if style == EditableStyle::Add {
            self.text.clear();
            self.typed = false;
        } else {
            self.given(kit.acts);
        }
        Some(sends)
    }

    /// Whether you typed text here that the plugin doesn't have.
    fn is_unsent(&self, style: EditableStyle) -> bool {
        self.typed && left(style, &mut self.text.clone(), &self.drawn).is_some()
    }

    /// Whether the plugin has the text as it is.
    fn is_sent(&self) -> bool {
        self.sent
            .as_ref()
            .is_some_and(|sent| sent.text == self.text)
    }

    /// Note that the plugin gets the text as it is, after you did something
    /// besides typing `acts` times.
    fn given(&mut self, acts: u64) {
        self.typed = false;
        self.gave = Some(self.text.clone());
        self.sent = Some(Sent {
            text: self.text.clone(),
            acts,
            left: None,
        });
    }

    /// Whether the plugin saved the text before the field left the screen. If
    /// it shows the text from before again, someone put that one back.
    fn was_saved(&self, node: &ViewNode, kit: &Kit, pass: u64) -> bool {
        let place = kit.place.plugin_place();
        !self.typed
            && self.pass + 1 < pass
            && self.gave.as_ref() == Some(&self.text)
            && kit.app.saved_plugin_text(&place, &node.id, &self.text)
    }

    /// Whether the plugin has the text and the view moved on since: you did
    /// something else and the plugin drew the view again, or the field went
    /// away. The field may stand for another object now, even one whose text
    /// is the same as the first one's was, so it shows what the plugin drew.
    ///
    /// Never for a field that is one object's only, by its ID `node` or its
    /// panel: when the plugin still draws the text from before, it couldn't
    /// save yours, which stays for you to try again.
    fn is_over(&mut self, node: &str, kit: &Kit, pass: u64) -> bool {
        let Some(sent) = &mut self.sent else {
            return false;
        };
        if kit.is_one_object(node) {
            return false;
        }
        if sent.left.is_none() && kit.acts > sent.acts {
            sent.left = Some(self.redraws);
        }
        self.pass + 1 < pass || sent.left.is_some_and(|redraws| redraws != kit.redraws)
    }
}

/// What a title, a line or a body sends when you leave it holding `text`,
/// tidied as it keeps it, after the plugin drew `value`.
fn left(style: EditableStyle, text: &mut String, value: &str) -> Option<InputValue> {
    match style {
        EditableStyle::Title => {
            let trimmed = text.trim().to_owned();
            if trimmed.is_empty() {
                // A title of only spaces names nothing, so the old one
                // comes back.
                value.clone_into(text);
                None
            } else {
                text.clone_from(&trimmed);
                (trimmed != value).then_some(InputValue::Text(trimmed))
            }
        }
        EditableStyle::Line => {
            let trimmed = text.trim().to_owned();
            text.clone_from(&trimmed);
            (trimmed != value).then_some(InputValue::Text(trimmed))
        }
        EditableStyle::Body => (*text != value).then(|| InputValue::Multiline(text.clone())),
        EditableStyle::Add => {
            let trimmed = text.trim().to_owned();
            (!trimmed.is_empty()).then_some(InputValue::Text(trimmed))
        }
    }
}

/// The change the editable text `node` would send if you left it now,
/// while it has the keyboard, as when a click outside closes the popover
/// it sits in before it can. With it, the text you typed it over, when the
/// field replaces existing text.
pub(super) fn pending(
    ui: &Ui,
    node: &ViewNode,
    kit: &Kit,
    leaving: bool,
) -> Option<(PluginEvent, Option<String>)> {
    let app_core::ViewKind::Editable { value, style, .. } = &node.kind else {
        return None;
    };
    if !leaving && kit.is_one_object(&node.id) {
        // The app holds it.
        return None;
    }
    let id = kit.id(&node.id);
    if !ui.memory(|memory| memory.has_focus(id.with("text"))) {
        return None;
    }
    let mut draft: Draft = ui.data(|data| data.get_temp(id))?;
    if draft.drawn != *value && !draft.is_unsent(*style) {
        return None;
    }
    let value = draft.leave(*style, kit)?;
    let over = (*style != EditableStyle::Add).then(|| draft.drawn.clone());
    if leaving {
        ui.data_mut(|data| data.insert_temp(id, draft));
    }
    let node = node.id.clone();
    Some((PluginEvent::Changed(Field { node, value }), over))
}

/// What a small button that opens a popup shows before its text.
enum Mark {
    Icon(icons::Icon),
    /// A flag in this color.
    Flag(Color32),
}

/// How tall a chip is.
pub(super) const CHIP_HEIGHT: f32 = 28.0;

/// How far a chip's text starts after its flag does.
pub(super) const CHIP_LEAD: f32 = 20.0;

/// How far text you edit in place, such as a title, starts from its field's
/// edge.
pub(super) const TEXT_INSET: f32 = SPACE_6; // half-step: aligns inline editable text with chip text inset

/// How far a chip's mark or text sits from the chip's own edge.
pub(super) const CHIP_INSET: f32 = crate::theme::SPACE_8;

/// Map a plugin `ChipIcon` to its Heroicon.
fn chip_icon(icon: ChipIcon) -> icons::Icon {
    match icon {
        ChipIcon::Repeat => icons::ARROWS_CLOCKWISE,
        ChipIcon::Reminder => icons::BELL,
        ChipIcon::Clock => icons::CLOCK,
    }
}

/// Trailing compact indicator mark size inside a chip.
const CHIP_MARK: f32 = 13.0;
const CHIP_MARK_GAP: f32 = crate::theme::SPACE_4;

/// A small button that shows `text`, muted while it stands for no value,
/// after `mark`, with optional trailing icons and a caret when it opens a menu.
fn chip(ui: &mut Ui, mark: Option<&Mark>, text: &str, muted: bool, caret: bool) -> Response {
    chip_with_marks(ui, mark, text, &[], muted, caret)
}

fn chip_with_marks(
    ui: &mut Ui,
    mark: Option<&Mark>,
    text: &str,
    marks: &[icons::Icon],
    muted: bool,
    caret: bool,
) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    let lead = if mark.is_some() { CHIP_LEAD } else { 0.0 };
    let extra = if marks.is_empty() {
        0.0
    } else {
        6.0 + marks.len() as f32 * CHIP_MARK
            + (marks.len().saturating_sub(1)) as f32 * CHIP_MARK_GAP
    };
    let trail = if caret { 16.0 } else { 0.0 };
    let size = vec2(
        8.0 + lead + galley.size().x + extra + trail + 8.0,
        CHIP_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                control_sm_radius(),
                mix(palette.accent, palette.foreground, 0.04),
            );
        } else if response.hovered() || (response.has_focus() && common::focus_visible(ui.ctx())) {
            painter.rect_filled(rect, control_sm_radius(), palette.accent);
        }
        if response.has_focus() && common::focus_visible(ui.ctx()) {
            common::focus_ring(painter, rect, control_sm_radius(), &palette);
        }
        let color = if muted {
            palette.muted_foreground
        } else {
            palette.foreground
        };
        let mut x = rect.left() + CHIP_INSET;
        if let Some(mark) = mark {
            let square = Rect::from_center_size(
                pos2(x + ICON_SMALL / 2.0, rect.center().y),
                Vec2::splat(ICON_SMALL),
            );
            match mark {
                Mark::Icon(icon) => icons::paint(painter, *icon, square, color, false),
                Mark::Flag(flag) => paint_flag(painter, square, *flag),
            }
            x += lead;
        }
        let at = Align2::LEFT_CENTER.anchor_size(pos2(x, rect.center().y), galley.size());
        let text_right = at.right();
        painter.galley(at.min, galley, color);
        if !marks.is_empty() {
            let mut mx = text_right + 6.0;
            for icon in marks {
                let square = Rect::from_center_size(
                    pos2(mx + CHIP_MARK / 2.0, rect.center().y),
                    Vec2::splat(CHIP_MARK),
                );
                icons::paint(painter, *icon, square, palette.muted_foreground, false);
                mx += CHIP_MARK + CHIP_MARK_GAP;
            }
        }
        if caret {
            let square = Rect::from_center_size(
                pos2(rect.right() - 8.0 - 6.0, rect.center().y),
                Vec2::splat(ICON_XS),
            );
            icons::paint(
                painter,
                icons::CARET_DOWN,
                square,
                palette.muted_foreground,
                false,
            );
        }
    }
    response
}

/// A flag on a pole, filling `square`, in `color`.
fn paint_flag(painter: &egui::Painter, square: Rect, color: Color32) {
    let left = square.left() + square.width() * 0.2;
    let top = square.top() + 1.0;
    painter.line_segment(
        [pos2(left, top), pos2(left, square.bottom())],
        Stroke::new(1.5, color),
    );
    let right = square.right() - 1.0;
    let middle = top + square.height() * 0.32;
    let low = top + square.height() * 0.62;
    painter.add(Shape::convex_polygon(
        vec![
            pos2(left, top),
            pos2(right, top),
            pos2(right - 3.0, middle),
            pos2(right, low),
            pos2(left, low),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Say to screen readers that the button behind `response` is named
/// `label`, shows `value` and opens a popup of `kind`, open or not.
fn describe(
    ui: &Ui,
    response: &Response,
    (label, value): (&str, &str),
    kind: HasPopup,
    open: bool,
) {
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let value = value.to_owned();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_value(value);
        node.set_has_popup(kind);
        node.set_expanded(open);
    });
}

/// How a date reads on the button: Today, Tomorrow or Yesterday, a
/// weekday within the week ahead (via `DateNames`), or a short date, with
/// the year when it isn't this year's.
fn date_words(day: Date, today: Date, names: &DateNames, lang: app_core::i18n::Lang) -> String {
    match (day - today).get_days() {
        0 => lang.pick("Today", "Aujourd'hui", "Hoy").to_owned(),
        1 => lang.pick("Tomorrow", "Demain", "Mañana").to_owned(),
        -1 => lang.pick("Yesterday", "Hier", "Ayer").to_owned(),
        2..7 => names.weekday_long(day),
        _ if day.year() == today.year() => names.month_day(day),
        _ => lang.format_short_date_year(day.year(), day.month(), day.day()),
    }
}

/// The first of `day`'s month.
fn month_of(day: Date) -> Date {
    day.first_of_month()
}

/// A button that shows a date and opens a date picker, or a unified
/// TickTick-style schedule popover when the plugin attaches extra controls
/// (Time, Reminder, Repeat) to it via `controls::attach_popover`.
pub(super) fn date_picker(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    value: Option<&str>,
    kit: &mut Kit,
) {
    let id = kit.id(&node.id);
    let chosen: Option<Date> = value.and_then(|value| value.parse().ok());
    let chip_style = kit.view.and_then(|view| view.chip(&node.id)).cloned();
    let attached = kit
        .view
        .and_then(|view| view.attached_popover(&node.id))
        .and_then(|panel_id| kit.view.and_then(|view| view.find(panel_id)))
        .cloned();
    if let Some(day) = date_control_with(
        ui,
        kit,
        id,
        label,
        label,
        value,
        chip_style.as_ref(),
        attached.as_ref(),
    ) && day != chosen
    {
        kit.events.push(PluginEvent::Changed(Field {
            node: node.id.clone(),
            value: InputValue::Date(day.map(|day| day.to_string())),
        }));
    }
}

/// A date button with the date picker's popover, shared by details' date
/// pickers and forms' date and date-time inputs. `label` names the control
/// for screen readers, and `placeholder` shows while no date is chosen.
/// Returns the date picked, or `Some(None)` when cleared, only on a pick.
pub(super) fn date_control(
    ui: &mut Ui,
    kit: &mut Kit,
    id: Id,
    label: &str,
    placeholder: &str,
    value: Option<&str>,
) -> Option<Option<Date>> {
    date_control_with(ui, kit, id, label, placeholder, value, None, None)
}

#[allow(clippy::too_many_arguments)]
fn date_control_with(
    ui: &mut Ui,
    kit: &mut Kit,
    id: Id,
    label: &str,
    placeholder: &str,
    value: Option<&str>,
    style: Option<&app_core::ChipStyle>,
    attached: Option<&ViewNode>,
) -> Option<Option<Date>> {
    let today = kit.app.today();
    let lang = kit.app.lang();
    let names = DateNames::of(kit.app.locale().as_deref());
    let chosen: Option<Date> = value.and_then(|value| value.parse().ok());
    let words = chosen.map(|day| {
        let base = date_words(day, today, &names, lang);
        match style
            .and_then(|s| s.detail.as_deref())
            .filter(|d| !d.is_empty())
        {
            Some(detail) => format!("{base}, {detail}"),
            None => base,
        }
    });
    let marks: Vec<icons::Icon> = style
        .map(|s| s.marks.iter().copied().map(chip_icon).collect())
        .unwrap_or_default();
    // The month the open picker shows, or none while it's closed.
    let mut shown: Option<Date> = ui.data(|data| data.get_temp(id));
    kit.popup_open |= shown.is_some();
    let response = chip_with_marks(
        ui,
        Some(&Mark::Icon(icons::CALENDAR_BLANK)),
        words.as_deref().unwrap_or(placeholder),
        &marks,
        chosen.is_none(),
        false,
    );
    if response.clicked() {
        shown = match shown {
            Some(_) => None,
            None => Some(month_of(chosen.unwrap_or(today))),
        };
    }
    describe(
        ui,
        &response,
        (label, words.as_deref().unwrap_or_default()),
        HasPopup::Dialog,
        shown.is_some(),
    );
    let Some(mut month) = shown else {
        ui.data_mut(|data| data.remove::<Date>(id));
        return None;
    };
    let has_attached = attached.is_some();
    let mut open = true;
    let mut picked: Option<Option<Date>> = None;
    let mut inner_popup = false;
    let mut popup_rect = Rect::NOTHING;
    let close_behavior = if has_attached {
        PopupCloseBehavior::IgnoreClicks
    } else {
        PopupCloseBehavior::CloseOnClickOutside
    };
    let popup_width = if has_attached {
        (7.0 * CELL.x).max(268.0)
    } else {
        7.0 * CELL.x
    };
    let mut close_requested = false;
    let shown_popup = Popover::from_response(&response)
        .id(id.with("popup"))
        .kind(PopupKind::Popup)
        .close_behavior(close_behavior)
        .width(popup_width + SPACE_8)
        .open_bool(&mut open)
        .show_response(|ui| {
            ui.spacing_mut().item_spacing = vec2(SPACE_4, SPACE_4);
            ui.horizontal(|ui| {
                for (words, day) in [
                    (lang.pick("Today", "Aujourd'hui", "Hoy"), today),
                    (
                        lang.pick("Tomorrow", "Demain", "Mañana"),
                        today.tomorrow().unwrap_or(today),
                    ),
                    (
                        lang.pick("Next week", "Semaine suivante", "Semana siguiente"),
                        today.checked_add(7.days()).unwrap_or(today),
                    ),
                ] {
                    let button = Button::new(words).variant(Variant::Ghost).size(Size::Sm);
                    if button.show(ui).clicked() {
                        picked = Some(Some(day));
                    }
                }
            });
            ui.horizontal(|ui| {
                let back = Button::icon_only(
                    icons::CARET_LEFT,
                    lang.pick("Previous month", "Mois précédent", "Mes anterior"),
                )
                .size(Size::Sm);
                if back.show(ui).clicked() {
                    month = month.checked_sub(1.month()).unwrap_or(month);
                }
                let title = names.month(month);
                let width = ui.available_width() - 28.0 - ui.spacing().item_spacing.x;
                ui.allocate_ui(vec2(width, 28.0), |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.label(egui::RichText::new(title).font(font(
                            ui.ctx(),
                            BODY_SIZE,
                            Weight::Medium,
                        )));
                    });
                });
                let next = Button::icon_only(
                    icons::CARET_RIGHT,
                    lang.pick("Next month", "Mois suivant", "Mes siguiente"),
                )
                .size(Size::Sm);
                if next.show(ui).clicked() {
                    month = month.checked_add(1.month()).unwrap_or(month);
                }
            });
            if let Some(day) = month_grid(ui, month, (chosen, today), &names) {
                picked = Some(Some(day));
            }
            if let Some(panel) = attached {
                let prev_popup = std::mem::replace(&mut kit.popup_open, false);
                let prev_popover = std::mem::replace(&mut kit.in_popover, true);
                let prev_depth = std::mem::replace(&mut kit.depth, 2);
                if !panel.children.is_empty() {
                    ui.add_space(SPACE_4);
                    let palette = Palette::of(ui.ctx());
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(
                        line.x_range(),
                        line.center().y,
                        Stroke::new(HAIRLINE, palette.border),
                    );
                    ui.add_space(SPACE_4);
                    attached_popover_body(ui, panel, kit);
                }
                inner_popup = kit.popup_open;
                kit.popup_open = prev_popup || true;
                kit.in_popover = prev_popover;
                kit.depth = prev_depth;
                ui.add_space(SPACE_4);
                ui.horizontal(|ui| {
                    if chosen.is_some() {
                        let clear = Button::new(lang.pick("Clear", "Effacer", "Borrar"))
                            .variant(Variant::Ghost)
                            .size(Size::Sm);
                        if clear.show(ui).clicked() {
                            picked = Some(None);
                            close_requested = true;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let done = Button::new(lang.pick("Done", "Terminé", "Listo"))
                            .variant(Variant::Secondary)
                            .size(Size::Sm);
                        if done.show(ui).clicked() {
                            close_requested = true;
                        }
                    });
                });
            } else if chosen.is_some() {
                let clear = Button::new(lang.pick("Clear", "Effacer", "Borrar"))
                    .variant(Variant::Ghost)
                    .size(Size::Sm);
                if clear.show(ui).clicked() {
                    picked = Some(None);
                }
            }
        });
    if close_requested {
        open = false;
    }
    if let Some(inner) = shown_popup {
        popup_rect = inner.response.rect;
    }
    if has_attached {
        let escaped = !inner_popup && ui.input(|input| input.key_pressed(Key::Escape));
        let outside = !inner_popup
            && ui.input(|input| {
                input
                    .pointer
                    .any_pressed()
                    .then(|| input.pointer.press_origin())
                    .flatten()
                    .is_some_and(|at| !popup_rect.contains(at) && !response.rect.contains(at))
            });
        if escaped || outside {
            open = false;
        }
    } else if picked.is_some() {
        open = false;
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, month));
    } else {
        ui.data_mut(|data| data.remove::<Date>(id));
        response.request_focus();
    }
    picked
}

/// Draw the children of an attached popover panel cleanly: pickers as
/// TickTick-style `icon + label ... value ▾` property rows, nested borderless
/// custom-repeat panels with inline interval/unit, circular weekday pills,
/// and segmented choices.
fn attached_popover_body(ui: &mut Ui, panel: &ViewNode, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let mut index = 0;
    while index < panel.children.len() {
        let child = &panel.children[index];
        if kit.view.is_some_and(|view| view.is_pill_strip(&child.id)) {
            pill_strip(ui, child, kit);
            index += 1;
            continue;
        }
        match &child.kind {
            ViewKind::Picker {
                label,
                options,
                chosen,
            } => {
                // If two compact pickers sit side by side inside a nested
                // custom-repeat panel (e.g. Interval + Unit), draw them on
                // one crisp horizontal line.
                let next_picker = panel
                    .children
                    .get(index + 1)
                    .is_some_and(|next| matches!(next.kind, ViewKind::Picker { .. }));
                let style = kit.view.and_then(|view| view.chip(&child.id)).cloned();
                if style.is_none() && next_picker {
                    let second = &panel.children[index + 1];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_4;
                        draw_picker_inner(
                            ui,
                            child,
                            label,
                            (options, chosen.as_deref()),
                            false,
                            false,
                            kit,
                        );
                        if let ViewKind::Picker {
                            label: l2,
                            options: o2,
                            chosen: c2,
                        } = &second.kind
                        {
                            draw_picker_inner(
                                ui,
                                second,
                                l2,
                                (o2, c2.as_deref()),
                                false,
                                false,
                                kit,
                            );
                        }
                    });
                    index += 2;
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.set_min_height(CHIP_HEIGHT);
                    if let Some(icon) = style.as_ref().and_then(|s| s.icon) {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(vec2(ICON_SMALL, CHIP_HEIGHT), Sense::hover());
                        let square =
                            Rect::from_center_size(icon_rect.center(), Vec2::splat(ICON_SMALL));
                        icons::paint(
                            ui.painter(),
                            chip_icon(icon),
                            square,
                            palette.muted_foreground,
                            false,
                        );
                    }
                    ui.label(
                        egui::RichText::new(label)
                            .size(BODY_SIZE)
                            .color(palette.muted_foreground),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_picker_inner(
                            ui,
                            child,
                            label,
                            (options, chosen.as_deref()),
                            false,
                            true,
                            kit,
                        );
                    });
                });
            }
            ViewKind::Panel { .. } => {
                if !child.children.is_empty() {
                    ui.add_space(SPACE_4);
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(
                        line.x_range(),
                        line.center().y,
                        Stroke::new(HAIRLINE, palette.border),
                    );
                    ui.add_space(SPACE_4);
                    attached_popover_body(ui, child, kit);
                }
            }
            ViewKind::Text(text) => {
                ui.label(
                    egui::RichText::new(text)
                        .size(SUPPORTING_SIZE)
                        .color(palette.destructive),
                );
            }
            _ => {
                super::node(ui, child, kit);
            }
        }
        index += 1;
    }
}

/// Draw a horizontal row of circular 26px toggle pills for a `set_pill_strip`
/// panel's checkbox children (e.g. `M T W T F S S`), keeping each checkbox's
/// full weekday label as its AccessKit name.
pub(super) fn pill_strip(ui: &mut Ui, panel: &ViewNode, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let count = panel.children.len().max(1);
    let slot = (ui.available_width() / count as f32).min(36.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for child in &panel.children {
            let ViewKind::Input {
                label,
                value: InputValue::Checkbox(checked),
                ..
            } = &child.kind
            else {
                continue;
            };
            let checked = *checked;
            let (rect, response) = ui.allocate_exact_size(vec2(slot, 30.0), Sense::click());
            response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, checked, label));
            if response.clicked() {
                kit.events.push(PluginEvent::Changed(Field {
                    node: child.id.clone(),
                    value: InputValue::Checkbox(!checked),
                }));
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let painter = ui.painter();
            let circle = Rect::from_center_size(rect.center(), Vec2::splat(26.0));
            let text_color = if checked {
                painter.rect_filled(circle, pill(), palette.primary);
                palette.primary_foreground
            } else {
                let fill = if response.is_pointer_button_down_on() {
                    mix(palette.accent, palette.foreground, 0.05)
                } else if response.hovered() {
                    palette.accent
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    painter.rect_filled(circle, pill(), fill);
                }
                painter.rect_stroke(
                    circle,
                    pill(),
                    Stroke::new(HAIRLINE, palette.border),
                    StrokeKind::Inside,
                );
                palette.foreground
            };
            if response.has_focus() && common::focus_visible(ui.ctx()) {
                common::focus_ring(painter, circle, pill(), &palette);
            }
            let letter: String = label
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default();
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                letter,
                font(
                    ui.ctx(),
                    SUPPORTING_SIZE,
                    if checked {
                        Weight::Semibold
                    } else {
                        Weight::Medium
                    },
                ),
                text_color,
            );
        }
    });
}

/// How far apart the times a time picker offers are.
const TIME_STEP_MINUTES: u16 = 15;

/// A button that shows a `HH:MM` time and opens a menu of times, shared by
/// forms' date-time inputs. Returns the time picked, only on a pick.
pub(super) fn time_control(
    ui: &mut Ui,
    kit: &mut Kit,
    id: Id,
    label: &str,
    placeholder: &str,
    value: Option<&str>,
) -> Option<String> {
    let held = value.filter(|time| !time.is_empty());
    let mut open: bool = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    kit.popup_open |= open;
    let response = chip(ui, None, held.unwrap_or(placeholder), held.is_none(), true);
    if response.clicked() {
        open = !open;
    }
    let opening = response.clicked() && open;
    describe(
        ui,
        &response,
        (label, held.unwrap_or_default()),
        HasPopup::Menu,
        open,
    );
    if !open {
        ui.data_mut(|data| data.remove::<bool>(id));
        return None;
    }
    let mut times: Vec<String> = (0..24 * 60 / TIME_STEP_MINUTES)
        .map(|step| {
            let minutes = step * TIME_STEP_MINUTES;
            format!("{:02}:{:02}", minutes / 60, minutes % 60)
        })
        .collect();
    if let Some(held) = held
        && !times.iter().any(|time| time == held)
    {
        times.push(held.to_owned());
        times.sort();
    }
    let mut picked = None;
    Popover::from_response(&response)
        .id(id.with("menu"))
        .kind(PopupKind::Menu)
        .style(crate::theme::menu_style)
        .open_bool(&mut open)
        .accessible_name(label.to_owned())
        .width(120.0 + SPACE_8)
        .show(|ui| {
            egui::ScrollArea::vertical()
                .max_height(MENU_HEIGHT)
                .show(ui, |ui| {
                    for time in &times {
                        let on = held == Some(time.as_str());
                        let option = PickerOption {
                            id: time.clone(),
                            label: time.clone(),
                            color: None,
                        };
                        let row = option_row(ui, &option, on);
                        if on && opening {
                            row.scroll_to_me(Some(egui::Align::Center));
                        }
                        if row.clicked() {
                            picked = Some(time.clone());
                        }
                    }
                });
        });
    if picked.is_some() {
        open = false;
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(id));
        response.request_focus();
    }
    picked
}

/// The size of a day in the picker's month.
const CELL: Vec2 = vec2(34.0, 30.0);

/// Six weeks from the Sunday on or before the first of `month`, with
/// `chosen` filled and `today` marked. Returns the day picked.
fn month_grid(
    ui: &mut Ui,
    month: Date,
    (chosen, today): (Option<Date>, Date),
    names: &DateNames,
) -> Option<Date> {
    let palette = Palette::of(ui.ctx());
    let back = i64::from(month.weekday().to_sunday_zero_offset());
    let start = month.checked_sub(back.days()).unwrap_or(month);
    let mut picked = None;
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    ui.horizontal(|ui| {
        for offset in 0..7 {
            let day = start.checked_add(offset.days()).unwrap_or(start);
            let name: String = names.weekday(day).chars().take(2).collect();
            let (rect, _) = ui.allocate_exact_size(vec2(CELL.x, 20.0), Sense::hover());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(SUPPORTING_SIZE),
                palette.muted_foreground,
            );
        }
    });
    for week in 0..6 {
        ui.horizontal(|ui| {
            for weekday in 0..7 {
                let day = start
                    .checked_add((week * 7 + weekday).days())
                    .unwrap_or(start);
                let (rect, response) = ui.allocate_exact_size(CELL, Sense::click());
                let full = names.full_date(day);
                response.widget_info(|| {
                    WidgetInfo::selected(Role::Button, true, Some(day) == chosen, &full)
                });
                if response.clicked() {
                    picked = Some(day);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let painter = ui.painter();
                let circle = Rect::from_center_size(rect.center(), Vec2::splat(26.0));
                let mut color = if day.month() == month.month() {
                    palette.foreground
                } else {
                    palette.muted_foreground
                };
                if Some(day) == chosen {
                    painter.rect_filled(circle, pill(), palette.primary);
                    color = palette.primary_foreground;
                } else if response.is_pointer_button_down_on() {
                    painter.rect_filled(
                        circle,
                        pill(),
                        mix(palette.accent, palette.foreground, 0.04),
                    );
                } else if response.hovered()
                    || (response.has_focus() && common::focus_visible(ui.ctx()))
                {
                    painter.rect_filled(circle, pill(), palette.accent);
                }
                if response.has_focus() {
                    common::focus_ring(painter, circle, pill(), &palette);
                }
                let weight = if day == today {
                    Weight::Semibold
                } else {
                    Weight::Regular
                };
                if day == today && Some(day) != chosen {
                    color = palette.destructive;
                }
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    day.day().to_string(),
                    font(ui.ctx(), BODY_SIZE, weight),
                    color,
                );
            }
        });
    }
    picked
}

/// How wide [`picker`] draws its button, so a row can leave it room.
pub(super) fn picker_width(
    ui: &Ui,
    label: &str,
    (options, chosen): (&[PickerOption], Option<&str>),
    flag: bool,
) -> f32 {
    let current = options
        .iter()
        .find(|option| Some(option.id.as_str()) == chosen);
    let flagged = current.is_some_and(|option| option.color.is_some());
    let text = match current {
        Some(_) if flag && flagged => "",
        Some(option) => &option.label,
        None => label,
    };
    let text = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        Color32::PLACEHOLDER,
    );
    let lead = if flagged { CHIP_LEAD } else { 0.0 };
    // As `chip` lays it out, with its caret.
    8.0 + lead + text.size().x + 16.0 + 8.0
}

/// A button that shows the chosen option and opens a menu of `options`.
pub(super) fn picker(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    options: (&[PickerOption], Option<&str>),
    kit: &mut Kit,
) {
    draw_picker(ui, node, label, options, false, kit);
}

/// [`picker`] where a row has no room for its text: an option with a color
/// shows its flag alone, and its name on hover.
pub(super) fn picker_flag(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    options: (&[PickerOption], Option<&str>),
    kit: &mut Kit,
) {
    draw_picker(ui, node, label, options, true, kit);
}

fn draw_picker(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    (options, chosen): (&[PickerOption], Option<&str>),
    flag: bool,
    kit: &mut Kit,
) {
    draw_picker_inner(ui, node, label, (options, chosen), flag, false, kit);
}

#[allow(clippy::too_many_arguments)]
fn draw_picker_inner(
    ui: &mut Ui,
    node: &ViewNode,
    label: &str,
    (options, chosen): (&[PickerOption], Option<&str>),
    flag: bool,
    suppress_lead_icon: bool,
    kit: &mut Kit,
) {
    let id = kit.id(&node.id);
    let current = options
        .iter()
        .find(|option| Some(option.id.as_str()) == chosen);
    let chip_style = kit.view.and_then(|view| view.chip(&node.id)).cloned();
    let attached = kit
        .view
        .and_then(|view| view.attached_popover(&node.id))
        .and_then(|panel_id| kit.view.and_then(|view| view.find(panel_id)))
        .cloned();
    let mark = current
        .and_then(|option| option.color)
        .map(|color| Mark::Flag(plugin_color(ui.ctx(), color)))
        .or_else(|| {
            (!suppress_lead_icon)
                .then(|| {
                    chip_style
                        .as_ref()
                        .and_then(|s| s.icon)
                        .map(|i| Mark::Icon(chip_icon(i)))
                })
                .flatten()
        });
    let marks: Vec<icons::Icon> = chip_style
        .as_ref()
        .map(|s| s.marks.iter().copied().map(chip_icon).collect())
        .unwrap_or_default();
    let text = current.map_or(label, |option| option.label.as_str());
    let mut open: bool = ui.data(|data| data.get_temp(id)).unwrap_or(false);
    kit.popup_open |= open;
    let flag = flag && matches!(mark, Some(Mark::Flag(_)));
    let shown = if flag { "" } else { text };
    let mut response = chip_with_marks(ui, mark.as_ref(), shown, &marks, current.is_none(), true);
    if flag {
        response = response.on_hover_text(text);
    }
    let opening = response.clicked() && !open;
    if response.clicked() {
        open = !open;
    }
    describe(
        ui,
        &response,
        (label, current.map_or("", |option| option.label.as_str())),
        HasPopup::Menu,
        open,
    );
    if !open {
        ui.data_mut(|data| data.remove::<bool>(id));
        return;
    }
    let mut picked = None;
    let has_attached = attached.is_some();
    let width = if has_attached {
        menu_width(ui, options).max(264.0)
    } else {
        menu_width(ui, options)
    };
    let mut inner_popup = false;
    let mut popup_rect = Rect::NOTHING;
    let close_behavior = if has_attached {
        PopupCloseBehavior::IgnoreClicks
    } else {
        PopupCloseBehavior::CloseOnClickOutside
    };
    let mut close_requested = false;
    let shown_popup = Popover::from_response(&response)
        .id(id.with("menu"))
        .kind(if has_attached {
            PopupKind::Popup
        } else {
            PopupKind::Menu
        })
        .close_behavior(close_behavior)
        .style(crate::theme::menu_style)
        .open_bool(&mut open)
        .accessible_name(label.to_owned())
        .width(width + SPACE_8)
        .show_response(|ui| {
            // A long menu, such as the times of a day, scrolls, and opens
            // on the chosen option.
            egui::ScrollArea::vertical()
                .max_height(if has_attached { 200.0 } else { MENU_HEIGHT })
                .show(ui, |ui| {
                    for option in options {
                        let on = Some(option.id.as_str()) == chosen;
                        let row = option_row(ui, option, on);
                        if on && opening {
                            row.scroll_to_me(Some(egui::Align::Center));
                        }
                        if row.clicked() {
                            picked = Some(option.id.clone());
                        }
                    }
                });
            if let Some(panel) = &attached {
                let prev_popup = std::mem::replace(&mut kit.popup_open, false);
                let prev_popover = std::mem::replace(&mut kit.in_popover, true);
                let prev_depth = std::mem::replace(&mut kit.depth, 2);
                if !panel.children.is_empty() {
                    ui.add_space(SPACE_4);
                    let palette = Palette::of(ui.ctx());
                    let (line, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(
                        line.x_range(),
                        line.center().y,
                        Stroke::new(HAIRLINE, palette.border),
                    );
                    ui.add_space(SPACE_4);
                    attached_popover_body(ui, panel, kit);
                }
                inner_popup = kit.popup_open;
                kit.popup_open = prev_popup || true;
                kit.in_popover = prev_popover;
                kit.depth = prev_depth;
                ui.add_space(SPACE_4);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lang = kit.app.lang();
                    let done = Button::new(lang.pick("Done", "Terminé", "Listo"))
                        .variant(Variant::Secondary)
                        .size(Size::Sm);
                    if done.show(ui).clicked() {
                        close_requested = true;
                    }
                });
            }
        });
    if close_requested {
        open = false;
    }
    if let Some(inner) = shown_popup {
        popup_rect = inner.response.rect;
    }
    if let Some(option) = picked {
        // Keep the popover open when picking "custom" so the user sees the
        // custom controls immediately without reopening.
        if option != "custom" {
            open = false;
        }
        if Some(option.as_str()) != chosen {
            kit.events.push(PluginEvent::Changed(Field {
                node: node.id.clone(),
                value: InputValue::Choice(Some(option)),
            }));
        }
    }
    if has_attached {
        let escaped = !inner_popup && ui.input(|input| input.key_pressed(Key::Escape));
        let outside = !inner_popup
            && ui.input(|input| {
                input
                    .pointer
                    .any_pressed()
                    .then(|| input.pointer.press_origin())
                    .flatten()
                    .is_some_and(|at| !popup_rect.contains(at) && !response.rect.contains(at))
            });
        if escaped || outside {
            open = false;
        }
    }
    if open {
        ui.data_mut(|data| data.insert_temp(id, true));
    } else {
        ui.data_mut(|data| data.remove::<bool>(id));
        response.request_focus();
    }
}

/// The tallest a picker's menu grows before it scrolls.
const MENU_HEIGHT: f32 = 320.0;

/// How wide a picker's menu may be: a longer option ends in an ellipsis.
const MENU_WIDTHS: std::ops::RangeInclusive<f32> = 180.0..=360.0;

/// What an option's row holds beside its label: the room before it, and
/// after it for the check.
const OPTION_START: f32 = 8.0;
const OPTION_END: f32 = 28.0;

/// The room a mark takes before an option's label.
const OPTION_MARK: f32 = 22.0;

/// A menu wide enough for the longest of `options`.
fn menu_width(ui: &Ui, options: &[PickerOption]) -> f32 {
    let widest = options.iter().fold(0.0_f32, |widest, option| {
        let mark = option.color.map_or(0.0, |_| OPTION_MARK);
        let label = ui.painter().layout_no_wrap(
            option.label.clone(),
            FontId::proportional(BODY_SIZE),
            Color32::PLACEHOLDER,
        );
        widest.max(mark + label.size().x)
    });
    let width = (OPTION_START + widest + OPTION_END).ceil();
    width.clamp(*MENU_WIDTHS.start(), *MENU_WIDTHS.end())
}

/// An option in a picker's menu: its mark, its label, and a check when
/// it's the chosen one.
fn option_row(ui: &mut Ui, option: &PickerOption, on: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItemRadio, true, on, &option.label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                control_radius(),
                mix(palette.accent, palette.foreground, 0.05),
            );
        } else if response.hovered() || response.has_focus() {
            painter.rect_filled(rect, control_radius(), palette.accent);
        }
        if response.has_focus() {
            common::focus_ring(painter, rect, control_radius(), &palette);
        }
        let mut x = rect.left() + OPTION_START;
        if let Some(color) = option.color {
            let square = Rect::from_center_size(
                pos2(x + ICON_SMALL / 2.0, rect.center().y),
                Vec2::splat(ICON_SMALL),
            );
            paint_flag(painter, square, plugin_color(ui.ctx(), color));
            x += OPTION_MARK;
        }
        let room = (rect.right() - OPTION_END - x).max(0.0);
        let galley = WidgetText::from(
            egui::RichText::new(&option.label).font(FontId::proportional(BODY_SIZE)),
        )
        .into_galley(
            ui,
            Some(TextWrapMode::Truncate),
            room,
            egui::TextStyle::Body,
        );
        let at = Align2::LEFT_CENTER.anchor_size(pos2(x, rect.center().y), galley.size());
        painter.galley(at.min, galley, palette.foreground);
        if on {
            let square = Rect::from_center_size(
                pos2(rect.right() - 14.0, rect.center().y),
                Vec2::splat(ICON_SMALL),
            );
            icons::paint(painter, icons::CHECK, square, palette.foreground, false);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::date_words;

    #[test]
    fn a_date_reads_as_a_word_near_today_and_a_short_date_further_off() {
        let today = date(2026, 11, 21);
        use crate::dates::DateNames;
        let en = DateNames::of(Some("en-US"));
        let fr = DateNames::of(Some("fr"));
        let es = DateNames::of(Some("es"));
        assert_eq!(
            date_words(today, today, &en, app_core::i18n::Lang::En),
            "Today"
        );
        assert_eq!(
            date_words(date(2026, 11, 22), today, &en, app_core::i18n::Lang::En),
            "Tomorrow"
        );
        assert_eq!(
            date_words(date(2026, 11, 20), today, &en, app_core::i18n::Lang::En),
            "Yesterday"
        );
        assert_eq!(
            date_words(date(2026, 11, 24), today, &en, app_core::i18n::Lang::En),
            "Tuesday"
        );
        assert_eq!(
            date_words(date(2026, 12, 25), today, &en, app_core::i18n::Lang::En),
            "Dec 25"
        );
        assert_eq!(
            date_words(date(2027, 1, 2), today, &en, app_core::i18n::Lang::En),
            "Jan 2, 2027"
        );
        assert_eq!(
            date_words(date(2026, 11, 22), today, &fr, app_core::i18n::Lang::Fr),
            "Demain"
        );
        assert_eq!(
            date_words(date(2026, 12, 25), today, &fr, app_core::i18n::Lang::Fr),
            "25 déc."
        );
        assert_eq!(
            date_words(date(2026, 11, 20), today, &es, app_core::i18n::Lang::Es),
            "Ayer"
        );
        assert_eq!(
            date_words(date(2027, 1, 2), today, &es, app_core::i18n::Lang::Es),
            "2 ene 2027"
        );
    }
}
