//! Hairline separators for cards, sections, and vertical splits.

use egui::{Color32, Rangef, Stroke, Ui, vec2};

use crate::theme::{HAIRLINE, Palette, SPACE_0, SPACE_4};

/// Orientation of a [`Separator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Orientation {
    Horizontal,
    Vertical,
}

/// A 1 px hairline divider in `palette.border` (or a custom color).
pub(crate) struct Separator {
    orientation: Orientation,
    flush: bool,
    color: Option<Color32>,
    space_before: f32,
    space_after: f32,
}

impl Separator {
    /// A horizontal hairline spanning the container width.
    pub(crate) fn horizontal() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            flush: false,
            color: None,
            space_before: SPACE_0,
            space_after: SPACE_0,
        }
    }

    /// A vertical hairline spanning the current row or allocated height.
    pub(crate) fn vertical(height: f32) -> VerticalSeparator {
        VerticalSeparator {
            height,
            color: None,
        }
    }

    /// Span `ui.max_rect().x_range()` edge-to-edge with zero vertical margin.
    pub(crate) fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// Add symmetric vertical breathing room around the hairline.
    pub(crate) fn spaced(mut self, points: f32) -> Self {
        self.space_before = points;
        self.space_after = points;
        self
    }

    /// Override the stroke color (defaults to `palette.border`).
    pub(crate) fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) {
        let palette = Palette::of(ui.ctx());
        let color = self.color.unwrap_or(palette.border);
        let stroke = Stroke::new(HAIRLINE, color);
        match self.orientation {
            Orientation::Horizontal => {
                if self.space_before > SPACE_0 {
                    ui.add_space(self.space_before);
                }
                if self.flush {
                    ui.painter()
                        .hline(ui.max_rect().x_range(), ui.cursor().top(), stroke);
                } else {
                    let (rect, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), HAIRLINE),
                        egui::Sense::hover(),
                    );
                    if ui.is_rect_visible(rect) {
                        ui.painter().hline(rect.x_range(), rect.center().y, stroke);
                    }
                }
                if self.space_after > SPACE_0 {
                    ui.add_space(self.space_after);
                }
            }
            Orientation::Vertical => {
                // Vertical separators are constructed via `Separator::vertical(height)`.
            }
        }
    }
}

/// Builder for a vertical 1 px hairline.
pub(crate) struct VerticalSeparator {
    height: f32,
    color: Option<Color32>,
}

impl VerticalSeparator {
    pub(crate) fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) {
        let palette = Palette::of(ui.ctx());
        let stroke = Stroke::new(HAIRLINE, self.color.unwrap_or(palette.border));
        let (rect, _) = ui.allocate_exact_size(vec2(HAIRLINE, self.height), egui::Sense::hover());
        if ui.is_rect_visible(rect) {
            ui.painter().vline(rect.center().x, rect.y_range(), stroke);
        }
    }
}

/// A flush edge-to-edge 1 px hairline between rows in a [`super::ListCard`].
pub(crate) fn hline(ui: &mut Ui) {
    Separator::horizontal().flush().show(ui);
}

/// A horizontal hairline with `SPACE_4` vertical breathing room on each side.
pub(crate) fn divider(ui: &mut Ui) {
    Separator::horizontal().spaced(SPACE_4).show(ui);
}

/// Paint a vertical hairline at `x` across `y_range` without allocating layout space.
pub(crate) fn paint_vline(ui: &Ui, x: f32, y_range: Rangef, color: Color32) {
    ui.painter().vline(x, y_range, Stroke::new(HAIRLINE, color));
}
