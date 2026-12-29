//! The editor's chrome: the formatting toolbar above the note, the small
//! toolbar over a selection, and the find bar. The commands they run live
//! in `editor-core`; this module draws them and turns clicks and keys into
//! events.
//!
//! The find bar adapts the find widget of Lockbook's editor
//! (`tab/markdown_editor/widget/find.rs`, Unlicense; see
//! `docs/provenance/lockbook-editor.md`), drawn with egui's own widgets.

use crate::words::word;
use editor_core::commands::Format;
use editor_core::find::Find;
use editor_core::keymap::{self, Command};
use editor_core::offset_types::{Grapheme, RangeExt as _};
use egui::accesskit::Role;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Button, Color32, Context, Frame, Key, Margin, ModifierNames, Modifiers, Order, Pos2, Rect,
    Response, RichText, Shadow, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, vec2,
};

use crate::input::Event;
use crate::palette::Theme;
use crate::{Editor, ScrollTarget};

/// Unified height for toolbar buttons, dropdowns, and find-bar inputs.
pub(crate) const TOOLBAR_HEIGHT: f32 = 28.0;

/// Minimum width for the find-bar match count so buttons beside it do not shift.
const FIND_COUNT_WIDTH: f32 = 76.0;

/// Shared elevated popover frame matching Noura's 12px radius, hairline border,
/// and soft adaptive shadow.
pub(crate) fn popover_frame(theme: Theme) -> Frame {
    Frame::new()
        .fill(theme.popover())
        .stroke(Stroke::new(1.0, theme.border()))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(Margin::same(4))
        .shadow(Shadow {
            offset: [0, 10],
            blur: 15,
            spread: 0,
            color: Color32::from_black_alpha(if theme.dark() { 96 } else { 26 }),
        })
}

/// Clamps a left-aligned floating popover's `x` so its right edge stays inside `bounds`.
pub(crate) fn clamp_popover_x(x: f32, width: f32, bounds: Rect, pad: f32) -> f32 {
    if !bounds.is_finite() {
        return x;
    }
    let min_x = bounds.left() + pad;
    let max_x = (bounds.right() - width - pad).max(min_x);
    x.clamp(min_x, max_x)
}

/// The text version and selection formats were read at.
type FormatsKey = (u64, (Grapheme, Grapheme));

/// What the editor draws around its text, and the state those parts keep.
#[derive(Default)]
pub(crate) struct Chrome {
    /// Draw the formatting toolbar and the selection toolbar.
    pub toolbars: bool,
    /// The find bar, while it's open.
    pub find: Option<FindBar>,
    /// The query find last closed with, for the next time it opens with
    /// nothing selected.
    last_query: String,
    /// The formats at the selection, for the toolbars' pressed states.
    formats: Vec<Format>,
    /// The text version and selection `formats` were read at.
    formats_read_at: Option<FormatsKey>,
    /// Where the selection toolbar drew last frame.
    selection_toolbar: Option<Rect>,
    /// Where the text drew, below the toolbar and the find bar.
    pub text_rect: Option<Rect>,
    /// The files typing `[[` offers.
    pub(crate) completion: crate::completion::LinkCompletion,
}

impl Chrome {
    pub(crate) fn new(toolbars: bool) -> Self {
        Self {
            toolbars,
            ..Self::default()
        }
    }
}

/// The find bar's state: find's matches and the two fields.
pub(crate) struct FindBar {
    pub find: Find,
    query: String,
    replacement: String,
    /// Put the keyboard in the query field with its text selected.
    focus_query: bool,
    /// Whether a field had the keyboard at the end of the last frame.
    /// egui takes the keyboard from a field on Escape before the bar
    /// draws, so Escape checks this.
    was_focused: bool,
}

/// What a button shows: a letter for inline text styles, or a painted vector icon.
#[derive(Clone)]
enum Glyph {
    Text(RichText),
    Icon(Icon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    Link,
    Quote,
    Code,
    BulletList,
    NumberedList,
    CheckList,
    Undo,
    Redo,
    Find,
    Up,
    Down,
    Close,
}

impl From<&str> for Glyph {
    fn from(text: &str) -> Self {
        Self::Text(RichText::new(text))
    }
}

impl From<RichText> for Glyph {
    fn from(text: RichText) -> Self {
        Self::Text(text)
    }
}

impl From<Icon> for Glyph {
    fn from(icon: Icon) -> Self {
        Self::Icon(icon)
    }
}

/// Paints an arc sampled into `steps` line segments.
fn arc_points(center: Pos2, radius: f32, start_deg: f32, end_deg: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let rad = (start_deg + (end_deg - start_deg) * t).to_radians();
            center + vec2(rad.cos() * radius, rad.sin() * radius)
        })
        .collect()
}

