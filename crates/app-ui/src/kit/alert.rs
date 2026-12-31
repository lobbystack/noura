//! Inline alert banners and status callouts with semantic tones.

use egui::{Color32, Frame, Margin, RichText, Stroke, Ui, UiBuilder, accesskit::Role};

use crate::{
    common::{self, NodeBounds},
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_8, SPACE_12, Weight, control_sm_radius, font, margin_xy,
    },
};

/// Semantic tone of an [`Alert`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlertTone {
    Info,
    Warning,
    Destructive,
    Success,
}

impl AlertTone {
    fn colors(self, ctx: &egui::Context) -> (Color32, Color32, Color32, Role) {
        let palette = Palette::of(ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        match self {
            Self::Info => (
                palette.brand_soft,
                palette.border,
                palette.foreground,
                Role::Status,
            ),
            Self::Warning => {
                let amber = if dark {
                    Color32::from_rgb(245, 190, 80)
                } else {
                    Color32::from_rgb(161, 98, 7)
                };
                (
                    amber.gamma_multiply(if dark { 0.14 } else { 0.08 }),
                    amber.gamma_multiply(if dark { 0.36 } else { 0.24 }),
                    amber,
                    Role::Alert,
                )
            }
            Self::Destructive => (
                palette
                    .destructive
                    .gamma_multiply(if dark { 0.14 } else { 0.08 }),
                palette
                    .destructive
                    .gamma_multiply(if dark { 0.36 } else { 0.24 }),
                palette.destructive,
                Role::Alert,
            ),
            Self::Success => {
                let green = if dark {
                    Color32::from_rgb(74, 222, 128)
                } else {
                    Color32::from_rgb(21, 128, 61)
                };
                (
                    green.gamma_multiply(if dark { 0.14 } else { 0.08 }),
                    green.gamma_multiply(if dark { 0.36 } else { 0.24 }),
                    green,
                    Role::Status,
                )
            }
        }
    }
}

/// An inline callout banner announcing status, warnings, or errors.
pub(crate) struct Alert<'a> {
    tone: AlertTone,
    title: Option<&'a str>,
    message: &'a str,
    inner_margin: Margin,
    labeled: bool,
    centered: bool,
}

impl<'a> Alert<'a> {
    pub(crate) fn new(message: &'a str) -> Self {
        Self {
            tone: AlertTone::Info,
            title: None,
            message,
            inner_margin: margin_xy(SPACE_12, SPACE_8),
            labeled: true,
            centered: false,
        }
    }

    pub(crate) fn destructive(message: &'a str) -> Self {
        Self::new(message).tone(AlertTone::Destructive)
    }

    pub(crate) fn tone(mut self, tone: AlertTone) -> Self {
        self.tone = tone;
        self
    }

    pub(crate) fn title(mut self, title: &'a str) -> Self {
        self.title = Some(title);
        self
    }

    pub(crate) fn margin(mut self, inner_margin: Margin) -> Self {
        self.inner_margin = inner_margin;
        self
    }

    /// Omit the duplicate `accessibility_label` on the alert container so
    /// queries targeting the inner text node remain unambiguous.
    pub(crate) fn unlabeled(mut self) -> Self {
        self.labeled = false;
        self
    }

    /// Center the alert text horizontally (e.g. inside a centered card).
    pub(crate) fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) {
        let (fill, border, ink, role) = self.tone.colors(ui.ctx());
        let mut builder = UiBuilder::new().accessibility_role(role);
        if self.labeled && self.title.is_none() {
            builder = builder.accessibility_label(self.message);
        }
        let frame = Frame::new()
            .fill(fill)
            .stroke(Stroke::new(HAIRLINE, border))
            .corner_radius(control_sm_radius())
            .inner_margin(self.inner_margin);
        ui.bounded_scope(builder, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(title) = self.title {
                    ui.label(
                        RichText::new(title)
                            .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                            .color(ink),
                    );
                    if !self.message.is_empty() {
                        super::description(ui, self.message);
                    }
                } else if self.centered {
                    ui.centered_and_justified(|ui| {
                        ui.add(egui::Label::new(RichText::new(self.message).color(ink)).wrap());
                    });
                } else {
                    ui.add(egui::Label::new(RichText::new(self.message).color(ink)).wrap());
                }
            });
        });
    }
}

/// Show a destructive inline alert banner with `text` translated through
/// `common::message`.
pub(crate) fn alert(ui: &mut Ui, text: &str) {
    let text = common::message(ui.ctx(), text);
    Alert::destructive(text.as_ref()).show(ui);
}

/// A subtle inline callout frame with soft brand tint and a hairline border.
pub(crate) fn callout_frame(ctx: &egui::Context) -> Frame {
    status_callout(ctx, false)
}

/// A semantic inline callout frame: destructive or soft brand tint, a
/// matching hairline border, 6 px corners, and 12 by 8 px padding.
pub(crate) fn status_callout(ctx: &egui::Context, destructive: bool) -> Frame {
    let tone = if destructive {
        AlertTone::Destructive
    } else {
        AlertTone::Info
    };
    let (fill, border, _, _) = tone.colors(ctx);
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(HAIRLINE, border))
        .corner_radius(control_sm_radius())
        .inner_margin(margin_xy(SPACE_12, SPACE_8))
}
