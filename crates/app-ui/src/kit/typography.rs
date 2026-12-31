//! Typography primitives following Noura's type scale in `theme.rs`.

use egui::{Color32, Response, RichText, Sense, Ui, WidgetInfo, accesskit::Role, pos2, vec2};

use crate::{
    common, icons,
    theme::{
        BODY_SIZE, ICON_SMALL, LARGE_TITLE_SIZE, Palette, SIDEBAR_SIZE, SPACE_0, SPACE_8, SPACE_12,
        SPACE_16, SUPPORTING_SIZE, Weight, control_sm_radius, font, text,
    },
};

/// A screen's opening heading: 22 px semibold with heading tracking.
pub(crate) struct ScreenTitle<'a>(pub(crate) &'a str);

impl<'a> ScreenTitle<'a> {
    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        ui.label(text(ui.ctx(), self.0, LARGE_TITLE_SIZE, Weight::Semibold))
    }
}

/// A section group heading: 13 px muted medium with an optional 12 px bottom gap.
pub(crate) struct SectionHeading<'a> {
    text: &'a str,
    with_gap: bool,
}

impl<'a> SectionHeading<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            with_gap: false,
        }
    }

    /// Add the remaining gap so the heading sits 12 px above its card.
    pub(crate) fn with_gap(mut self) -> Self {
        self.with_gap = true;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let response = ui.label(
            RichText::new(self.text)
                .font(font(ui.ctx(), SIDEBAR_SIZE, Weight::Medium))
                .color(palette.muted_foreground),
        );
        if self.with_gap {
            ui.add_space((SPACE_12 - ui.spacing().item_spacing.y).max(SPACE_0));
        }
        response
    }
}

/// Convenience helper for a 13 px muted medium section heading.
pub(crate) fn section_heading(ui: &mut Ui, title: &str) -> Response {
    SectionHeading::new(title).show(ui)
}

/// A section heading followed by the 12 px gap above its card.
pub(crate) fn section_title(ui: &mut Ui, title: &str) -> Response {
    SectionHeading::new(title).with_gap().show(ui)
}

/// A Settings row or field label: 14 px medium.
pub(crate) struct RowLabel<'a>(pub(crate) &'a str);

impl<'a> RowLabel<'a> {
    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
        ui.label(RichText::new(self.0).font(font))
    }
}

/// Convenience helper for a 14 px medium field or row label.
pub(crate) fn row_label(ui: &mut Ui, text: &str) -> Response {
    RowLabel(text).show(ui)
}

/// A wrapping muted description: 14 px muted foreground.
pub(crate) struct Description<'a>(pub(crate) &'a str);

impl<'a> Description<'a> {
    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        ui.add(
            egui::Label::new(
                RichText::new(self.0)
                    .size(BODY_SIZE)
                    .color(palette.muted_foreground),
            )
            .wrap(),
        )
    }
}

/// Convenience helper for a wrapping 14 px muted description.
pub(crate) fn description(ui: &mut Ui, text: &str) -> Response {
    Description(text).show(ui)
}

/// Supporting text in the muted color: 12 px muted foreground.
pub(crate) struct MutedText<'a>(pub(crate) &'a str);

impl<'a> MutedText<'a> {
    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        ui.label(
            RichText::new(self.0)
                .size(SUPPORTING_SIZE)
                .color(palette.muted_foreground),
        )
    }
}

/// Convenience helper for 12 px muted supporting text.
pub(crate) fn muted(ui: &mut Ui, text: &str) -> Response {
    MutedText(text).show(ui)
}

/// A keyboard shortcut cap rendered on the muted fill with 6 px corners.
pub(crate) struct Kbd<'a> {
    text: &'a str,
    active: bool,
    live: bool,
    compact: bool,
}

impl<'a> Kbd<'a> {
    /// A compact 20 px key cap (used in shortcut tables).
    pub(crate) fn cap(text: &'a str) -> Self {
        Self {
            text,
            active: false,
            live: false,
            compact: true,
        }
    }

    /// A 24 px shortcut pill showing the bound keys or recording prompt.
    pub(crate) fn combo(text: &'a str) -> Self {
        Self {
            text,
            active: false,
            live: false,
            compact: false,
        }
    }

    /// Highlight with the soft brand tint (e.g. while recording new keys).
    pub(crate) fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Announce changes politely to screen readers.
    pub(crate) fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let (size, pad, height) = if self.compact {
            (SUPPORTING_SIZE, SPACE_8, 20.0)
        } else {
            (BODY_SIZE, SPACE_16, 24.0)
        };
        let (fill, ink) = if self.active {
            (palette.brand_soft, palette.brand)
        } else if self.compact {
            (palette.muted, palette.muted_foreground)
        } else {
            (palette.muted, palette.foreground)
        };
        let galley = ui.painter().layout_no_wrap(
            self.text.to_owned(),
            font(ui.ctx(), size, Weight::Medium),
            ink,
        );
        let width = (galley.size().x + pad).max(height);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        if !self.compact {
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.text));
        }
        if self.live {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_live(egui::accesskit::Live::Polite);
            });
        }
        if ui.is_rect_visible(rect) {
            ui.painter().rect_filled(rect, control_sm_radius(), fill);
            ui.painter()
                .galley(rect.center() - galley.size() / 2.0, galley, ink);
        }
        response
    }
}

/// A 40 px external link row inside a card, with a trailing up-right arrow.
pub(crate) fn link_item(ui: &mut Ui, title: &str, url: &str) -> Response {
    let palette = Palette::of(ui.ctx());
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, title));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = control_sm_radius();
        if response.is_pointer_button_down_on() {
            let fill = common::mix(palette.control_hover, palette.foreground, 0.04);
            painter.rect_filled(rect, corner, fill);
        } else if response.hovered() {
            painter.rect_filled(rect, corner, palette.control_hover);
        }
        if response.has_focus() {
            common::focus_ring(painter, rect, corner, &palette);
        }
        let galley = painter.layout_no_wrap(title.to_owned(), font, palette.foreground);
        painter.galley(
            pos2(
                rect.left() + SPACE_12,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            palette.foreground,
        );
        let square = egui::Rect::from_center_size(
            pos2(rect.right() - SPACE_12 - SPACE_8, rect.center().y),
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