/// Paints a balanced vector icon inside a 16-point square centered in `rect`.
fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, stroke: Stroke) {
    let c = rect.center();
    let at = |x: f32, y: f32| c + vec2(x, y);
    let fill = stroke.color;
    match icon {
        Icon::Link => {
            let rot = |x: f32, y: f32| {
                let s = std::f32::consts::FRAC_1_SQRT_2;
                at((x + y) * s, (-x + y) * s)
            };
            // Two opposing rounded chain ends joined by a centered diagonal bar.
            let left_arc: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let angle = (90.0 + 180.0 * i as f32 / 8.0).to_radians();
                    rot(-3.2 + 2.3 * angle.cos(), 2.3 * angle.sin())
                })
                .collect();
            let right_arc: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let angle = (-90.0 + 180.0 * i as f32 / 8.0).to_radians();
                    rot(3.2 + 2.3 * angle.cos(), 2.3 * angle.sin())
                })
                .collect();
            painter.add(egui::Shape::line(left_arc, stroke));
            painter.line_segment([rot(-3.2, -2.3), rot(-1.2, -2.3)], stroke);
            painter.line_segment([rot(-3.2, 2.3), rot(-1.2, 2.3)], stroke);
            painter.add(egui::Shape::line(right_arc, stroke));
            painter.line_segment([rot(1.2, -2.3), rot(3.2, -2.3)], stroke);
            painter.line_segment([rot(1.2, 2.3), rot(3.2, 2.3)], stroke);
            painter.line_segment([rot(-2.0, 0.0), rot(2.0, 0.0)], stroke);
        }
        Icon::Quote => {
            for x in [-2.8, 2.8] {
                painter.circle_filled(at(x, 1.4), 1.85, fill);
                let tail = arc_points(at(x + 1.1, 0.6), 2.9, 175.0, 240.0, 8);
                painter.add(egui::Shape::line(tail, Stroke::new(1.5, fill)));
            }
        }
        Icon::Code => {
            painter.add(egui::Shape::line(
                vec![at(-3.2, -3.2), at(-6.2, 0.0), at(-3.2, 3.2)],
                stroke,
            ));
            painter.line_segment([at(1.1, -4.4), at(-1.1, 4.4)], stroke);
            painter.add(egui::Shape::line(
                vec![at(3.2, -3.2), at(6.2, 0.0), at(3.2, 3.2)],
                stroke,
            ));
        }
        Icon::BulletList => {
            for y in [-4.2, 0.0, 4.2] {
                painter.circle_filled(at(-5.2, y), 1.15, fill);
                painter.line_segment([at(-2.0, y), at(5.8, y)], stroke);
            }
        }
        Icon::NumberedList => {
            let num_stroke = Stroke::new(1.2, fill);
            // Row 1: crisp geometric "1".
            painter.add(egui::Shape::line(
                vec![at(-5.9, -4.6), at(-4.8, -5.5), at(-4.8, -1.1)],
                num_stroke,
            ));
            painter.line_segment([at(-5.9, -1.1), at(-3.7, -1.1)], num_stroke);
            painter.line_segment([at(-1.4, -3.3), at(5.8, -3.3)], stroke);
            // Row 2: crisp geometric "2".
            painter.add(egui::Shape::line(
                vec![
                    at(-6.1, 2.0),
                    at(-5.5, 1.2),
                    at(-4.2, 1.2),
                    at(-3.7, 2.0),
                    at(-6.1, 5.4),
                    at(-3.6, 5.4),
                ],
                num_stroke,
            ));
            painter.line_segment([at(-1.4, 3.3), at(5.8, 3.3)], stroke);
        }
        Icon::CheckList => {
            // Checked top row and open rounded box on bottom row.
            painter.add(egui::Shape::line(
                vec![at(-6.0, -3.2), at(-4.7, -1.9), at(-2.9, -4.4)],
                stroke,
            ));
            painter.line_segment([at(-1.0, -3.2), at(5.8, -3.2)], stroke);
            let box_rect = Rect::from_center_size(at(-4.5, 3.2), vec2(3.6, 3.6));
            painter.rect_stroke(box_rect, 1.0, Stroke::new(1.25, fill), StrokeKind::Middle);
            painter.line_segment([at(-1.0, 3.2), at(5.8, 3.2)], stroke);
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Undo { 1.0 } else { -1.0 };
            let mut path = vec![at(flip * -4.2, -2.1), at(flip * 1.4, -2.1)];
            let arc: Vec<Pos2> = (1..=10)
                .map(|i| {
                    let rad = (-90.0 + 180.0 * i as f32 / 10.0).to_radians();
                    at(flip * (1.4 + 3.1 * rad.cos()), 1.0 + 3.1 * rad.sin())
                })
                .collect();
            path.extend(arc);
            path.push(at(flip * -1.8, 4.1));
            painter.add(egui::Shape::line(path, stroke));
            painter.add(egui::Shape::line(
                vec![
                    at(flip * -1.5, -4.7),
                    at(flip * -4.3, -2.1),
                    at(flip * -1.5, 0.5),
                ],
                stroke,
            ));
        }
        Icon::Find => {
            painter.circle_stroke(at(-1.2, -1.2), 4.2, stroke);
            painter.line_segment([at(1.9, 1.9), at(5.4, 5.4)], stroke);
        }
        Icon::Up | Icon::Down => {
            let y = if icon == Icon::Up { 1.0 } else { -1.0 };
            painter.add(egui::Shape::line(
                vec![at(-4.0, 1.9 * y), at(0.0, -2.1 * y), at(4.0, 1.9 * y)],
                stroke,
            ));
        }
        Icon::Close => {
            painter.line_segment([at(-3.8, -3.8), at(3.8, 3.8)], stroke);
            painter.line_segment([at(-3.8, 3.8), at(3.8, -3.8)], stroke);
        }
    }
}

