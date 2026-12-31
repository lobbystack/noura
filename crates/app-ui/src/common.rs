//! Pieces more than one screen uses: the loading state, buttons
//! and the New workspace form.

use app_core::i18n::Lang;
use editor_egui::node_bounds::set_bounds;
use egui::{
    Color32, Frame, Id, InnerResponse, Rect, Response, RichText, Sense, Spinner, Stroke, Ui,
    UiBuilder, Widget, WidgetInfo, accesskit::Role, vec2,
};

use crate::theme::{
    HAIRLINE, SPACE_0, SPACE_2, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_48,
    card_radius, control_radius, control_sm_radius, margin, margin_xy, surface_shadow,
};
use crate::{
    icons::{self, Icon},
    theme::{BODY_SIZE, ICON_SMALL, ICON_XS, Palette, SUPPORTING_SIZE, Weight, font, pill, radius},
    toasts,
};

/// Gives a container's AccessKit node its place on screen, with
/// [`editor_egui::node_bounds`], which says why egui leaves it without one.
pub(crate) trait NodeBounds {
    /// [`Ui::scope_builder`], with the scope's node bounded by the rect its
    /// contents take.
    fn bounded_scope<R>(
        &mut self,
        builder: UiBuilder,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R>;

    /// [`Ui::scope_builder`], with the scope's node bounded by the rect its
    /// contents return beside their value.
    fn bounded_scope_by<R>(
        &mut self,
        builder: UiBuilder,
        add_contents: impl FnOnce(&mut Ui) -> (R, Rect),
    ) -> InnerResponse<R>;

    /// Bounds this `Ui`'s node by `rect`, for a child laid out at a fixed
    /// rect with [`Ui::new_child`]. Pass the rect the child was given, so
    /// that a child with nothing in it still has a place.
    fn set_node_bounds(&self, rect: Rect);

    /// Bounds the node of the egui panel this `Ui` fills by the part of the
    /// panel that shows. egui creates a panel's node inside `Panel::show`
    /// and returns no way to reach it, so call this first thing in the
    /// panel's contents.
    fn set_panel_bounds(&self);
}

impl NodeBounds for Ui {
    fn bounded_scope<R>(
        &mut self,
        builder: UiBuilder,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<R> {
        editor_egui::node_bounds::bounded_scope(self, builder, add_contents)
    }

    fn bounded_scope_by<R>(
        &mut self,
        builder: UiBuilder,
        add_contents: impl FnOnce(&mut Ui) -> (R, Rect),
    ) -> InnerResponse<R> {
        editor_egui::node_bounds::bounded_scope_by(self, builder, add_contents)
    }

    fn set_node_bounds(&self, rect: Rect) {
        set_bounds(self.ctx(), self.unique_id(), rect);
    }

    fn set_panel_bounds(&self) {
        if !editor_egui::node_bounds::is_on(self.ctx()) {
            return;
        }
        let panel = self
            .stack()
            .iter()
            .find(|frame| frame.kind().is_some_and(|kind| kind.is_panel()));
        if let Some(panel) = panel {
            let shown = panel.max_rect.intersect(self.clip_rect());
            set_bounds(self.ctx(), panel.unique_id, shown);
        }
    }
}

fn lang_id() -> Id {
    Id::unique("display-language")
}

/// Keep the display language in `ctx`, for what draws without the app.
pub(crate) fn set_lang(ctx: &egui::Context, lang: Lang) {
    if self::lang(ctx) != lang {
        ctx.data_mut(|data| data.insert_temp(lang_id(), lang));
        editor_egui::words::set_words(ctx, crate::editor_words::words(lang));
    }
}

/// The display language of the window `ctx` draws.
pub(crate) fn lang(ctx: &egui::Context) -> Lang {
    ctx.data(|data| data.get_temp(lang_id()))
        .unwrap_or_default()
}

/// `text`, a message `app-core` worded, in the display language.
pub(crate) fn message<'a>(ctx: &egui::Context, text: &'a str) -> std::borrow::Cow<'a, str> {
    lang(ctx).message(text)
}

/// A label with a message `app-core` worded, in the display language.
pub(crate) fn message_label(ui: &mut Ui, text: &str) -> Response {
    let text = message(ui.ctx(), text);
    ui.label(text.as_ref())
}

pub(crate) fn loading(ui: &mut Ui) {
    let lang = crate::common::lang(ui.ctx());
    ui.centered_and_justified(|ui| {
        Spinner::new().size(24.0).ui(ui).accessible_name(lang.pick(
            "Opening workspace",
            "Ouverture de l'espace de travail",
            "Abriendo el espacio de trabajo",
        ));
    });
}

/// The legacy app's primary button: dark on light, light on dark.
pub(crate) fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    Btn::new(text)
        .variant(Variant::Default)
        .enabled(enabled)
        .show(ui)
}

/// Supporting text in the muted color.
pub(crate) fn muted(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    ui.label(
        RichText::new(text)
            .size(SUPPORTING_SIZE)
            .color(palette.muted_foreground),
    )
}

/// Visual style variants for [`Btn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variant {
    /// Ink primary button: dark on light, light on dark.
    Default,
    /// Elevated control surface with a hairline border.
    Outline,
    /// Elevated control surface with a hairline border.
    Secondary,
    /// Transparent at rest, accent fill on hover.
    Ghost,
    /// Tinted fill in the destructive color.
    Destructive,
}

/// Size tokens for [`Btn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Size {
    /// 24 px high with smaller text, for a corner card.
    Xs,
    /// 28 px high.
    Sm,
    /// 32 px high.
    Default,
    /// 40 px high, for the one button a whole dialog leads to.
    Lg,
}

impl Size {
    pub(crate) fn height(self) -> f32 {
        match self {
            Self::Xs => 24.0,
            Self::Sm => crate::theme::ROW_HEIGHT,
            Self::Default => crate::theme::CONTROL_HEIGHT,
            Self::Lg => 40.0,
        }
    }

    /// The side padding without and with a leading icon, and the gap
    /// between icon and text.
    pub(crate) fn padding(self) -> (f32, f32, f32) {
        match self {
            Self::Xs => (SPACE_8, SPACE_6, SPACE_4), // half-step: a small card's padding
            Self::Sm => (SPACE_12, SPACE_8, SPACE_4),
            Self::Default | Self::Lg => (SPACE_12, SPACE_8, SPACE_6), // half-step: an icon beside its label
        }
    }

    fn text_size(self) -> f32 {
        match self {
            Self::Xs => SUPPORTING_SIZE,
            Self::Sm | Self::Default | Self::Lg => BODY_SIZE,
        }
    }

    fn icon_size(self) -> f32 {
        ICON_SMALL
    }
}

/// A Noura button with an optional leading icon, or an icon-only button
/// with its text as its accessible name.
pub(crate) struct Btn<'a> {
    text: &'a str,
    name: Option<&'a str>,
    icon: Option<Icon>,
    variant: Variant,
    size: Size,
    enabled: bool,
    icon_only: bool,
    width: Option<f32>,
    centered: bool,
    current: bool,
    fill: Option<Color32>,
    quiet: bool,
    solid: bool,
}

