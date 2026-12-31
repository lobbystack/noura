//! Elevated and muted card surfaces, titled groups, and uniform 52 px rows.

use egui::{
    Align, Frame, Layout, Margin, Response, Sense, Stroke, Ui, UiBuilder, accesskit::Role, vec2,
};

use crate::{
    common::{self, NodeBounds},
    icons::{self, Icon},
    theme::{
        HAIRLINE, ICON_SMALL, Palette, ROW_HEIGHT, SPACE_0, SPACE_4, SPACE_8, SPACE_12, SPACE_16,
        SPACE_24, card_radius, control_sm_radius, margin, margin_xy, surface_shadow,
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

    pub(crate) fn compact() -> Self {
        Self::new()
            .padding(CardPadding::Compact)
            .item_spacing_y(SPACE_8)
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

/// Optional structured card header with 16 px horizontal and 12 px top padding.
pub(crate) struct CardHeader;

impl CardHeader {
    pub(crate) fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(Margin {
                left: SPACE_16 as i8,
                right: SPACE_16 as i8,
                top: SPACE_12 as i8,
                bottom: SPACE_0 as i8,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_4;
                add(ui)
            })
            .inner
    }
}

/// Optional structured card content area with 16 px horizontal and 12 px vertical padding.
pub(crate) struct CardContent;

impl CardContent {
    pub(crate) fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(margin_xy(SPACE_16, SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = SPACE_8;
                add(ui)
            })
            .inner
    }
}

/// Optional structured card footer with 16 px horizontal and 12 px vertical padding.
pub(crate) struct CardFooter;

impl CardFooter {
    pub(crate) fn show<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        Frame::new()
            .inner_margin(margin_xy(SPACE_16, SPACE_12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                common::centered_row(ui, ROW_HEIGHT, add)
            })
            .inner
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

    /// Draw a sequence of items with automatic flush 1 px hairlines between them.
    pub(crate) fn items<T>(
        ui: &mut Ui,
        items: impl IntoIterator<Item = T>,
        mut draw: impl FnMut(&mut Ui, T),
    ) {
        Self::show(ui, |ui| {
            for (index, item) in items.into_iter().enumerate() {
                if index > 0 {
                    super::separator::hline(ui);
                }
                draw(ui, item);
            }
        });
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

    /// A single-line clickable disclosure/navigation row with optional leading
    /// icon, label, and right caret.
    pub(crate) fn interactive(
        ui: &mut Ui,
        label: &str,
        leading: Option<Icon>,
        expanded: Option<bool>,
        height: f32,
    ) -> Response {
        let palette = Palette::of(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, label));
        if let Some(open) = expanded {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_expanded(open));
        }
        let paint_rect = rect.shrink2(vec2(SPACE_4, SPACE_4));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let corner = control_sm_radius();
            if response.is_pointer_button_down_on() {
                painter.rect_filled(
                    paint_rect,
                    corner,
                    common::mix(palette.control_hover, palette.foreground, 0.04),
                );
            } else if response.hovered() {
                painter.rect_filled(paint_rect, corner, palette.control_hover);
            }
            if response.has_focus() {
                common::focus_ring(painter, paint_rect, corner, &palette);
            }
            let mut left = paint_rect.left() + SPACE_8;
            if let Some(icon) = leading {
                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(left + ICON_SMALL / 2.0, paint_rect.center().y),
                    vec2(ICON_SMALL, ICON_SMALL),
                );
                icons::paint(painter, icon, icon_rect, palette.muted_foreground, false);
                left += ICON_SMALL + SPACE_8;
            }
            let title = painter.layout_no_wrap(
                label.to_owned(),
                crate::theme::font(
                    ui.ctx(),
                    crate::theme::BODY_SIZE,
                    crate::theme::Weight::Medium,
                ),
                palette.foreground,
            );
            painter.galley(
                egui::pos2(left, paint_rect.center().y - title.size().y / 2.0),
                title,
                palette.foreground,
            );
            let caret = egui::Rect::from_center_size(
                egui::pos2(paint_rect.right() - SPACE_12, paint_rect.center().y),
                vec2(ICON_SMALL, ICON_SMALL),
            );
            let icon = match expanded {
                Some(true) => icons::CARET_DOWN,
                _ => icons::CARET_RIGHT,
            };
            icons::paint(painter, icon, caret, palette.muted_foreground, false);
        }
        response
    }
}