/// A frameless button showing `glyph`, filled with `brand_soft` while `selected` is true.
/// `selected` makes it a toggle for assistive technology.
fn glyph_button(
    ui: &mut Ui,
    theme: Theme,
    glyph: &Glyph,
    selected: Option<bool>,
    enabled: bool,
) -> Response {
    let text = match glyph {
        Glyph::Text(text) => text.clone(),
        Glyph::Icon(_) => RichText::new(""),
    };
    let mut button = Button::new(text);
    button = match selected {
        Some(selected) => button.selected(selected).frame_when_inactive(selected),
        None => button.frame_when_inactive(false),
    };
    let size = if matches!(glyph, Glyph::Text(text) if INLINE_GLYPHS.contains(&text.text())) {
        vec2(36.0, TOOLBAR_HEIGHT)
    } else {
        vec2(TOOLBAR_HEIGHT, TOOLBAR_HEIGHT)
    };
    // Restore spacing and selection visuals in place so wrapping toolbars keep
    // flowing and active toggles stay borderless with Noura's soft brand fill.
    let spacing = ui.spacing().clone();
    let prev_selection = ui.visuals().selection;
    ui.spacing_mut().button_padding = vec2(0.0, 0.0);
    ui.spacing_mut().interact_size.y = size.y;
    ui.visuals_mut().selection.bg_fill = theme.accent_soft();
    ui.visuals_mut().selection.stroke = Stroke::NONE;
    let response = ui.add_enabled(enabled, button.min_size(size));
    *ui.spacing_mut() = spacing;
    ui.visuals_mut().selection = prev_selection;
    if let Glyph::Icon(icon) = glyph {
        let is_selected = selected.unwrap_or(false);
        let color = if !enabled {
            ui.visuals().weak_text_color()
        } else if is_selected {
            theme.accent()
        } else {
            theme.neutral_fg()
        };
        paint_icon(ui.painter(), response.rect, *icon, Stroke::new(1.4, color));
    }
    response
}

/// One toolbar button: the command it runs, what it shows, and what
/// assistive technology and its tooltip call it.
struct Tool {
    command: Command,
    glyph: Glyph,
    name: &'static str,
}

fn tool(command: Command, glyph: impl Into<Glyph>, name: &'static str) -> Tool {
    Tool {
        command,
        glyph: glyph.into(),
        name,
    }
}

/// The glyphs of the inline formats, whose buttons are wider.
const INLINE_GLYPHS: [&str; 4] = ["B", "I", "U", "S"];

/// The inline formats, which both toolbars offer.
fn inline_tools() -> [Tool; 4] {
    [
        tool(
            Command::Format(Format::Bold),
            RichText::new("B").strong(),
            "Bold",
        ),
        tool(
            Command::Format(Format::Italic),
            RichText::new("I").italics(),
            "Italic",
        ),
        tool(
            Command::Format(Format::Underline),
            RichText::new("U").underline(),
            "Underline",
        ),
        tool(
            Command::Format(Format::Strikethrough),
            RichText::new("S").strikethrough(),
            "Strikethrough",
        ),
    ]
}

/// The block and link formats after the inline ones.
fn block_tools() -> [Tool; 6] {
    [
        tool(Command::Format(Format::Link), Icon::Link, "Link"),
        tool(Command::Format(Format::BlockQuote), Icon::Quote, "Quote"),
        tool(Command::Format(Format::Code), Icon::Code, "Inline code"),
        tool(
            Command::Format(Format::BulletList),
            Icon::BulletList,
            "Bulleted list",
        ),
        tool(
            Command::Format(Format::NumberedList),
            Icon::NumberedList,
            "Numbered list",
        ),
        tool(
            Command::Format(Format::CheckList),
            Icon::CheckList,
            "Checklist",
        ),
    ]
}

fn egui_key(key: keymap::Key) -> Key {
    use keymap::Key as K;
    match key {
        K::B => Key::B,
        K::C => Key::C,
        K::F => Key::F,
        K::I => Key::I,
        K::K => Key::K,
        K::Q => Key::Q,
        K::U => Key::U,
        K::X => Key::X,
        K::Y => Key::Y,
        K::Z => Key::Z,
        K::Enter => Key::Enter,
        K::Tab => Key::Tab,
        K::Num0 => Key::Num0,
        K::Num1 => Key::Num1,
        K::Num2 => Key::Num2,
        K::Num3 => Key::Num3,
        K::Num7 => Key::Num7,
        K::Num8 => Key::Num8,
        K::Num9 => Key::Num9,
    }
}

