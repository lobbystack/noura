//! Elevated and muted card surfaces, titled groups, and uniform 52 px rows.

use egui::{Align, Frame, Layout, Margin, Stroke, Ui, UiBuilder, accesskit::Role};

use crate::{
    common::{self, NodeBounds},
    theme::{
        HAIRLINE, Palette, ROW_HEIGHT, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24,
        card_radius, control_sm_radius, margin, margin_xy, surface_shadow,
    },
};

/// Surface treatment for a [`Card`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardVariant {
    /// White/dark card surface with hairline border and subtle elevation shadow.
    Elevated,
    /// Calm muted surface without shadow (useful for code previews or inset notes).
    Muted,
}

/// Padding preset for a [`Card`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardPadding {
    /// 16 px on every side.
    Default,
    /// 0 px padding so stacked rows and flush hairlines touch the card edges.
    Flush,
    /// 12 px horizontal, 8 px vertical.
    Compact,
}

impl CardPadding {
    fn margin(self) -> Margin {
        match self {
            Self::Default => margin(SPACE_16),
            Self::Flush => margin(SPACE_0),
            Self::Compact => margin_xy(SPACE_12, SPACE_8),
        }
    }
}

/// Container card with `card_radius()` (10 px) corners.
pub(crate) struct Card {
    variant: CardVariant,
    padding: CardPadding,
    item_spacing_y: f32,
}

impl Card {
    pub(crate) fn new() -> Self {
        Self {
            variant: CardVariant::Elevated,
            padding: CardPadding::Default,
            item_spacing_y: SPACE_12,
        }
    }

    pub(crate) fn flush() -> Self {
        Self::new()
            .padding(CardPadding::Flush)
            .item_spacing_y(SPACE_0)
    }

    pub(crate) fn muted() -> Self {
        Self {
            variant: CardVariant::Muted,
            padding: CardPadding::Compact,
            item_spacing_y: SPACE_4,
        }
    }

    pub(crate) fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    pub(crate) fn padding(mut self, padding: CardPadding) -> Self {
        self.padding = padding;
        self
    }

    pub(crate) fn item_spacing_y(mut self, spacing: f32) -> Self {
        self.item_spacing_y = spacing;
        self
    }

    pub(crate) fn frame(self, ctx: &egui::Context) -> Frame {
        let palette = Palette::of(ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        match self.variant {
            CardVariant::Elevated => Frame::new()
                .fill(palette.surface)
                .stroke(Stroke::new(HAIRLINE, palette.border))
                .corner_radius(card_radius())
                .inner_margin(self.padding.margin())
                .shadow(surface_shadow(dark)),
            CardVariant::Muted => Frame::new()
                .fill(palette.muted)
                .corner_radius(control_sm_radius())
                .inner_margin(self.padding.margin()),
        }
    }

    pub(crate) fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let spacing_y = self.item_spacing_y;
        self.frame(ui.ctx())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = spacing_y;
                add(ui)
            })
            .inner
    }

    /// A titled group of controls inside a padded elevated [`Card`],
    /// preserving `Role::Group` and the 13 px muted heading with 12 px gap.
    pub(crate) fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_12;
            super::section_heading(ui, title);
            Self::new().show(ui, add);
        });
        ui.add_space(SPACE_24);
    }
}

/// An elevated card frame with zero inner margin for flush rows and hairlines.
pub(crate) fn section_card(ctx: &egui::Context) -> Frame {
    Card::flush().frame(ctx)
}

/// A flush Settings card for stacked rows separated by edge-to-edge hairlines.
pub(crate) struct ListCard;

impl ListCard {
    /// Draw a flush card whose children sit flush with `item_spacing.y = 0`.
    pub(crate) fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Card::flush().show(ui, add)
    }

    /// A titled flush card group preserving `Role::Group`, 13 px muted heading,
    /// 12 px heading gap, and 24 px bottom gap.
    pub(crate) fn group(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.spacing_mut().item_spacing.y = SPACE_12;
            super::section_heading(ui, title);
            Self::show(ui, add);
        });
        ui.add_space(SPACE_24);
    }
}

/// A uniform Settings list row: `margin_xy(16, 12)` + `centered_row(28)` =
/// `52 px` single-line pitch.
pub(crate) struct ListRow;

impl ListRow {
    /// Raw padded 52 px row slot.
    pub(crate) fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(margin_xy(SPACE_16, SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                common::centered_row(ui, ROW_HEIGHT, add)
            })
            .inner
    }

    /// A padded block inside a flush [`ListCard`] that may stack multiple
    /// lines or controls vertically.
    pub(crate) fn padded<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(margin_xy(SPACE_16, SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_8;
                add(ui)
            })
            .inner
    }

    /// Vertically inset container with explicit outer margin inside a card
    /// (for compact rows such as shortcut lists).
    pub(crate) fn inset<R>(ui: &mut Ui, inner: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(inner)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
    }

    /// A vertically centered text block on the left with a trailing control
    /// slot `end_width` wide on the right.
    pub(crate) fn text_and_control<R>(
        ui: &mut Ui,
        end_width: f32,
        text: impl FnOnce(&mut Ui),
        control: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        common::centered_row(ui, ROW_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_16;
            let width = (ui.available_width() - end_width - SPACE_16).max(0.0);
            common::row_text(ui, width, |ui| {
                ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
                text(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), control)
                .inner
        })
    }

    /// A padded 52 px row with a label on the left and a right-aligned control.
    pub(crate) fn labeled<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui) -> R) -> R {
        Self::show(ui, |ui| {
            super::row_label(ui, label);
            ui.with_layout(Layout::right_to_left(Align::Center), control)
                .inner
        })
    }
}
