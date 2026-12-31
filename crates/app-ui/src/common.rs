//! Shared runtime and layout helpers plus temporary delegating shims into
//! [`crate::kit`] for screens awaiting Phase 2 migration.

use app_core::i18n::Lang;
use editor_egui::node_bounds::set_bounds;
use egui::{Color32, Id, InnerResponse, Rect, Response, Stroke, Ui, UiBuilder, vec2};

use crate::theme::{HAIRLINE, Palette};

pub(crate) use crate::theme::TITLE_BAR_HEIGHT;

// Temporary Phase 2 shims delegating directly into `crate::kit`.
pub(crate) use crate::kit::separator::hline as settings_divider;
#[cfg(test)]
pub(crate) use crate::kit::{dialog_frame, switch_off};

/// A 52 px Settings row shim delegating to [`crate::kit::ListRow::show`].
pub(crate) fn settings_row<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    crate::kit::ListRow::show(ui, add)
}
pub(crate) use crate::kit::{
    BACKDROP, BoundedModal, Button as Btn, Leading, MenuAction, SWITCH, Size, Variant,
    callout_frame, clicked_outside, description, dialog, dialog_footer, dialog_title,
    empty_state_with, loading, menu_frame, menu_item, menu_item_with, menu_item_with_action,
    menu_label, menu_separator, muted, paint_mark, paint_spinner, paint_switch, primary_button,
    row_label as field_label, section_card, segmented, segmented_toggles_width, status_callout,
    switch,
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

/// What the app calls the page `id`, which registered as `title`: Files is
/// the kernel's own page, so Noura translates it here.
pub(crate) fn page_title(id: &str, title: &str, lang: Lang) -> String {
    if id == app_core::FILES_PAGE {
        lang.pick("Files", "Fichiers", "Archivos").to_owned()
    } else {
        title.to_owned()
    }
}

/// What the tab bar and the side panel call `tab`.
pub(crate) fn tab_title(tab: &app_core::Tab, lang: Lang) -> String {
    page_title(tab.page_id().unwrap_or_default(), tab.title(), lang)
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

fn focus_visible_id() -> Id {
    Id::unique("focus-visible")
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
    rect: Rect,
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

/// Let `rect`, an empty part of the title bar row, move the window when
/// dragged, do what the system's setting says when double-clicked and ask
/// for the window menu when right-clicked, as a title bar does.
pub(crate) fn title_bar_area(ui: &mut Ui, rect: Rect, id: &str) {
    let response = ui.interact(
        rect,
        Id::unique(("title-bar", id)),
        egui::Sense::click_and_drag(),
    );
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
/// asked for the title bar's action since the last call.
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
/// top-left corner.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{
        SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24, card_radius, control_sm_radius,
        margin, margin_xy, surface_shadow,
    };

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