impl<'a> Btn<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            name: None,
            icon: None,
            variant: Variant::Outline,
            size: Size::Default,
            enabled: true,
            icon_only: false,
            width: None,
            centered: false,
            current: false,
            fill: None,
            quiet: false,
            solid: false,
        }
    }

    /// A square button that shows `icon` and reads as `label`.
    pub(crate) fn icon_only(icon: Icon, label: &'a str) -> Self {
        Self {
            icon: Some(icon),
            icon_only: true,
            variant: Variant::Ghost,
            ..Self::new(label)
        }
    }

    /// Reads as `name`, which says more than the text does where the row
    /// shows the rest.
    pub(crate) fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub(crate) fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Stretch to `width` with the icon and text at the start, as a nav
    /// item does.
    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Center the label (and optional icon) inside an explicit `width`.
    pub(crate) fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// Tell screen readers this button stands for the page that shows,
    /// as a nav item does.
    pub(crate) fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Fill the button with `color` while it isn't hovered.
    pub(crate) fn fill(mut self, color: Color32) -> Self {
        self.fill = Some(color);
        self
    }

    /// Draw it muted while it isn't hovered, beside other muted controls.
    pub(crate) fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Draw its icon filled in, where the outline reads as something else.
    pub(crate) fn solid(mut self) -> Self {
        self.solid = true;
        self
    }

    /// What's left of the row for a field before this button, so the two
    /// end exactly at the row's end.
    pub(crate) fn room_before(&self, ui: &Ui) -> f32 {
        (ui.available_width() - self.measure(ui) - ui.spacing().item_spacing.x).max(0.0)
    }

    /// How wide the button draws, so a row can leave it room.
    pub(crate) fn measure(&self, ui: &Ui) -> f32 {
        let height = self.size.height();
        let (pad, pad_icon, gap) = self.size.padding();
        if self.icon_only {
            return self.width.unwrap_or(height);
        }
        let font = font(ui.ctx(), self.size.text_size(), Weight::Medium);
        let text = ui
            .painter()
            .layout_no_wrap(self.text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x;
        let natural = match self.icon {
            Some(_) => pad_icon + self.size.icon_size() + gap + text + pad,
            None => pad * 2.0 + text,
        };
        self.width.unwrap_or(natural).max(natural.min(height))
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let enabled = self.enabled && ui.is_enabled();
        let height = self.size.height();
        let (pad, pad_icon, gap) = self.size.padding();
        let icon_size = self.size.icon_size();
        let font = font(ui.ctx(), self.size.text_size(), Weight::Medium);
        let galley = (!self.icon_only).then(|| match self.width {
            Some(width) => {
                let room = width
                    - pad
                    - if self.icon.is_some() {
                        pad_icon + icon_size + gap
                    } else {
                        pad
                    };
                egui::WidgetText::from(RichText::new(self.text).font(font.clone())).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Truncate),
                    room.max(0.0),
                    egui::TextStyle::Button,
                )
            }
            None => ui.painter().layout_no_wrap(
                self.text.to_owned(),
                font.clone(),
                Color32::PLACEHOLDER,
            ),
        });
        let natural = match (&galley, self.icon) {
            (None, _) => height,
            (Some(galley), Some(_)) => pad_icon + icon_size + gap + galley.size().x + pad,
            (Some(galley), None) => pad * 2.0 + galley.size().x,
        };
        let width = self.width.unwrap_or(natural).max(natural.min(height));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let label = self.name.unwrap_or(self.text);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        if self.current {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_aria_current(egui::accesskit::AriaCurrent::Page);
            });
        }
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        let corner = if self.icon_only || !matches!(self.size, Size::Xs | Size::Sm) {
            control_radius()
        } else {
            control_sm_radius()
        };
        let (mut fill, mut text, stroke) = match self.variant {
            Variant::Default => (
                if pressed {
                    palette.primary.gamma_multiply(0.74)
                } else if hovered {
                    palette.primary.gamma_multiply(0.86)
                } else {
                    palette.primary
                },
                palette.primary_foreground,
                None,
            ),
            Variant::Outline | Variant::Secondary => (
                if pressed {
                    mix(palette.control_hover, palette.foreground, 0.04)
                } else if hovered {
                    palette.control_hover
                } else {
                    palette.control
                },
                palette.foreground,
                Some(palette.border),
            ),
            Variant::Ghost => (
                if pressed {
                    mix(palette.accent, palette.foreground, 0.05)
                } else if hovered {
                    palette.accent
                } else {
                    Color32::TRANSPARENT
                },
                palette.foreground,
                None,
            ),
            Variant::Destructive => (
                palette
                    .destructive
                    .gamma_multiply(match (pressed, hovered, dark) {
                        (true, _, false) => 0.25,
                        (true, _, true) => 0.36,
                        (false, false, false) => 0.1,
                        (false, true, false) | (false, false, true) => 0.2,
                        (false, true, true) => 0.3,
                    }),
                palette.destructive,
                None,
            ),
        };
        if let Some(color) = self.fill {
            if pressed {
                fill = mix(color, palette.foreground, 0.06);
            } else if !hovered {
                fill = color;
            }
        }
        if self.quiet && !hovered && !response.has_focus() {
            text = palette.muted_foreground;
        }
        let mut stroke = stroke.map(|color| Stroke::new(HAIRLINE, color));
        if !enabled {
            fill = fill.gamma_multiply(0.5);
            text = text.gamma_multiply(0.5);
            stroke = stroke.map(|stroke| Stroke::new(HAIRLINE, stroke.color.gamma_multiply(0.5)));
        }
        let painter = ui.painter();
        let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
        painter.rect(
            paint_rect,
            corner,
            fill,
            stroke.unwrap_or(Stroke::NONE),
            egui::StrokeKind::Inside,
        );
        if response.has_focus() {
            focus_ring(painter, paint_rect, corner, &palette);
        }
        let mut x = if self.icon_only {
            rect.center().x - icon_size / 2.0
        } else if self.centered {
            let content = galley.as_ref().map_or(0.0, |galley| galley.size().x)
                + if self.icon.is_some() {
                    icon_size + gap
                } else {
                    0.0
                };
            rect.center().x - content / 2.0
        } else if self.icon.is_some() {
            rect.left() + pad_icon
        } else if self.width.is_some() {
            rect.left() + pad
        } else {
            rect.center().x - galley.as_ref().map_or(0.0, |galley| galley.size().x) / 2.0
        };
        if let Some(icon) = self.icon {
            let square = egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - icon_size / 2.0),
                vec2(icon_size, icon_size),
            );
            icons::paint(painter, icon, square, text, self.solid);
            x += icon_size + gap;
        }
        if let Some(galley) = galley {
            let y = rect.center().y - galley.size().y / 2.0;
            painter.galley(egui::pos2(x, y), galley, text);
        }
        response
    }
}

/// Start a row at least `height` tall, where [`row_text`] and the controls
/// after it share one middle however tall the text is.
pub(crate) fn centered_row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), height);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, add).inner
}

/// The text of a row, `width` wide: one or more lines that sit together in
/// the row's middle. egui centers a row's widgets, but starts a column in
/// it from the top, so a column shorter than the row needs the space over
/// it. That takes the column's height, which this keeps from the last
/// frame; when it changes, the frame is drawn again before it shows.
pub(crate) fn row_text<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let id = ui.next_auto_id().with("row-text");
    let row = ui.max_rect().height();
    let known = ui.data(|data| data.get_temp::<f32>(id));
    ui.vertical(|ui| {
        ui.set_width(width);
        let spacing_y = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        let above = known.map_or(0.0, |known| ((row - known) / 2.0).max(0.0));
        ui.add_space(above);
        let top = ui.cursor().top();
        let text = ui
            .scope(|ui| {
                ui.spacing_mut().item_spacing.y = spacing_y;
                ui.set_width(width);
                add(ui)
            })
            .inner;
        let height = ui.min_rect().bottom() - top;
        if known.is_none_or(|known| (known - height).abs() > 0.1) {
            ui.data_mut(|data| data.insert_temp(id, height));
            ui.ctx().request_discard("a row's text changed height");
        }
        // Match the space above so a row without a taller control stays
        // vertically centered instead of shrinking up to the text bottom.
        ui.add_space(above);
        text
    })
    .inner
}

