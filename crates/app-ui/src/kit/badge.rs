//! Compact pill and rounded status badges.

use egui::{Color32, CornerRadius, Response, Sense, Stroke, Ui, WidgetInfo, accesskit::Role, vec2};

use crate::theme::{
    HAIRLINE, Palette, SPACE_16, SUPPORTING_SIZE, Weight, control_sm_radius, font, pill,
};

/// Visual tone for [`Badge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BadgeVariant {
    /// Ink pill (`palette.primary`).
    Default,
    /// Calm muted pill without border (`palette.muted`, `muted_foreground`).
    Secondary,
    /// Muted pill with hairline border (`palette.muted`, `palette.border`).
    Outline,
    /// Soft brand tint (`palette.brand_soft`, `palette.brand`).
    Brand,
    /// Soft destructive tint.
    Destructive,
    /// Soft green tint.
    Success,
}

/// A compact inline badge (20 px pill by default, or 22 px rounded rectangle).
pub(crate) struct Badge<'a> {
    text: &'a str,
    variant: BadgeVariant,
    rounded: bool,
}

impl<'a> Badge<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            variant: BadgeVariant::Outline,
            rounded: false,
        }
    }

    pub(crate) fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Use 6 px corners and 22 px height instead of a 20 px pill.
    pub(crate) fn rounded(mut self) -> Self {
        self.rounded = true;
        self
    }

    pub(crate) fn measure(&self, ui: &Ui) -> f32 {
        let galley = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
            Color32::PLACEHOLDER,
        );
        galley.size().x + SPACE_16
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let (fill, ink, stroke): (Color32, Color32, Option<Color32>) = match self.variant {
            BadgeVariant::Default => (palette.primary, palette.primary_foreground, None),
            BadgeVariant::Secondary => (palette.muted, palette.muted_foreground, None),
            BadgeVariant::Outline => (palette.muted, palette.foreground, Some(palette.border)),
            BadgeVariant::Brand => (palette.brand_soft, palette.brand, None),
            BadgeVariant::Destructive => (
                palette
                    .destructive
                    .gamma_multiply(if dark { 0.16 } else { 0.10 }),
                palette.destructive,
                None,
            ),
            BadgeVariant::Success => {
                let green = if dark {
                    Color32::from_rgb(74, 222, 128)
                } else {
                    Color32::from_rgb(21, 128, 61)
                };
                (
                    green.gamma_multiply(if dark { 0.16 } else { 0.10 }),
                    green,
                    None,
                )
            }
        };
        let (ink, stroke) = if self.rounded && self.variant == BadgeVariant::Outline {
            (palette.muted_foreground, Some(palette.border))
        } else {
            (ink, stroke)
        };
        let height = if self.rounded { 22.0 } else { 20.0 };
        let corner: CornerRadius = if self.rounded {
            control_sm_radius()
        } else {
            pill()
        };
        let galley = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
            ink,
        );
        let (rect, response) =
            ui.allocate_exact_size(vec2(galley.size().x + SPACE_16, height), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.text));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect(
                rect,
                corner,
                fill,
                stroke.map_or(Stroke::NONE, |color| Stroke::new(HAIRLINE, color)),
                egui::StrokeKind::Inside,
            );
            painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
        }
        response
    }
}

/// A 20 px outlined pill badge with muted fill and foreground text.
pub(crate) fn badge(ui: &mut Ui, text: &str) -> Response {
    Badge::new(text).variant(BadgeVariant::Outline).show(ui)
}

/// A 20 px status pill: soft brand tint when `accent` is true, or muted
/// secondary otherwise.
pub(crate) fn status_badge(ui: &mut Ui, text: &str, accent: bool) -> Response {
    let variant = if accent {
        BadgeVariant::Brand
    } else {
        BadgeVariant::Secondary
    };
    Badge::new(text).variant(variant).show(ui)
}

/// A 22 px calm rounded role badge with muted fill and hairline border.
pub(crate) fn role_badge(ui: &mut Ui, text: &str) -> Response {
    Badge::new(text)
        .variant(BadgeVariant::Outline)
        .rounded()
        .show(ui)
}

/// Measure a [`role_badge`] width without laying it out.
pub(crate) fn measure_role_badge(ui: &Ui, text: &str) -> f32 {
    Badge::new(text)
        .variant(BadgeVariant::Outline)
        .rounded()
        .measure(ui)
}
