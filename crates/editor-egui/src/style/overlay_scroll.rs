//! Overlay (floating) scrollbars — Files, search, folder pickers, markdown,
//! chat, PDF.
//!
//! Idle hidden; reveal on content scroll or thumb hover/drag; fade after leave.
//! A host may set [`SIDEBAR_RESIZING_LATCH`] to force-hide while a split is dragged.
//!
//! egui `ScrollArea`: [`prepare`], then [`note_offset`] and
//! [`note_bar_interaction`]. Custom bars (affine markdown): [`tick`] + [`paint`].

use std::time::Duration;

use egui::{Context, Id, Rect, Ui};

use crate::palette::ThemeExt;

/// How long the bar stays fully visible before easing out.
const HOLD_SECS: f64 = 0.60;

/// Duration of the smooth fade-out after [`HOLD_SECS`].
const FADE_OUT_SECS: f64 = 0.25;

/// Total time the bar stays visible and grabable after scroll/leave.
const FADE_SECS: f64 = HOLD_SECS + FADE_OUT_SECS;

/// Host sets this while a sidebar splitter is mid-drag.
pub const SIDEBAR_RESIZING_LATCH: &str = "lb_sidebar_resizing";

/// Overlay thumb width, matching Noura's slim floating scrollbars.
pub const BAR_WIDTH: f32 = 4.0;

/// Gap from the scroller's right edge.
pub const BAR_INSET: f32 = 4.0;

/// Corner radius for a 4px pill.
const BAR_RADIUS: f32 = 2.0;

/// Thumb opacities matching the app's scrollbars (no track on hover/drag).
const THUMB_IDLE: f32 = 0.35;
const THUMB_INTERACT: f32 = 0.60;

#[derive(Clone, Copy)]
struct State {
    last_offset_y: f32,
    last_active: f64,
    thumb_held: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            last_offset_y: f32::NAN,
            last_active: f64::NEG_INFINITY,
            thumb_held: false,
        }
    }
}

fn separator_dragging(ui: &Ui) -> bool {
    ui.ctx().data(|d| {
        d.get_temp::<bool>(Id::unique(SIDEBAR_RESIZING_LATCH))
            .unwrap_or(false)
    })
}

pub fn bar_held(ctx: &Context, scroll_area_id: Id) -> bool {
    (0..2).any(|d| {
        let bar_id = scroll_area_id.with(d);
        ctx.is_being_dragged(bar_id)
            || ctx
                .read_response(bar_id)
                .is_some_and(|r| r.hovered() || r.dragged())
    })
}

/// Whether the overlay would paint this frame (recent scroll, or thumb held).
/// Custom bars use this to skip hit-testing a hidden thumb so it cannot
/// steal body/handle drags.
pub fn is_shown(ui: &Ui, id: Id) -> bool {
    if separator_dragging(ui) {
        return false;
    }
    let now = ui.input(|i| i.time);
    let st = ui
        .ctx()
        .data(|d| d.get_temp::<State>(id))
        .unwrap_or_default();
    st.thumb_held || now - st.last_active < FADE_SECS
}

/// Current visibility opacity in `0.0..=1.0`, easing out smoothly unless
/// reduced motion is enabled (`animation_time <= 0.0`).
pub fn fade_opacity(ui: &Ui, id: Id) -> f32 {
    if separator_dragging(ui) {
        return 0.0;
    }
    let st = ui
        .ctx()
        .data(|d| d.get_temp::<State>(id))
        .unwrap_or_default();
    if st.thumb_held {
        return 1.0;
    }
    let elapsed = ui.input(|i| i.time) - st.last_active;
    if elapsed >= FADE_SECS {
        return 0.0;
    }
    if elapsed <= HOLD_SECS || ui.ctx().global_style().animation_time <= 0.0 {
        return 1.0;
    }
    let t = ((elapsed - HOLD_SECS) / FADE_OUT_SECS).clamp(0.0, 1.0) as f32;
    1.0 - t * t * (3.0 - 2.0 * t)
}

fn request_hide_repaint(ui: &Ui, id: Id) {
    let now = ui.input(|i| i.time);
    let st = ui
        .ctx()
        .data(|d| d.get_temp::<State>(id))
        .unwrap_or_default();
    if !is_shown(ui, id) || st.thumb_held {
        return;
    }
    let elapsed = (now - st.last_active).max(0.0);
    if ui.ctx().global_style().animation_time <= 0.0 {
        let remaining = (FADE_SECS - elapsed).max(1.0 / 120.0);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(remaining));
    } else if elapsed < HOLD_SECS {
        let until_fade = (HOLD_SECS - elapsed).max(1.0 / 120.0);
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(until_fade));
    } else {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(1.0 / 60.0));
    }
}