/// Whether focus shows, as CSS's `:focus-visible` decides: after the
/// keyboard moved, until the pointer presses.
pub(crate) fn focus_visible(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(focus_visible_id()))
        .unwrap_or(false)
}

fn focus_visible_id() -> egui::Id {
    egui::Id::unique("focus-visible")
}

/// Note this frame's input for [`focus_visible`]: only keyboard navigation
/// keys and unmodified Space or Enter reveal the ring, so shortcut chords
/// like `Cmd+,` and plain typing never leave a stuck focus halo.
pub(crate) fn track_focus_visible(ctx: &egui::Context) {
    let change = ctx.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let chord =
                    modifiers.command || modifiers.mac_cmd || modifiers.ctrl || modifiers.alt;
                let nav = matches!(
                    key,
                    egui::Key::Tab
                        | egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight
                        | egui::Key::Home
                        | egui::Key::End
                        | egui::Key::PageUp
                        | egui::Key::PageDown
                );
                let activate =
                    !modifiers.shift && matches!(key, egui::Key::Space | egui::Key::Enter);
                (!chord && (nav || activate)).then_some(true)
            }
            egui::Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    if let Some(visible) = change {
        ctx.data_mut(|data| data.insert_temp(focus_visible_id(), visible));
    }
}

/// The focus ring: a hairline ring border with a soft 3 px brand halo. It
/// draws only while focus shows (see [`focus_visible`]).
pub(crate) fn focus_ring(
    painter: &egui::Painter,
    rect: egui::Rect,
    corner: egui::CornerRadius,
    palette: &Palette,
) {
    if !focus_visible(painter.ctx()) {
        return;
    }
    painter.rect_stroke(
        rect.expand(1.5),
        crate::theme::focus_halo_radius(corner),
        Stroke::new(3.0, palette.ring.gamma_multiply(0.3)),
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        rect,
        corner,
        Stroke::new(HAIRLINE, palette.ring),
        egui::StrokeKind::Inside,
    );
}

/// `a` with `amount` of `b` mixed in, interpolating unpremultiplied channels
/// and alpha so translucent colors stay valid premultiplied sRGB.
pub(crate) fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let unpremul = |c: Color32| {
        let [r, g, b, a] = c.to_array();
        if a == 0 {
            None
        } else {
            let af = a as f32;
            Some([
                (r as f32 / af).clamp(0.0, 1.0),
                (g as f32 / af).clamp(0.0, 1.0),
                (b as f32 / af).clamp(0.0, 1.0),
                af / 255.0,
            ])
        }
    };
    let (Some([ar, ag, ab, aa]), Some([br, bg, bb, ba])) = (unpremul(a), unpremul(b)) else {
        return match (unpremul(a), unpremul(b)) {
            (Some([ar, ag, ab, aa]), None) => {
                let oa = aa * (1.0 - t);
                let alpha = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
                let ch = |v: f32| ((v * oa * 255.0).round().clamp(0.0, 255.0) as u8).min(alpha);
                Color32::from_rgba_premultiplied(ch(ar), ch(ag), ch(ab), alpha)
            }
            (None, Some([br, bg, bb, ba])) => {
                let oa = ba * t;
                let alpha = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
                let ch = |v: f32| ((v * oa * 255.0).round().clamp(0.0, 255.0) as u8).min(alpha);
                Color32::from_rgba_premultiplied(ch(br), ch(bg), ch(bb), alpha)
            }
            _ => Color32::TRANSPARENT,
        };
    };
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let oa = lerp(aa, ba);
    let alpha = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
    let channel =
        |x: f32, y: f32| ((lerp(x, y) * oa * 255.0).round().clamp(0.0, 255.0) as u8).min(alpha);
    Color32::from_rgba_premultiplied(channel(ar, br), channel(ag, bg), channel(ab, bb), alpha)
}

/// A 32 by 20 toggle switch with a sliding white thumb. It reads as a
/// switch named `label` and returns whether it changed.
pub(crate) fn switch(ui: &mut Ui, on: &mut bool, label: &str, enabled: bool) -> Response {
    let palette = Palette::of(ui.ctx());
    let enabled = enabled && ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(SWITCH, sense);
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let checked = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, checked, label));
    paint_switch(ui, rect, &response, checked, enabled);
    if response.has_focus() {
        focus_ring(ui.painter(), rect, pill(), &palette);
    }
    response
}

/// The size of a [`switch`].
pub(crate) const SWITCH: egui::Vec2 = vec2(32.0, 20.0);

/// The track of a [`switch`] that's off: as dark as an empty checkbox's
/// edge, so it stands out from the card or the page under it.
pub(crate) fn switch_off(palette: &Palette) -> Color32 {
    palette.box_edge
}

/// Paint a [`switch`] in `rect` for `response`, which may be a whole row
/// that turns it on and off.
pub(crate) fn paint_switch(ui: &Ui, rect: Rect, response: &Response, on: bool, enabled: bool) {
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    if ui.is_rect_visible(rect) {
        let pressed = enabled && response.is_pointer_button_down_on();
        let how_on = if crate::theme::prefers_reduced_motion(ui.ctx()) {
            f32::from(on)
        } else {
            ui.ctx().animate_bool_responsive(response.id, on)
        };
        let painter = ui.painter();
        let base_track = mix(switch_off(&palette), palette.brand, how_on);
        let track = if pressed {
            mix(base_track, palette.foreground, 0.08)
        } else {
            base_track
        };
        let fade = |color: Color32| {
            if enabled {
                color
            } else {
                color.gamma_multiply(0.5)
            }
        };
        let paint_rect = if pressed { rect.shrink(0.5) } else { rect };
        painter.rect_filled(paint_rect, pill(), fade(track));
        let inner = paint_rect.shrink(2.0);
        let thumb_radius = if pressed { 7.5 } else { 8.0 };
        let x = egui::lerp(
            inner.left() + thumb_radius..=inner.right() - thumb_radius,
            how_on,
        );
        let center = egui::pos2(x, inner.center().y);
        painter.circle_filled(
            center + vec2(0.0, 1.0),
            thumb_radius,
            fade(Color32::from_black_alpha(if dark { 64 } else { 28 })),
        );
        painter.circle_filled(center, thumb_radius, fade(Color32::WHITE));
    }
}

/// A row of joined buttons, one per option, with the chosen one filled:
/// the legacy outline toggle group, for a choice of a few short options.
/// Each is a radio button to screen readers. Returns whether you picked
/// another option.
pub(crate) fn segmented<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    chosen: &mut T,
) -> bool {
    let options: Vec<_> = options
        .iter()
        .map(|(value, label)| (value.clone(), *label, None))
        .collect();
    segmented_with_icons(ui, &options, chosen)
}

/// [`segmented`] with an icon before each option's label.
pub(crate) fn segmented_with_icons<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    chosen: &mut T,
) -> bool {
    segmented_responses(ui, options, chosen).0
}

fn segmented_option_width(ui: &Ui, font: &egui::FontId, label: &str, has_icon: bool) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::PLACEHOLDER)
        .size()
        .x;
    let icon_width = if has_icon {
        crate::theme::ICON_SMALL + SPACE_4
    } else {
        0.0
    };
    (text + icon_width + 2.0 * SPACE_8).max(crate::theme::ROW_HEIGHT)
}

/// How wide [`segmented_toggles`] draws `options`, so a row can leave it
/// room.
pub(crate) fn segmented_toggles_width<T>(ui: &Ui, options: &[(T, &str, Option<Icon>)]) -> f32 {
    if options.is_empty() {
        return 0.0;
    }
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    options
        .iter()
        .map(|(_, label, icon)| segmented_option_width(ui, &font, label, icon.is_some()))
        .sum::<f32>()
        + 2.0 * track_pad
}

