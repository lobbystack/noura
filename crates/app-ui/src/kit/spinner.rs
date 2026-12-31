//! Animated circular spinner and thin progress bar primitives.

use std::time::Duration;

use egui::{
    Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::theme::{ICON_SMALL, Palette, SPACE_4, prefers_reduced_motion};

/// A consistent circular arc spinner that respects reduced motion.
pub(crate) struct Spinner {
    size: f32,
    color: Option<Color32>,
    interval: Duration,
}

impl Spinner {
    pub(crate) fn new() -> Self {
        Self {
            size: ICON_SMALL,
            color: None,
            interval: Duration::from_millis(16),
        }
    }

    pub(crate) fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    /// Request animation frames no faster than `interval` (e.g. 50 ms for
    /// background sync indicators).
    pub(crate) fn interval(mut self, interval: Duration) -> Self {
        self.interval = interval;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> egui::Response {
        let color = self
            .color
            .unwrap_or_else(|| Palette::of(ui.ctx()).muted_foreground);
        let (rect, response) = ui.allocate_exact_size(vec2(self.size, self.size), Sense::hover());
        paint_spinner_every(ui, rect, color, self.interval);
        response
    }
}

/// Paint a rotating circular arc spinner inside `rect`, holding a static arc
/// when reduced motion is enabled and requesting repaints only while animating.
pub(crate) fn paint_spinner(ui: &mut Ui, rect: Rect, color: Color32) {
    paint_spinner_every(ui, rect, color, Duration::from_millis(16));
}

/// [`paint_spinner`], requesting animation frames no faster than `interval`.
pub(crate) fn paint_spinner_every(ui: &mut Ui, rect: Rect, color: Color32, interval: Duration) {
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
    let reduced = prefers_reduced_motion(ui.ctx());
    let start_angle = if reduced {
        -std::f32::consts::FRAC_PI_2
    } else {
        ui.ctx().request_repaint_after(interval);
        let time = ui.input(|input| input.time) as f32;
        (time * 4.5) % std::f32::consts::TAU
    };
    let sweep = std::f32::consts::PI * 1.45;
    let segments = 24;
    let points: Vec<Pos2> = (0..=segments)
        .map(|i| {
            let angle = start_angle + sweep * (i as f32 / segments as f32);
            pos2(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect();
    ui.painter()
        .add(Shape::line(points, Stroke::new(stroke_width, color)));
}

/// A thin horizontal progress bar (determinate or indeterminate).
pub(crate) struct ProgressBar<'a> {
    fraction: Option<f32>,
    height: f32,
    width: Option<f32>,
    label: Option<&'a str>,
    color: Option<Color32>,
}

impl<'a> ProgressBar<'a> {
    /// Determinate progress bar in `0.0..=1.0`.
    pub(crate) fn new(fraction: f32) -> Self {
        Self {
            fraction: Some(fraction),
            height: 3.0,
            width: None,
            label: None,
            color: None,
        }
    }

    /// Indeterminate sliding progress bar.
    pub(crate) fn indeterminate() -> Self {
        Self {
            fraction: None,
            height: 3.0,
            width: None,
            label: None,
            color: None,
        }
    }

    pub(crate) fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub(crate) fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub(crate) fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> egui::Response {
        let palette = Palette::of(ui.ctx());
        let width = self.width.unwrap_or_else(|| ui.available_width());
        let (bar, response) = ui.allocate_exact_size(vec2(width, self.height), Sense::hover());
        if let Some(label) = self.label {
            response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, label));
        }
        let radius = self.height / 2.0;
        let fill = self.color.unwrap_or(palette.primary);
        ui.painter().rect_filled(bar, radius, palette.border);
        let (start, end) = match self.fraction {
            Some(fraction) => {
                let share = fraction.clamp(0.0, 1.0);
                if self.label.is_some() {
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_numeric_value(f64::from(share * 100.0).round());
                        node.set_min_numeric_value(0.0);
                        node.set_max_numeric_value(100.0);
                    });
                }
                (0.0, share)
            }
            None if prefers_reduced_motion(ui.ctx()) => (0.3, 0.7),
            None => {
                let time = ui.input(|input| input.time);
                let at = (time / 1.2).fract() as f32 * 1.4;
                ui.ctx().request_repaint_after(Duration::from_millis(33));
                ((at - 0.4).max(0.0), at.min(1.0))
            }
        };
        let done = Rect::from_min_max(
            pos2(bar.left() + bar.width() * start, bar.top()),
            pos2(bar.left() + bar.width() * end, bar.bottom()),
        );
        if done.width() > 0.0 {
            ui.painter().rect_filled(done, radius, fill);
        }
        response
    }
}

/// Centered loading spinner shown while a workspace opens.
pub(crate) fn loading(ui: &mut Ui) {
    let lang = crate::common::lang(ui.ctx());
    ui.centered_and_justified(|ui| {
        let color = Palette::of(ui.ctx()).muted_foreground;
        Spinner::new()
            .size(SPACE_4 * 6.0)
            .color(color)
            .show(ui)
            .accessible_name(lang.pick(
                "Opening workspace",
                "Ouverture de l'espace de travail",
                "Abriendo el espacio de trabajo",
            ));
    });
}