/// A shortcut as people read it: `⇧⌘X` on macOS and `Ctrl+Shift+X`
/// elsewhere.
pub(crate) fn shortcut_text(shortcut: keymap::Shortcut, apple: bool) -> String {
    let mut modifiers = Modifiers::NONE;
    if shortcut.command {
        modifiers |= Modifiers::COMMAND;
    }
    if shortcut.alt {
        modifiers |= Modifiers::ALT;
    }
    if shortcut.shift {
        modifiers |= Modifiers::SHIFT;
    }
    let names = if apple {
        ModifierNames::SYMBOLS
    } else {
        ModifierNames::NAMES
    };
    let mut text = names.format(&modifiers, apple);
    if !text.is_empty() {
        text += names.concat;
    }
    text + key_name(egui_key(shortcut.key), apple)
}

/// How a key reads in a shortcut: macOS writes Return, Tab and Escape as
/// `↩`, `⇥` and `⎋`, as the app's menus and Keyboard shortcuts page do.
fn key_name(key: Key, apple: bool) -> &'static str {
    match (key, apple) {
        (Key::Enter, true) => "\u{21a9}",
        (Key::Tab, true) => "\u{21e5}",
        (Key::Escape, true) => "\u{238b}",
        (Key::Escape, false) => "Esc",
        (key, _) => key.symbol_or_name(),
    }
}

/// A find bar control's name with its key, as in `Next match (↩)` on
/// macOS and `Next match (Enter)` elsewhere.
fn named_with_key(name: &str, key: Key, shift: bool, apple: bool) -> String {
    let shift = match (shift, apple) {
        (false, _) => "",
        (true, true) => "\u{21e7}",
        (true, false) => "Shift+",
    };
    format!("{name} ({shift}{})", key_name(key, apple))
}

/// A control's name with its first shortcut, as in `Bold (⌘B)`.
fn named_with_shortcut(name: &str, command: Command, apple: bool) -> String {
    match keymap::shortcuts_of(command, apple).first() {
        Some(shortcut) => format!("{name} ({})", shortcut_text(*shortcut, apple)),
        None => name.to_owned(),
    }
}

impl Editor {
    /// Whether the note takes formatting: an editable Markdown note.
    pub(crate) fn formattable(&self) -> bool {
        let renderer = &self.edit.renderer;
        self.chrome.toolbars && !renderer.readonly && !renderer.plaintext
    }

    /// The id of the find bar's query field.
    fn find_query_id(&self) -> egui::Id {
        self.id().with("find-query")
    }

    fn find_replace_id(&self) -> egui::Id {
        self.id().with("find-replace")
    }

    /// Whether one of the find bar's fields has the keyboard.
    pub fn find_focused(&self, ctx: &Context) -> bool {
        ctx.memory(|memory| {
            memory.has_focus(self.find_query_id()) || memory.has_focus(self.find_replace_id())
        })
    }

    /// Whether the find bar is open.
    pub fn find_open(&self) -> bool {
        self.chrome.find.is_some()
    }

    /// Opens find with the selected text as the query, or brings the
    /// keyboard back to it when it's already open.
    pub fn open_find(&mut self) {
        let doc = &self.edit.renderer.doc;
        let selection = doc.selection();
        let selected = doc.buffer[(selection.start(), selection.end())].to_owned();
        let selected = (!selected.is_empty() && !selected.contains('\n')).then_some(selected);
        let bar = self.chrome.find.get_or_insert_with(|| FindBar {
            find: Find::default(),
            query: String::new(),
            replacement: String::new(),
            focus_query: true,
            was_focused: false,
        });
        let query = match selected {
            Some(selected) => Some(selected),
            None if bar.query.is_empty() => Some(self.chrome.last_query.clone()),
            None => None,
        };
        if let Some(query) = query {
            bar.query = query;
            bar.find.set_query(doc, &bar.query);
        }
        bar.focus_query = true;
        if bar.find.current().is_some() {
            self.edit.pending_scroll = Some(ScrollTarget::FindMatch);
        }
    }

    /// Closes find and returns the keyboard to the text, with the current
    /// match selected.
    pub fn close_find(&mut self, ctx: &Context) {
        let Some(bar) = self.chrome.find.take() else {
            return;
        };
        if let Some(range) = bar.find.current() {
            self.push_event(Event::Select {
                region: range.into(),
            });
        }
        self.chrome.last_query = bar.query;
        self.set_find_match(None);
        self.focus(ctx);
        ctx.request_repaint();
    }

    /// Finds the matches again after the text changed.
    pub(crate) fn refresh_find(&mut self) {
        let Some(bar) = self.chrome.find.as_mut() else {
            return;
        };
        bar.find.refresh(&self.edit.renderer.doc);
        let current = bar.find.current();
        self.set_find_match(current);
    }