fn paint_segmented_track(painter: &egui::Painter, rect: Rect, palette: &Palette) {
    painter.rect(
        rect,
        control_radius(),
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
}

fn paint_segmented_option(
    ui: &Ui,
    response: &Response,
    selected: bool,
    icon: Option<Icon>,
    galley: std::sync::Arc<egui::Galley>,
    palette: &Palette,
) {
    let painter = ui.painter();
    let rect = response.rect;
    let enabled = ui.is_enabled();
    let dark = ui.visuals().dark_mode;
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let thumb_rect = if pressed { rect.shrink(0.5) } else { rect };
    let thumb_corner = control_sm_radius();
    if selected {
        painter.add(surface_shadow(dark).as_shape(thumb_rect, thumb_corner));
        let fill = if pressed {
            mix(palette.surface, palette.foreground, 0.05)
        } else {
            palette.surface
        };
        painter.rect_filled(thumb_rect, thumb_corner, fill);
    } else if pressed {
        painter.rect_filled(
            thumb_rect,
            thumb_corner,
            mix(palette.accent, palette.foreground, 0.05),
        );
    } else if hovered {
        painter.rect_filled(thumb_rect, thumb_corner, palette.accent);
    }
    if response.has_focus() {
        focus_ring(painter, thumb_rect, thumb_corner, palette);
    }
    let icon_width = if icon.is_some() {
        crate::theme::ICON_SMALL + SPACE_4
    } else {
        0.0
    };
    let ink = if selected || hovered || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let ink = if enabled {
        ink
    } else {
        ink.gamma_multiply(0.5)
    };
    let mut x = rect.center().x - (galley.size().x + icon_width) / 2.0;
    if let Some(icon) = icon {
        let square = egui::Rect::from_min_size(
            egui::pos2(x, rect.center().y - crate::theme::ICON_SMALL / 2.0),
            vec2(crate::theme::ICON_SMALL, crate::theme::ICON_SMALL),
        );
        icons::paint(painter, icon, square, ink, false);
        x += icon_width;
    }
    let y = rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(x, y), galley, ink);
}

/// [`segmented_with_icons`], with each option's response, so a caller can
/// open a menu from one, in the options' order.
pub(crate) fn segmented_responses<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    chosen: &mut T,
) -> (bool, Vec<Response>) {
    if options.is_empty() {
        return (false, Vec::new());
    }
    let mut responses = Vec::with_capacity(options.len());
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let mut picked = None;
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    let height = crate::theme::ROW_HEIGHT;
    let option_height = height - 2.0 * track_pad;
    let width = segmented_toggles_width(ui, options);
    let (track_rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(track_rect) {
        paint_segmented_track(ui.painter(), track_rect, &palette);
    }
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(track_rect.shrink(track_pad))
            .layout(layout),
    );
    inner.spacing_mut().item_spacing.x = SPACE_0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    for (value, label, icon) in options {
        let selected = *chosen == *value;
        let galley =
            inner
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER);
        let option_width = segmented_option_width(&inner, &font, label, icon.is_some());
        let (rect, response) = inner.allocate_exact_size(vec2(option_width, option_height), sense);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
        if inner.is_rect_visible(rect) {
            paint_segmented_option(&inner, &response, selected, *icon, galley, &palette);
        }
        if response.clicked() && !selected {
            picked = Some(value.clone());
        }
        responses.push(response);
    }
    let changed = match picked {
        Some(value) => {
            *chosen = value;
            true
        }
        None => false,
    };
    (changed, responses)
}

/// A recessed track of toggle buttons, one per option, each showing an
/// elevated thumb while it is on: the segmented control's shape for
/// independent filters. Each reads as a toggle button named for its label.
/// Returns whether any flipped.
pub(crate) fn segmented_toggles<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    on: &mut [bool],
) -> bool {
    if options.is_empty() {
        return false;
    }
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    let height = crate::theme::ROW_HEIGHT;
    let option_height = height - 2.0 * track_pad;
    let width = segmented_toggles_width(ui, options);
    let (track_rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(track_rect) {
        paint_segmented_track(ui.painter(), track_rect, &palette);
    }
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(track_rect.shrink(track_pad))
            .layout(layout),
    );
    inner.spacing_mut().item_spacing.x = SPACE_0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut changed = false;
    for (index, (_, label, icon)) in options.iter().enumerate() {
        let selected = on.get(index).copied().unwrap_or(false);
        let galley =
            inner
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER);
        let option_width = segmented_option_width(&inner, &font, label, icon.is_some());
        let (rect, response) = inner.allocate_exact_size(vec2(option_width, option_height), sense);
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, *label));
        if inner.is_rect_visible(rect) {
            paint_segmented_option(&inner, &response, selected, *icon, galley, &palette);
        }
        if response.clicked()
            && let Some(state) = on.get_mut(index)
        {
            *state = !selected;
            changed = true;
        }
    }
    changed
}

/// A Settings field's label: 14 px medium.
pub(crate) fn field_label(ui: &mut Ui, text: &str) -> Response {
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    ui.label(RichText::new(text).font(font))
}

/// A Settings field's description: 14 px in the muted color.
pub(crate) fn description(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .size(BODY_SIZE)
                .color(palette.muted_foreground),
        )
        .wrap(),
    )
}

/// What the app calls the page `id`, which registered as `title`: Files is
/// the kernel's own page, so Noura translates it here.
pub(crate) fn page_title(id: &str, title: &str, lang: app_core::i18n::Lang) -> String {
    if id == app_core::FILES_PAGE {
        lang.pick("Files", "Fichiers", "Archivos").to_owned()
    } else {
        title.to_owned()
    }
}

/// What the tab bar and the side panel call `tab`.
pub(crate) fn tab_title(tab: &app_core::Tab, lang: app_core::i18n::Lang) -> String {
    page_title(tab.page_id().unwrap_or_default(), tab.title(), lang)
}

/// A centered empty state: a heading and an optional description, with
/// room around them.
pub(crate) fn empty_state(ui: &mut Ui, icon: Option<Icon>, title: &str, text: Option<&str>) {
    empty_state_with(ui, icon, title, text, None::<fn(&mut Ui)>);
}

/// [`empty_state`] with controls under the description, such as a
/// plugin's buttons. The gap before them shows only when there are some.
pub(crate) fn empty_state_with(
    ui: &mut Ui,
    _icon: Option<Icon>,
    title: &str,
    text: Option<&str>,
    controls: Option<impl FnOnce(&mut Ui)>,
) {
    let palette = Palette::of(ui.ctx());
    let remaining = (ui.clip_rect().bottom() - ui.cursor().top()).max(0.0);
    let content_height = 24.0
        + if text.is_some() { 36.0 } else { 0.0 }
        + if controls.is_some() { 40.0 } else { 0.0 };
    let top = ((remaining - content_height) * 0.42).max(SPACE_48);
    let available = ui.available_width().max(SPACE_0);
    let max_text_width = available.min(384.0);
    let left_pad = ((available - max_text_width) * 0.5).max(SPACE_0);
    ui.vertical(|ui| {
        ui.set_width(available);
        ui.add_space(top);
        ui.spacing_mut().item_spacing.y = SPACE_8;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_0;
            ui.add_space(left_pad);
            ui.allocate_ui_with_layout(
                vec2(max_text_width, SPACE_0),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_max_width(max_text_width);
                    ui.add(
                        egui::Label::new(RichText::new(title).font(font(
                            ui.ctx(),
                            crate::theme::TITLE_SIZE,
                            Weight::Semibold,
                        )))
                        .wrap(),
                    );
                    if let Some(text) = text {
                        ui.add(
                            egui::Label::new(
                                RichText::new(text)
                                    .size(BODY_SIZE)
                                    .color(palette.muted_foreground),
                            )
                            .wrap(),
                        );
                    }
                    if let Some(controls) = controls {
                        ui.add_space(SPACE_8);
                        controls(ui);
                    }
                },
            );
        });
        ui.add_space(SPACE_48);
    });
}

