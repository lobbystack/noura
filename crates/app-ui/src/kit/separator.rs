//! Hairline separators for cards and sections.

use egui::{Stroke, Ui, vec2};

use crate::theme::{HAIRLINE, Palette, SPACE_0, SPACE_4};

/// A horizontal 1 px hairline divider in `palette.border`.
pub(crate) struct Separator {
    flush: bool,
    space_before: f32,
    space_after: f32,
}

impl Separator {
    /// A horizontal hairline spanning the container width.
    pub(crate) fn horizontal() -> Self {
        Self {
            flush: false,
            space_before: SPACE_0,
            space_after: SPACE_0,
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

    pub(crate) fn show(self, ui: &mut Ui) {
        let palette = Palette::of(ui.ctx());
        let stroke = Stroke::new(HAIRLINE, palette.border);
        if self.space_before > SPACE_0 {
            ui.add_space(self.space_before);
        }
        if self.flush {
            ui.painter()
                .hline(ui.max_rect().x_range(), ui.cursor().top(), stroke);
        } else {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), HAIRLINE), egui::Sense::hover());
            if ui.is_rect_visible(rect) {
                ui.painter().hline(rect.x_range(), rect.center().y, stroke);
            }
        }
        if self.space_after > SPACE_0 {
            ui.add_space(self.space_after);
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