    /// Shows `range` as find's current match: its syntax reveals like the
    /// caret's.
    fn set_find_match(&mut self, range: Option<(Grapheme, Grapheme)>) {
        let renderer = &mut self.edit.renderer;
        if renderer.find_current_match != range {
            renderer.find_current_match = range;
            renderer.bump_reveal_seq();
        }
    }

    /// Mod-F opens find, unless another text field has the keyboard.
    pub(crate) fn handle_find_key(&mut self, ctx: &Context) {
        let elsewhere = ctx.text_edit_focused() && !self.find_focused(ctx);
        if elsewhere {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            self.open_find();
            ctx.request_repaint();
        }
    }

    /// Reads the formats at the selection for the toolbars, once per text
    /// version and selection.
    pub(crate) fn update_formats<'a>(&mut self, root: &'a comrak::nodes::AstNode<'a>) {
        if !self.formattable() {
            return;
        }
        let doc = &self.edit.renderer.doc;
        let key = Some((doc.text_seq, doc.selection()));
        if self.chrome.formats_read_at != key {
            self.chrome.formats = doc.formats_in(root);
            self.chrome.formats_read_at = key;
        }
    }

    fn pressed(&self, command: Command) -> bool {
        matches!(command, Command::Format(format) if self.chrome.formats.contains(&format))
    }

    /// Runs a command a toolbar button stands for and gives the keyboard
    /// back to the text.
    fn run_tool(&mut self, ctx: &Context, command: Command) {
        match command.event() {
            Some(event) => self.push_event(event),
            None => self.open_find(),
        }
        if command != Command::Find {
            self.focus(ctx);
        }
        ctx.request_repaint();
    }

    /// One toolbar button, with its plain control name for accessibility and
    /// its shortcut in the tooltip.
    fn tool_button(&self, ui: &mut Ui, tool: &Tool, toggles: bool, enabled: bool) -> bool {
        let apple = self.edit.renderer.mac_keys();
        let name = word(ui.ctx(), tool.name);
        // Mod-K links only a selection.
        let keyless = tool.command == Command::Format(Format::Link)
            && self.edit.renderer.buffer.current.selection.is_empty();
        let tooltip = if keyless {
            name.to_owned()
        } else {
            named_with_shortcut(name, tool.command, apple)
        };
        let pressed = toggles.then(|| self.pressed(tool.command));
        glyph_button(ui, self.edit.renderer.theme, &tool.glyph, pressed, enabled)
            .on_hover_text(tooltip)
            .accessible_name(word(ui.ctx(), tool.name))
            .clicked()
    }

    /// The formatting toolbar: paragraph style, the inline formats, links,
    /// quotes, code and lists, then undo, redo and find.
    pub(crate) fn show_toolbar(&mut self, ui: &mut Ui) {
        if !self.formattable() {
            return;
        }
        let ctx = ui.ctx().clone();
        let apple = self.edit.renderer.mac_keys();
        let mut run = None;
        let builder = UiBuilder::new()
            .accessibility_role(Role::Toolbar)
            .accessibility_label(word(ui.ctx(), "Formatting"));
        crate::node_bounds::bounded_scope(ui, builder, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().interact_size.y = TOOLBAR_HEIGHT;
                // The style's menu gives up its spare room before the row
                // wraps.
                let tools = inline_tools().len() + block_tools().len() + 3;
                let rest = tools as f32 * (TOOLBAR_HEIGHT + 2.0) + 3.0 * 8.0;
                let combo_width = (ui.available_width() - rest).clamp(0.0, 110.0);
                let style = self.edit.renderer.doc.paragraph_style();
                let combo_spacing = ui.spacing().clone();
                ui.spacing_mut().button_padding = vec2(8.0, 4.0);
                let combo = egui::ComboBox::from_id_salt(self.id().with("paragraph-style"))
                    .selected_text(word(ui.ctx(), Format::Heading(style).label()))
                    .width(combo_width)
                    .height(TOOLBAR_HEIGHT)
                    .show_ui(ui, |ui| {
                        for level in 0..=3 {
                            let format = Format::Heading(level);
                            let tooltip = named_with_shortcut(
                                word(ui.ctx(), format.label()),
                                Command::Format(format),
                                apple,
                            );
                            let item = ui
                                .selectable_label(style == level, word(ui.ctx(), format.label()))
                                .on_hover_text(tooltip)
                                .accessible_name(word(ui.ctx(), format.label()));
                            if item.clicked() {
                                run = Some(Command::Format(format));
                            }
                        }
                    });
                *ui.spacing_mut() = combo_spacing;
                let combo = combo
                    .response
                    .accessible_name(word(ui.ctx(), "Paragraph style"));
                let value = word(ui.ctx(), Format::Heading(style).label());
                ui.ctx().accesskit_node_builder(combo.id, |node| {
                    node.set_value(value);
                });
                ui.separator();
                for tool in inline_tools() {
                    if self.tool_button(ui, &tool, true, true) {
                        run = Some(tool.command);
                    }
                }
                ui.separator();
                for tool in block_tools() {
                    if self.tool_button(ui, &tool, true, true) {
                        run = Some(tool.command);
                    }
                }
                // Undo, Redo and Find stay together: they go on a row of
                // their own when this one has no room for all three.
                if ui.available_size_before_wrap().x < 3.0 * (TOOLBAR_HEIGHT + 2.0) + 8.0 {
                    ui.end_row();
                } else {
                    ui.separator();
                }
                let doc = &self.edit.renderer;
                let (can_undo, can_redo) = (doc.can_undo(), doc.can_redo());
                for (tool, enabled) in [
                    (tool(Command::Undo, Icon::Undo, "Undo"), can_undo),
                    (tool(Command::Redo, Icon::Redo, "Redo"), can_redo),
                ] {
                    if self.tool_button(ui, &tool, false, enabled) {
                        run = Some(tool.command);
                    }
                }
                // Find sits at the toolbar's end, as in Noura's legacy
                // editor.
                let find = tool(Command::Find, Icon::Find, "Find");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.tool_button(ui, &find, false, true) {
                        run = Some(find.command);
                    }
                });
            });
        });
        ui.separator();
        if let Some(command) = run {
            self.run_tool(&ctx, command);
        }
    }

    /// The find bar: the query with its match count, previous, next and
    /// close, then the replacement with Replace and Replace all. Enter
    /// steps to the next match and Shift-Enter to the previous one, and
    /// Escape closes the bar.
    pub(crate) fn show_find_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let apple = self.edit.renderer.mac_keys();
        let query_id = self.find_query_id();
        let replace_id = self.find_replace_id();
        let Some(bar) = self.chrome.find.as_mut() else {
            return;
        };
        let doc = &self.edit.renderer.doc;
        bar.find.refresh(doc);

        let (query_focused, replace_focused) =
            ctx.memory(|memory| (memory.has_focus(query_id), memory.has_focus(replace_id)));
        let mut close = false;
        let mut step = None;
        let mut replace_one = false;
        let mut replace_all = false;
        let mut query_changed = false;
        if query_focused || replace_focused || bar.was_focused {
            close = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        }
        if query_focused || replace_focused {
            // Taken before the fields see them: a one-line field gives up
            // the keyboard on Enter.
            let shift_enter =
                ctx.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Enter));
            let enter = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
            if query_focused && shift_enter {
                step = Some(true);
            } else if query_focused && enter {
                step = Some(false);
            } else if replace_focused && (enter || shift_enter) {
                replace_one = true;
            }
        }

        let builder = UiBuilder::new()
            .accessibility_role(Role::Search)
            .accessibility_label(word(ui.ctx(), "Find and replace"));
        crate::node_bounds::bounded_scope(ui, builder, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(4, 2))
                .show(ui, |ui| {
                    let has_matches = !bar.find.matches().is_empty();
                    let theme = self.edit.renderer.theme;
                    ui.spacing_mut().interact_size.y = TOOLBAR_HEIGHT;
                    ui.spacing_mut().button_padding = vec2(10.0, 4.0);
                    ui.horizontal(|ui| {
                        let field = ui
                            .add(
                                TextEdit::singleline(&mut bar.query)
                                    .id(query_id)
                                    .hint_text(word(ui.ctx(), "Find in note"))
                                    .desired_width(220.0)
                                    .min_size(vec2(220.0, TOOLBAR_HEIGHT))
                                    .margin(Margin::symmetric(8, 5)),
                            )
                            .accessible_name(word(ui.ctx(), "Find in note"));
                        query_changed = field.changed();
                        if std::mem::take(&mut bar.focus_query) {
                            field.request_focus();
                            let mut state =
                                TextEditState::load(ui.ctx(), query_id).unwrap_or_default();
                            let end = CCursor::new(bar.query.chars().count());
                            state
                                .cursor
                                .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
                            state.store(ui.ctx(), query_id);
                        }
                        let count_text = word(ui.ctx(), &bar.find.count_label()).to_owned();
                        let count_resp = ui
                            .allocate_ui_with_layout(
                                vec2(FIND_COUNT_WIDTH, TOOLBAR_HEIGHT),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&count_text)
                                                .color(theme.neutral_fg_secondary()),
                                        )
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                    )
                                },
                            )
                            .inner;
                        ui.ctx().accesskit_node_builder(count_resp.id, |node| {
                            node.set_role(Role::Status);
                            node.set_label(count_text);
                        });
                        let previous = glyph_button(ui, theme, &Icon::Up.into(), None, has_matches)
                            .on_hover_text(named_with_key(
                                word(ui.ctx(), "Previous match"),
                                Key::Enter,
                                true,
                                apple,
                            ))
                            .accessible_name(word(ui.ctx(), "Previous match"));
                        if previous.clicked() {
                            step = Some(true);
                            // The keyboard stays in the query, so Enter and
                            // Escape keep working.
                            ui.memory_mut(|memory| memory.request_focus(query_id));
                        }
                        let next = glyph_button(ui, theme, &Icon::Down.into(), None, has_matches)
                            .on_hover_text(named_with_key(
                                word(ui.ctx(), "Next match"),
                                Key::Enter,
                                false,
                                apple,
                            ))
                            .accessible_name(word(ui.ctx(), "Next match"));
                        if next.clicked() {
                            step = Some(false);
                            ui.memory_mut(|memory| memory.request_focus(query_id));
                        }
                        let close_button = glyph_button(ui, theme, &Icon::Close.into(), None, true)
                            .on_hover_text(named_with_key(
                                word(ui.ctx(), "Close"),
                                Key::Escape,
                                false,
                                apple,
                            ))
                            .accessible_name(word(ui.ctx(), "Close"));
                        close |= close_button.clicked();
                    });
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut bar.replacement)
                                .id(replace_id)
                                .hint_text(word(ui.ctx(), "Replace with"))
                                .desired_width(220.0)
                                .min_size(vec2(220.0, TOOLBAR_HEIGHT))
                                .margin(Margin::symmetric(8, 5)),
                        )
                        .accessible_name(word(ui.ctx(), "Replace with"));
                        let one = ui
                            .add_enabled(
                                has_matches,
                                Button::new(word(ui.ctx(), "Replace"))
                                    .min_size(vec2(0.0, TOOLBAR_HEIGHT)),
                            )
                            .clicked();
                        let all = ui
                            .add_enabled(
                                has_matches,
                                Button::new(word(ui.ctx(), "Replace all"))
                                    .min_size(vec2(0.0, TOOLBAR_HEIGHT)),
                            )
                            .clicked();
                        if one || all {
                            ui.memory_mut(|memory| memory.request_focus(replace_id));
                        }
                        replace_one |= one;
                        replace_all |= all;
                    });
                });
        });
        ui.separator();
        bar.was_focused =
            ctx.memory(|memory| memory.has_focus(query_id) || memory.has_focus(replace_id));

        let mut scroll = false;
        if query_changed {
            bar.find.set_query(doc, &bar.query);
            scroll = bar.find.current().is_some();
        }
        if let Some(backwards) = step {
            scroll = bar.find.step(backwards);
        }
        let mut events = Vec::new();
        if replace_one && !self.edit.renderer.readonly {
            events = bar.find.replace_current(&bar.replacement);
        }
        if replace_all && !self.edit.renderer.readonly {
            events = bar.find.replace_all(&bar.replacement);
        }
        let current = bar.find.current();
        for event in events {
            self.push_event(event);
        }
        if scroll {
            self.edit.pending_scroll = Some(ScrollTarget::FindMatch);
        }
        if close {
            self.close_find(&ctx);
        } else {
            self.set_find_match(current);
        }
    }

    /// Paints find's matches among the fragments drawn this frame, the
    /// current one stronger.
    pub(crate) fn paint_find_matches(&self, ui: &mut Ui) {
        let Some(bar) = &self.chrome.find else {
            return;
        };
        let fragments = &self.edit.renderer.fragments;
        let (Some(first), Some(last)) = (
            fragments.iter().map(|f| f.source_range.0).min(),
            fragments.iter().map(|f| f.source_range.1).max(),
        ) else {
            return;
        };
        let matches = bar.find.matches();
        let from = matches.partition_point(|found| found.1 < first);
        let to = matches.partition_point(|found| found.0 <= last);
        let theme = self.edit.renderer.theme;
        let other = theme.neutral_fg().gamma_multiply(0.14);
        let current = if theme.dark() {
            theme.fg().yellow.gamma_multiply(0.32)
        } else {
            theme.dim.yellow.gamma_multiply(0.45)
        };
        for found in &matches[from..to.max(from)] {
            let color = if Some(*found) == bar.find.current() {
                current
            } else {
                other
            };
            self.edit.show_range(ui, *found, color);
        }
    }

    /// Whether the selection toolbar shows: an editable Markdown note with
    /// the keyboard and a selection, outside a pointer drag and an input
    /// method's composition. A press on the toolbar takes the keyboard
    /// from the text until the click lands, so it keeps showing then.
    fn selection_toolbar_shows(&self, ctx: &Context) -> bool {
        let selection = self.edit.renderer.buffer.current.selection;
        if !self.formattable()
            || selection.is_empty()
            || self.edit.in_progress_selection.is_some()
            || self.edit.renderer.doc.composition().is_some()
        {
            return false;
        }
        let on_toolbar = self.chrome.selection_toolbar.is_some_and(|rect| {
            ctx.input(|input| {
                let pointer = &input.pointer;
                let at = pointer.press_origin().or(pointer.interact_pos());
                (pointer.any_down() || pointer.any_released())
                    && at.is_some_and(|at| rect.contains(at))
            })
        });
        self.focused(ctx) || on_toolbar
    }

    /// The small toolbar over a selection: bold, italic, underline,
    /// strikethrough and link.
    pub(crate) fn show_selection_toolbar(&mut self, ctx: &Context) {
        if !self.selection_toolbar_shows(ctx) {
            self.chrome.selection_toolbar = None;
            return;
        }
        let selection = self.edit.renderer.buffer.current.selection;
        let text_rect = self.chrome.text_rect.unwrap_or(Rect::EVERYTHING);
        let rects: Vec<Rect> = self
            .edit
            .range_rects((selection.start(), selection.end()))
            .into_iter()
            .filter(|rect| rect.intersects(text_rect))
            .collect();
        let (Some(top), Some(bottom)) = (
            rects.iter().min_by(|a, b| a.top().total_cmp(&b.top())),
            rects
                .iter()
                .max_by(|a, b| a.bottom().total_cmp(&b.bottom())),
        ) else {
            self.chrome.selection_toolbar = None;
            return;
        };
        // Above the selection, or below it when the text's top edge, with
        // the toolbar and find bar beyond it, leaves no room.
        let height = self
            .chrome
            .selection_toolbar
            .map_or(36.0, |rect| rect.height());
        let width = self
            .chrome
            .selection_toolbar
            .map_or(188.0, |rect| rect.width());
        let bounds = if text_rect.is_finite() {
            text_rect.intersect(ctx.content_rect())
        } else {
            ctx.content_rect()
        };
        let (pos, pivot) = if top.top() - height - 6.0 >= text_rect.top() {
            let x = clamp_popover_x(top.left(), width, bounds, 6.0);
            (Pos2::new(x, top.top() - 6.0), egui::Align2::LEFT_BOTTOM)
        } else {
            let x = clamp_popover_x(bottom.left(), width, bounds, 6.0);
            (Pos2::new(x, bottom.bottom() + 6.0), egui::Align2::LEFT_TOP)
        };
        let theme = self.edit.renderer.theme;
        let apple = self.edit.renderer.mac_keys();
        let mut run = None;
        let tools = inline_tools().into_iter().chain([tool(
            Command::Format(Format::Link),
            Icon::Link,
            "Link",
        )]);
        let area = egui::Area::new(self.id().with("selection-toolbar"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .pivot(pivot)
            .show(ctx, |ui| {
                popover_frame(theme).show(ui, |ui| {
                    let builder = UiBuilder::new()
                        .accessibility_role(Role::Toolbar)
                        .accessibility_label(word(ui.ctx(), "Selection formatting"));
                    crate::node_bounds::bounded_scope(ui, builder, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for tool in tools {
                                let hover = named_with_shortcut(
                                    word(ui.ctx(), tool.name),
                                    tool.command,
                                    apple,
                                );
                                let pressed = Some(self.pressed(tool.command));
                                let clicked = glyph_button(ui, theme, &tool.glyph, pressed, true)
                                    .on_hover_text(hover)
                                    .accessible_name(word(ui.ctx(), tool.name))
                                    .clicked();
                                if clicked {
                                    run = Some(tool.command);
                                }
                            }
                        });
                    });
                });
            });
        self.chrome.selection_toolbar = Some(area.response.rect);
        if let Some(command) = run {
            self.run_tool(ctx, command);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_find_bar_names_its_keys_as_the_platform_writes_them() {
        assert_eq!(
            named_with_key("Previous match", Key::Enter, true, true),
            "Previous match (\u{21e7}\u{21a9})"
        );
        assert_eq!(
            named_with_key("Previous match", Key::Enter, true, false),
            "Previous match (Shift+Enter)"
        );
        assert_eq!(
            named_with_key("Next match", Key::Enter, false, true),
            "Next match (\u{21a9})"
        );
        assert_eq!(
            named_with_key("Close", Key::Escape, false, true),
            "Close (\u{238b})"
        );
        assert_eq!(
            named_with_key("Close", Key::Escape, false, false),
            "Close (Esc)"
        );
    }

    #[test]
    fn a_shortcut_with_return_reads_as_macos_writes_it() {
        let check = keymap::Shortcut::command(keymap::Key::Enter);
        assert_eq!(shortcut_text(check, true), "\u{2318}\u{21a9}");
        assert_eq!(shortcut_text(check, false), "Ctrl+Enter");
    }

    #[test]
    fn clamp_popover_x_keeps_popover_inside_bounds() {
        let bounds = Rect::from_min_max(Pos2::new(100.0, 0.0), Pos2::new(500.0, 400.0));
        assert_eq!(clamp_popover_x(420.0, 200.0, bounds, 6.0), 294.0);
        assert_eq!(clamp_popover_x(50.0, 200.0, bounds, 6.0), 106.0);
        assert_eq!(clamp_popover_x(200.0, 200.0, bounds, 6.0), 200.0);
    }
}