/// A row of a card that opens `url`: its title and an arrow pointing out.
/// It reads as a link named `title`.
pub(crate) fn link_item(ui: &mut Ui, title: &str, url: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, title));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        if response.is_pointer_button_down_on() {
            let fill = mix(palette.control_hover, palette.foreground, 0.04);
            painter.rect_filled(rect, corner, fill);
        } else if response.hovered() {
            painter.rect_filled(rect, corner, palette.control_hover);
        }
        if response.has_focus() {
            focus_ring(painter, rect, corner, &palette);
        }
        let galley = painter.layout_no_wrap(title.to_owned(), font, palette.foreground);
        painter.galley(
            egui::pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.foreground,
        );
        let square = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 12.0 - 8.0, rect.center().y),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(
            painter,
            icons::ARROW_UP_RIGHT,
            square,
            palette.muted_foreground,
            false,
        );
    }
    response.on_hover_text(url)
}

/// A Settings group heading: 13 px medium in the muted color so it stays
/// calmer than 14 px row labels inside cards.
pub(crate) fn settings_heading(ui: &mut Ui, title: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    ui.label(
        RichText::new(title)
            .font(font(ui.ctx(), crate::theme::SIDEBAR_SIZE, Weight::Medium))
            .color(palette.muted_foreground),
    )
}

/// An elevated surface card with zero inner margin so row lists with
/// hairline dividers sit flush inside.
pub(crate) fn section_card(ctx: &egui::Context) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == egui::Theme::Dark;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(card_radius())
        .inner_margin(margin(SPACE_0))
        .shadow(surface_shadow(dark))
}

/// A flush Settings card for stacked rows separated by edge-to-edge hairlines.
pub(crate) fn settings_list_card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    section_card(ui.ctx()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = SPACE_0;
        add(ui);
    });
}

/// A single Settings row with 16 px horizontal and 12 px vertical padding and
/// a minimum 28 px content height, giving single-line rows a 52 px pitch.
pub(crate) fn settings_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .inner_margin(margin_xy(SPACE_16, SPACE_12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            centered_row(ui, crate::theme::ROW_HEIGHT, add)
        })
        .inner
}

/// A flush edge-to-edge 1 px hairline divider between rows in a
/// [`settings_list_card`].
pub(crate) fn settings_divider(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    ui.painter().hline(
        ui.max_rect().x_range(),
        ui.cursor().top(),
        Stroke::new(HAIRLINE, palette.border),
    );
}

/// How wide [`dropdown_open`] or [`dropdown_outlined`] draws `choice`, so a
/// row can leave it room.
pub(crate) fn dropdown_width(ui: &Ui, choice: &str) -> f32 {
    Btn::new(choice).size(Size::Sm).measure(ui) + SPACE_16
}

fn dropdown_with_variant(
    ui: &mut Ui,
    choice: &str,
    label: &str,
    variant: Variant,
    open: bool,
) -> Response {
    let palette = Palette::of(ui.ctx());
    let mut button = Btn::new(choice).variant(variant).size(Size::Sm);
    if open && variant == Variant::Ghost {
        button = button.fill(palette.accent);
    }
    let width = dropdown_width(ui, choice).min(ui.available_width());
    let trigger = button.width(width).show(ui);
    let caret = egui::Rect::from_center_size(
        egui::pos2(trigger.rect.right() - SPACE_16, trigger.rect.center().y),
        vec2(ICON_XS, ICON_XS),
    );
    icons::paint(
        ui.painter(),
        icons::CARET_DOWN,
        caret,
        palette.muted_foreground,
        false,
    );
    ui.ctx().accesskit_node_builder(trigger.id, |node| {
        node.set_role(Role::ComboBox);
        node.set_label(label);
        node.set_value(choice);
        node.set_has_popup(egui::accesskit::HasPopup::Listbox);
    });
    trigger
}

/// The borderless ghost trigger of a Settings menu that picks one choice:
/// transparent at rest, subtle accent pill on hover or while its popup is open.
pub(crate) fn dropdown_open(ui: &mut Ui, choice: &str, label: &str, open: bool) -> Response {
    dropdown_with_variant(ui, choice, label, Variant::Ghost, open)
}

/// An outlined dropdown button for standalone form pickers beside inputs or
/// buttons.
pub(crate) fn dropdown_outlined(ui: &mut Ui, choice: &str, label: &str) -> Response {
    dropdown_with_variant(ui, choice, label, Variant::Outline, false)
}

/// A single-line Settings row with `label` on the left and a right-aligned
/// borderless ghost dropdown trigger showing the active option. Returns the
/// clicked option (including when the user clicks the currently selected one,
/// so callers like Sound can preview it).
pub(crate) fn setting_dropdown<T: Clone + PartialEq>(
    ui: &mut Ui,
    label: &str,
    options: &[(T, &str, Option<Icon>)],
    current: &T,
) -> Option<T> {
    let current_label = options
        .iter()
        .find(|(value, _, _)| value == current)
        .or_else(|| options.first())
        .map_or("", |(_, text, _)| *text);
    let label_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let has_icon = options.iter().any(|(_, _, icon)| icon.is_some());
    let widest = options
        .iter()
        .map(|(_, text, _)| {
            ui.painter()
                .layout_no_wrap((*text).to_owned(), label_font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let icon_room = if has_icon {
        ICON_SMALL + crate::theme::spacing(ui.ctx()).gap_icon
    } else {
        SPACE_0
    };
    let inner_width = (widest + icon_room + 44.0).ceil().clamp(180.0, 280.0);
    let mut picked = None;
    centered_row(ui, crate::theme::ROW_HEIGHT, |ui| {
        field_label(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let popup_id = ui.make_persistent_id(("setting-dropdown-popup", label));
            let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
            let trigger = dropdown_open(ui, current_label, label, open);
            egui::Popup::menu(&trigger)
                .id(popup_id)
                .width(inner_width + SPACE_8)
                .frame(menu_frame(ui.ctx()))
                .align(egui::RectAlign::BOTTOM_END)
                .gap(SPACE_4)
                .show(|ui| {
                    ui.set_width(inner_width);
                    ui.spacing_mut().item_spacing.y = SPACE_0;
                    let mut draw_items = |ui: &mut Ui| {
                        for (value, text, icon) in options {
                            if menu_item(ui, *icon, text, None, value == current, true).clicked() {
                                picked = Some(value.clone());
                                ui.close();
                            }
                        }
                    };
                    if options.len() > 8 {
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, draw_items);
                    } else {
                        draw_items(ui);
                    }
                });
        });
    });
    picked
}

/// A single-line Settings row with `label` on the left and a right-aligned
/// borderless ghost value button ending in a right chevron (`›`) that opens
/// a dialog.
pub(crate) fn setting_chevron_row(ui: &mut Ui, label: &str, value: &str) -> Response {
    centered_row(ui, crate::theme::ROW_HEIGHT, |ui| {
        field_label(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = Btn::new(value).variant(Variant::Ghost).size(Size::Sm);
            let width = dropdown_width(ui, value).min(ui.available_width());
            let response = button.width(width).show(ui);
            let caret = egui::Rect::from_center_size(
                egui::pos2(response.rect.right() - SPACE_16, response.rect.center().y),
                vec2(ICON_XS, ICON_XS),
            );
            icons::paint(
                ui.painter(),
                icons::CARET_RIGHT,
                caret,
                Palette::of(ui.ctx()).muted_foreground,
                false,
            );
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_role(Role::Button);
                node.set_label(label);
                node.set_value(value);
                node.set_has_popup(egui::accesskit::HasPopup::Dialog);
            });
            response
        })
        .inner
    })
}