fn apply_egui_style(ui: &mut Ui, show: bool, opacity: f32) {
    let ink = ui.ctx().get_lb_theme().neutral_fg();
    {
        let style = ui.style_mut();
        for w in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            w.corner_radius = egui::CornerRadius::same(BAR_RADIUS as u8);
            w.expansion = 0.0;
            w.fg_stroke.color = ink;
            w.bg_fill = ink;
            w.weak_bg_fill = ink;
        }
    }

    let scroll = &mut ui.style_mut().spacing.scroll;
    scroll.floating = true;
    scroll.bar_outer_margin = BAR_INSET;
    scroll.dormant_handle_opacity = 0.0;
    scroll.dormant_background_opacity = 0.0;
    scroll.foreground_color = true;

    if show {
        // Same numbers as [`paint_faded`]. Width 0 when hidden so a faded egui
        // thumb cannot steal hits (affine bars skip `interact` when idle).
        scroll.floating_width = BAR_WIDTH;
        scroll.bar_width = BAR_WIDTH;
        scroll.active_handle_opacity = THUMB_IDLE * opacity;
        scroll.active_background_opacity = 0.0;
        scroll.interact_handle_opacity = THUMB_INTERACT * opacity;
        scroll.interact_background_opacity = 0.0;
    } else {
        scroll.floating_width = 0.0;
        scroll.bar_width = 0.0;
        scroll.active_handle_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_handle_opacity = 0.0;
        scroll.interact_background_opacity = 0.0;
    }
}

/// Call inside a `ui.scope` so widget visuals stay local. Custom bars
/// should use [`tick`] + [`paint_faded`] instead.
pub fn prepare(ui: &mut Ui, id: Id) {
    request_hide_repaint(ui, id);
    let show = is_shown(ui, id);
    let opacity = fade_opacity(ui, id);
    apply_egui_style(ui, show, opacity);
}

pub fn note_offset(ui: &Ui, id: Id, offset_y: f32) {
    let now = ui.input(|i| i.time);
    ui.ctx().data_mut(|d| {
        let st = d.get_temp_mut_or_default::<State>(id);
        if st.last_offset_y.is_nan() {
            st.last_offset_y = offset_y;
            return;
        }
        if (offset_y - st.last_offset_y).abs() > 0.25 {
            st.last_active = now;
            st.last_offset_y = offset_y;
        }
    });
}

pub fn note_bar_interaction(ui: &Ui, id: Id, bar_held: bool) {
    let now = ui.input(|i| i.time);
    let left = ui.ctx().data_mut(|d| {
        let st = d.get_temp_mut_or_default::<State>(id);
        let was = st.thumb_held;
        st.thumb_held = bar_held;
        if bar_held || was {
            st.last_active = now;
        }
        was && !bar_held
    });
    if left {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(FADE_SECS));
    }
}

/// Note scroll + bar hover, return whether the overlay should paint this frame.
///
/// For custom (non-egui) bars. Call after reading this frame's offset / hover,
/// then [`paint`] when the result is true.
pub fn tick(ui: &mut Ui, id: Id, offset_y: f32, bar_held: bool) -> bool {
    note_offset(ui, id, offset_y);
    note_bar_interaction(ui, id, bar_held);
    request_hide_repaint(ui, id);
    is_shown(ui, id)
}

/// Overlay thumb without a hover track.
pub fn paint(ui: &Ui, _track: Rect, thumb: Rect, interact: bool) {
    paint_faded(ui, thumb, interact, 1.0);
}

/// Overlay thumb without a hover track, scaled by `opacity` in `0.0..=1.0`.
pub fn paint_faded(ui: &Ui, thumb: Rect, interact: bool, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return;
    }
    let ink = ui.ctx().get_lb_theme().neutral_fg();
    let thumb_a = if interact { THUMB_INTERACT } else { THUMB_IDLE };
    ui.painter()
        .rect_filled(thumb, BAR_RADIUS, ink.gamma_multiply(thumb_a * opacity));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_and_fade_respect_reduced_motion() {
        assert_eq!(BAR_WIDTH, 4.0);
        assert_eq!(BAR_INSET, 4.0);
        assert_eq!(BAR_RADIUS, 2.0);

        let ctx = Context::default();
        let id = Id::unique("scroll_fade_test");
        ctx.data_mut(|d| {
            d.insert_temp(
                id,
                State {
                    last_offset_y: 10.0,
                    last_active: 1.0,
                    thumb_held: false,
                },
            );
        });

        let mut mid = 0.0;
        crate::tests::run_frame(
            &ctx,
            egui::RawInput {
                time: Some(1.0 + HOLD_SECS + FADE_OUT_SECS * 0.5),
                ..Default::default()
            },
            |ui| {
                mid = fade_opacity(ui, id);
            },
        );
        assert!(
            (mid - 0.5).abs() < 0.01,
            "expected mid-fade ~0.5, got {mid}"
        );

        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut reduced = 0.0;
        crate::tests::run_frame(
            &ctx,
            egui::RawInput {
                time: Some(1.0 + HOLD_SECS + FADE_OUT_SECS * 0.5),
                ..Default::default()
            },
            |ui| {
                reduced = fade_opacity(ui, id);
            },
        );
        assert_eq!(reduced, 1.0);
    }
}