/// A subtle inline callout frame with soft brand tint and a hairline border.
pub(crate) fn callout_frame(ctx: &egui::Context) -> Frame {
    status_callout(ctx, false)
}

/// A semantic inline callout frame: destructive or soft brand tint, a
/// matching hairline border, 6 px corners, and 12 by 8 px padding.
pub(crate) fn status_callout(ctx: &egui::Context, destructive: bool) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == egui::Theme::Dark;
    let (fill, border) = if destructive {
        (
            palette
                .destructive
                .gamma_multiply(if dark { 0.14 } else { 0.08 }),
            palette
                .destructive
                .gamma_multiply(if dark { 0.36 } else { 0.24 }),
        )
    } else {
        (palette.brand_soft, palette.border)
    };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(HAIRLINE, border))
        .corner_radius(control_sm_radius())
        .inner_margin(margin_xy(SPACE_12, SPACE_8))
}

/// Paint a rotating circular arc spinner inside `rect`, holding a static arc
/// when reduced motion is enabled and requesting repaints only while animating.
pub(crate) fn paint_spinner(ui: &mut Ui, rect: Rect, color: Color32) {
    paint_spinner_every(ui, rect, color, std::time::Duration::from_millis(16));
}

/// [`paint_spinner`], requesting animation frames no faster than `interval`.
pub(crate) fn paint_spinner_every(
    ui: &mut Ui,
    rect: Rect,
    color: Color32,
    interval: std::time::Duration,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let radius = rect.width().min(rect.height()) * 0.5 - 1.5;
    if radius <= 0.0 {
        return;
    }
    let stroke_width = (rect.width().min(rect.height()) * 0.1).clamp(1.5, 2.5);
    let center = rect.center();
    ui.painter().circle_stroke(
        center,
        radius,
        Stroke::new(stroke_width, color.gamma_multiply(0.2)),
    );
    let reduced = crate::theme::prefers_reduced_motion(ui.ctx());
    let start_angle = if reduced {
        -std::f32::consts::FRAC_PI_2
    } else {
        ui.ctx().request_repaint_after(interval);
        let time = ui.input(|input| input.time) as f32;
        (time * 4.5) % std::f32::consts::TAU
    };
    let sweep = std::f32::consts::PI * 1.45;
    let segments = 24;
    let points: Vec<egui::Pos2> = (0..=segments)
        .map(|i| {
            let angle = start_angle + sweep * (i as f32 / segments as f32);
            egui::pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(stroke_width, color)));
}

/// A menu's frame: Noura's popover container with 4 px around its items.
pub(crate) fn menu_frame(ctx: &egui::Context) -> Frame {
    crate::theme::popover_frame(ctx)
}

/// What a menu item shows before its text.
pub(crate) enum Leading<'a> {
    None,
    Icon(Icon),
    /// A workspace's square.
    Mark(&'a app_core::WorkspaceMark),
}

/// One item of a legacy menu: an optional icon, its text with an optional
/// second line, and a check when `checked`. It fills on hover.
pub(crate) fn menu_item(
    ui: &mut Ui,
    icon: Option<Icon>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
) -> Response {
    let leading = icon.map_or(Leading::None, Leading::Icon);
    menu_item_with(ui, leading, text, detail, checked, enabled)
}

/// An icon-only button at a menu row's trailing end.
pub(crate) struct MenuAction<'a> {
    pub(crate) icon: Icon,
    pub(crate) label: &'a str,
    pub(crate) enabled: bool,
    /// The button stays filled while its menu is open.
    pub(crate) active: bool,
}

/// [`menu_item`] with a workspace's square or an icon before its text.
pub(crate) fn menu_item_with(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
) -> Response {
    menu_row(ui, leading, text, detail, checked, enabled, false, None).0
}

/// A menu item for a destructive action, drawn in the destructive color.
pub(crate) fn destructive_menu_item(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    menu_row(ui, Leading::None, text, None, false, enabled, true, None).0
}

/// [`menu_item_with`] with an icon-only button at its trailing end, in the
/// slot the checkmark uses. Returns the row's response and the button's.
pub(crate) fn menu_item_with_action(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    enabled: bool,
    action: MenuAction<'_>,
) -> (Response, Response) {
    let (row, action) = menu_row(
        ui,
        leading,
        text,
        detail,
        false,
        enabled,
        false,
        Some(action),
    );
    (row, action.expect("the row drew its action"))
}

#[allow(clippy::too_many_arguments)]
fn menu_row(
    ui: &mut Ui,
    leading: Leading<'_>,
    text: &str,
    detail: Option<&str>,
    checked: bool,
    enabled: bool,
    destructive: bool,
    action: Option<MenuAction<'_>>,
) -> (Response, Option<Response>) {
    let palette = Palette::of(ui.ctx());
    let roles = crate::theme::spacing(ui.ctx());
    let icon_room = crate::theme::ICON_SMALL + roles.gap_icon;
    let has_leading = !matches!(leading, Leading::None);
    let enabled = enabled && ui.is_enabled();
    let width = ui.available_width();
    let title_font = font(
        ui.ctx(),
        BODY_SIZE,
        if detail.is_some() {
            Weight::Medium
        } else {
            Weight::Regular
        },
    );
    let text_width = match action {
        Some(_) => {
            let trail =
                crate::theme::ICON_SMALL + crate::theme::ROW_HEIGHT / 2.0 + roles.gap_inline;
            width - roles.inset_row - if has_leading { icon_room } else { SPACE_0 } - trail
        }
        None => width - 16.0 - if has_leading { icon_room } else { 0.0 } - 24.0,
    };
    let title = egui::WidgetText::from(RichText::new(text).font(title_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        text_width,
        egui::TextStyle::Body,
    );
    let description = detail;
    let detail = detail.map(|detail| {
        egui::WidgetText::from(RichText::new(detail).size(SUPPORTING_SIZE)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            text_width,
            egui::TextStyle::Small,
        )
    });
    let height = match &detail {
        Some(detail) => 12.0 + title.size().y + 2.0 + detail.size().y,
        None => crate::theme::MENU_ROW,
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, enabled, text));
    if let Some(detail) = description {
        ui.ctx().accesskit_node_builder(response.id, |builder| {
            builder.set_description(detail);
        });
    }
    if checked {
        ui.ctx()
            .accesskit_node_builder(response.id, |builder| builder.set_selected(true));
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if enabled {
            if response.is_pointer_button_down_on() {
                painter.rect_filled(
                    rect,
                    control_radius(),
                    mix(palette.accent, palette.foreground, 0.05),
                );
            } else if response.hovered() || response.has_focus() {
                painter.rect_filled(rect, control_radius(), palette.accent);
            }
        }
        let fade = |color: Color32| {
            if enabled {
                color
            } else {
                color.gamma_multiply(0.5)
            }
        };
        let mut x = rect.left() + roles.inset_row;
        let square = egui::Rect::from_min_size(
            egui::pos2(
                x,
                rect.top()
                    + (if detail.is_some() {
                        8.0
                    } else {
                        height / 2.0 - 8.0
                    }),
            ),
            vec2(crate::theme::ICON_SMALL, crate::theme::ICON_SMALL),
        );
        match leading {
            Leading::None => {}
            Leading::Icon(icon) => {
                icons::paint(painter, icon, square, fade(palette.muted_foreground), false);
            }
            Leading::Mark(mark) => paint_mark(painter, square, mark),
        }
        if has_leading {
            x += icon_room;
        }
        let title_ink = if destructive {
            palette.destructive
        } else {
            palette.foreground
        };
        match detail {
            Some(detail) => {
                let y = rect.top() + 6.0;
                let below = y + title.size().y + 2.0;
                painter.galley(egui::pos2(x, y), title, fade(title_ink));
                painter.galley(egui::pos2(x, below), detail, fade(palette.muted_foreground));
            }
            None => {
                let y = rect.center().y - title.size().y / 2.0;
                painter.galley(egui::pos2(x, y), title, fade(title_ink));
            }
        }
        if checked {
            let square = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                vec2(ICON_SMALL, ICON_SMALL),
            );
            icons::paint(painter, icons::CHECK, square, palette.foreground, false);
        }
    }
    let action = action.map(|action| {
        let slot = egui::Rect::from_center_size(
            egui::pos2(rect.right() - crate::theme::ICON_SMALL, rect.center().y),
            vec2(crate::theme::ROW_HEIGHT, crate::theme::ROW_HEIGHT),
        );
        let mut slot_ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("menu-action", action.label))
                .max_rect(slot),
        );
        let mut button = Btn::icon_only(action.icon, action.label)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .enabled(action.enabled);
        if action.active {
            let fill = if ui.visuals().dark_mode {
                palette.muted.gamma_multiply(0.5)
            } else {
                palette.muted
            };
            button = button.fill(fill);
        }
        button.show(&mut slot_ui)
    });
    (response, action)
}

/// Paint a workspace's square in `rect`: its initial on a neutral muted tile
/// with a hairline border, using `control_sm_radius()` at rail size.
pub(crate) fn paint_mark(
    painter: &egui::Painter,
    rect: egui::Rect,
    mark: &app_core::WorkspaceMark,
) {
    let ctx = painter.ctx();
    let palette = Palette::of(ctx);
    let corner = if rect.width() >= crate::theme::ICON {
        control_sm_radius()
    } else {
        radius(0.4)
    };
    painter.rect(
        rect,
        corner,
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
    let size = (rect.height() * 0.55).round();
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        &mark.initial,
        font(ctx, size, Weight::Semibold),
        palette.foreground,
    );
}

/// A label over a menu's items, in the muted color.
pub(crate) fn menu_label(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 24.0;
        ui.add_space(SPACE_8);
        ui.label(
            RichText::new(text)
                .size(SUPPORTING_SIZE)
                .color(palette.muted_foreground),
        );
    });
}

/// A line between a menu's groups, edge to edge.
pub(crate) fn menu_separator(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    ui.add_space(SPACE_4);
    let rect = ui.max_rect().expand2(vec2(4.0, 0.0));
    let y = ui.cursor().top();
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(HAIRLINE, palette.border));
    ui.add_space(SPACE_6); // half-step: a menu separator's space under its line
}

pub(crate) use crate::theme::TITLE_BAR_HEIGHT;

/// Let `rect`, an empty part of the title bar row, move the window when
/// dragged, do what the system's setting says when double-clicked and ask
/// for the window menu when right-clicked, as a title bar does.
pub(crate) fn title_bar_area(ui: &mut Ui, rect: egui::Rect, id: &str) {
    let response = ui.interact(rect, Id::unique(("title-bar", id)), Sense::click_and_drag());
    if response.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        let key = double_click_key(ui.ctx().viewport_id());
        ui.ctx().data_mut(|data| data.insert_temp(key, true));
        ui.ctx().request_repaint();
    }
    if response.secondary_clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let key = window_menu_key(ui.ctx().viewport_id());
        ui.ctx().data_mut(|data| data.insert_temp(key, at));
        ui.ctx().request_repaint();
    }
}

fn window_menu_key(viewport: egui::ViewportId) -> Id {
    Id::unique(("window-menu", viewport))
}

fn double_click_key(viewport: egui::ViewportId) -> Id {
    Id::unique(("title-bar-double-click", viewport))
}

/// Whether a double-click on the title bar row of the window `viewport`
/// asked for the title bar's action since the last call. What that does,
/// zoom, fill, minimize or nothing, is the system's setting, which the
/// desktop shell reads.
pub fn take_title_bar_double_click(ctx: &egui::Context, viewport: egui::ViewportId) -> bool {
    let key = double_click_key(viewport);
    ctx.data_mut(|data| {
        let asked = data.get_temp::<bool>(key).unwrap_or(false);
        data.remove::<bool>(key);
        asked
    })
}

/// Where a right click on the title bar row of the window `viewport` asked
/// for the window menu since the last call, in points from the window's
/// top-left corner. egui has no command for the menu, so the desktop shell
/// shows it.
pub fn take_window_menu_request(
    ctx: &egui::Context,
    viewport: egui::ViewportId,
) -> Option<egui::Pos2> {
    let key = window_menu_key(viewport);
    ctx.data_mut(|data| {
        let at = data.get_temp::<egui::Pos2>(key);
        data.remove::<egui::Pos2>(key);
        at
    })
}

/// A dialog's frame: Noura's modal container with 24 px inner padding.
pub(crate) fn dialog_frame(ctx: &egui::Context) -> Frame {
    crate::theme::modal_frame(ctx).inner_margin(margin(SPACE_24))
}

/// The dim behind a legacy dialog.
pub(crate) const BACKDROP: Color32 = Color32::from_black_alpha(77);

/// A dialog's title: 16 px semibold, so it leads what the dialog says.
pub(crate) fn dialog_title(ui: &mut Ui, text: &str) -> Response {
    ui.label(RichText::new(text).font(font(ui.ctx(), crate::theme::TITLE_SIZE, Weight::Semibold)))
}

/// The legacy dialog footer: 24 points under what the dialog says, its
/// buttons in a row at its end, 8 points apart, in the order given, so the
/// keyboard meets them left to right. Returns each button's response.
pub(crate) fn dialog_footer(ui: &mut Ui, buttons: Vec<Btn<'_>>) -> Vec<Response> {
    ui.add_space((24.0 - ui.spacing().item_spacing.y).max(0.0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let widths: f32 = buttons.iter().map(|button| button.measure(ui)).sum();
        let gaps = 8.0 * buttons.len().saturating_sub(1) as f32;
        // The space before the first button is followed by one more gap.
        ui.add_space((ui.available_width() - widths - gaps - 8.0).max(0.0));
        buttons.into_iter().map(|button| button.show(ui)).collect()
    })
    .inner
}

/// A badge: a 20 px pill with muted fill, hairline border, and 12 px medium text.
pub(crate) fn badge(ui: &mut Ui, text: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        palette.foreground,
    );
    let (rect, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 16.0, 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect(
            rect,
            pill(),
            palette.muted,
            Stroke::new(HAIRLINE, palette.border),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            rect.center() - galley.size() / 2.0,
            galley,
            palette.foreground,
        );
    }
    response
}

/// Whether a click on `modal`'s backdrop, outside it, asks it to close.
/// Escape closes the dialogs app-core keeps the state of through
/// [`app_core::App::escape`] instead; see [`crate::escape`].
pub(crate) fn clicked_outside<T>(modal: &egui::ModalResponse<T>) -> bool {
    modal.backdrop_response.clicked() || modal.response.should_close()
}

/// A legacy dialog: centered over the dimmed window in the legacy
/// dialog frame.
pub(crate) fn dialog(ctx: &egui::Context, id: Id) -> BoundedModal {
    BoundedModal::new(id, dialog_frame(ctx), BACKDROP)
}

/// An egui modal that keeps the ID it was made with, so the dialog node
/// egui gives it under that ID gets its place on screen: the modal's
/// frame, without the backdrop.
pub(crate) struct BoundedModal {
    modal: egui::Modal,
    id: Id,
    frame: Frame,
    centered: bool,
}

impl BoundedModal {
    /// A modal with the ID `id`, drawn in `frame` and centered over a
    /// backdrop of `backdrop`.
    pub(crate) fn new(id: Id, frame: Frame, backdrop: Color32) -> Self {
        let modal = egui::Modal::new(id).frame(frame).backdrop_color(backdrop);
        Self {
            modal,
            id,
            frame,
            centered: true,
        }
    }

    /// The same modal, placed at `offset` from `align` in the window
    /// rather than centered.
    pub(crate) fn anchor(self, align: egui::Align2, offset: egui::Vec2) -> Self {
        let area = egui::Modal::default_area(self.id).anchor(align, offset);
        Self {
            modal: self.modal.area(area),
            centered: false,
            ..self
        }
    }

    /// [`egui::Modal::show`], with the modal's node bounded by its frame. A
    /// centered modal moves up when it would meet the corner's cards.
    pub(crate) fn show<R>(
        mut self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::ModalResponse<R> {
        let window = ctx.content_rect();
        if self.centered
            && let Some(last) = ctx.memory(|memory| memory.area_rect(self.id))
        {
            let middle = Rect::from_center_size(window.center(), last.size());
            let offset = toasts::clear_of_cards(ctx, middle).min - middle.min;
            self = self.anchor(egui::Align2::CENTER_CENTER, offset);
        }
        #[expect(
            clippy::disallowed_methods,
            reason = "the one call that bounds the modal's node"
        )]
        let shown = self.modal.show(ctx, |ui| {
            let inner = add_contents(ui);
            (inner, ui.min_rect())
        });
        let (inner, content) = shown.inner;
        let drawn = self.frame.widget_rect(content);
        set_bounds(ctx, self.id, drawn);
        // A modal as large as the window, as onboarding's is, moves what's
        // in it instead.
        if drawn.size() != window.size() {
            toasts::dialog_drew(ctx, drawn);
        }
        egui::ModalResponse {
            response: shown.response,
            backdrop_response: shown.backdrop_response,
            inner,
            is_top_modal: shown.is_top_modal,
            any_popup_open: shown.any_popup_open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key press shows the focus ring, and a click puts it away before
    /// anything draws, so a click never leaves one.
    #[test]
    fn focus_shows_for_the_keyboard_and_never_for_a_click() {
        let ctx = egui::Context::default();
        let after = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                events,
                ..egui::RawInput::default()
            };
            let mut visible = false;
            let mut output = ctx.run_ui(input, |ui| {
                track_focus_visible(ui.ctx());
                visible = focus_visible(ui.ctx());
            });
            // No renderer takes the textures in.
            output.textures_delta.clear();
            visible
        };
        assert!(!after(Vec::new()));
        let tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(after(vec![tab]));
        assert!(after(Vec::new()), "it stays while the keyboard moves");
        let click = |pressed| egui::Event::PointerButton {
            pos: egui::pos2(10.0, 10.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(!after(vec![click(true)]));
        assert!(!after(vec![click(false)]));
        let cmd_comma = egui::Event::Key {
            key: egui::Key::Comma,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        };
        assert!(!after(vec![cmd_comma]));
        let letter = egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(!after(vec![letter]));
        let shift_tab = egui::Event::Key {
            key: egui::Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        };
        assert!(after(vec![shift_tab]));
        assert!(!after(vec![click(true)]));
        let arrow = egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(after(vec![arrow]));
        assert!(!after(vec![click(true)]));
        let space = egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        assert!(after(vec![space]));
    }

    #[test]
    fn shared_surface_frames_use_design_tokens() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);

        ctx.set_theme(egui::Theme::Light);
        let light = Palette::light();
        let section = section_card(&ctx);
        assert_eq!(section.fill, light.surface);
        assert_eq!(section.corner_radius, card_radius());
        assert_eq!(section.stroke, Stroke::new(HAIRLINE, light.border));
        assert_eq!(section.inner_margin, margin(SPACE_0));
        assert_eq!(section.shadow, surface_shadow(false));

        let callout = callout_frame(&ctx);
        assert_eq!(callout.fill, light.brand_soft);
        assert_eq!(callout.corner_radius, control_sm_radius());
        assert_eq!(callout.stroke, Stroke::new(HAIRLINE, light.border));
        assert_eq!(callout.inner_margin, margin_xy(SPACE_12, SPACE_8));

        let toast = crate::theme::toast_frame(&ctx);
        assert_eq!(toast.fill, light.surface);
        assert_eq!(toast.corner_radius, card_radius());
        assert_eq!(toast.stroke, Stroke::new(HAIRLINE, light.border));
        assert_eq!(toast.inner_margin, margin(SPACE_16));
        assert_eq!(toast.shadow, crate::theme::toast_shadow(false));

        ctx.set_theme(egui::Theme::Dark);
        let dark = Palette::dark();
        assert_eq!(section_card(&ctx).fill, dark.surface);
        assert_eq!(section_card(&ctx).shadow, surface_shadow(true));
        assert_eq!(callout_frame(&ctx).fill, dark.brand_soft);

        ctx.set_theme(egui::Theme::Light);
        let dialog = dialog_frame(&ctx);
        assert_eq!(dialog.fill, light.popover);
        assert_eq!(dialog.corner_radius, crate::theme::modal_radius());
        assert_eq!(dialog.inner_margin, margin(SPACE_24));
        assert_eq!(dialog.shadow, crate::theme::modal_shadow(false));
        let menu = menu_frame(&ctx);
        assert_eq!(menu.fill, light.popover);
        assert_eq!(menu.corner_radius, crate::theme::menu_radius());
        assert_eq!(menu.inner_margin, margin(SPACE_4));
        assert_eq!(menu.shadow, crate::theme::popup_shadow(false));

        let alert = status_callout(&ctx, true);
        assert_eq!(alert.fill, light.destructive.gamma_multiply(0.08));
        assert_eq!(
            alert.stroke,
            Stroke::new(HAIRLINE, light.destructive.gamma_multiply(0.24))
        );

        ctx.set_theme(egui::Theme::Dark);
        assert_eq!(dialog_frame(&ctx).shadow, crate::theme::modal_shadow(true));
        assert_eq!(menu_frame(&ctx).shadow, crate::theme::popup_shadow(true));
        let dark_alert = status_callout(&ctx, true);
        assert_eq!(dark_alert.fill, dark.destructive.gamma_multiply(0.14));
        assert_eq!(
            dark_alert.stroke,
            Stroke::new(HAIRLINE, dark.destructive.gamma_multiply(0.36))
        );
    }

    #[test]
    fn mix_keeps_valid_premultiplied_alpha() {
        for palette in [Palette::light(), Palette::dark()] {
            for t in [0.0, 0.06, 0.25, 0.5, 1.0] {
                let mixed = mix(palette.brand_soft, palette.foreground, t);
                let [r, g, b, a] = mixed.to_array();
                assert!(r <= a && g <= a && b <= a, "{mixed:?} at t={t}");
            }
        }
        let half_red = mix(Color32::TRANSPARENT, Color32::from_rgb(255, 0, 0), 0.5);
        assert_eq!(half_red, Color32::from_rgba_premultiplied(128, 0, 0, 128));
    }

    #[test]
    fn paint_spinner_respects_reduced_motion() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let rect = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(20.0, 20.0));

        // Let egui's initial font/layout repaints settle before checking spinner repaints.
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        for _ in 0..3 {
            let mut warmup = ctx.run_ui(egui::RawInput::default(), |_| {});
            warmup.textures_delta.clear();
        }
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_spinner(ui, rect, Palette::light().foreground);
        });
        let reduced_delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.textures_delta.clear();
        assert!(
            reduced_delay > std::time::Duration::from_secs(1),
            "{reduced_delay:?}"
        );

        ctx.all_styles_mut(|style| style.animation_time = 0.2);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint_spinner(ui, rect, Palette::light().foreground);
        });
        let animated_delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        output.textures_delta.clear();
        assert!(
            animated_delay <= std::time::Duration::from_millis(16),
            "{animated_delay:?}"
        );
    }
}
