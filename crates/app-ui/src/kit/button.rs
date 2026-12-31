//! Button primitive with calm `Secondary` vs bordered `Outline` variants.

use egui::{
    Color32, CornerRadius, Response, RichText, Sense, Stroke, Ui, WidgetInfo, accesskit::Role,
    pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    theme::{
        BODY_SIZE, CONTROL_HEIGHT, HAIRLINE, ICON_SMALL, Palette, ROW_HEIGHT, SPACE_4, SPACE_6,
        SPACE_8, SPACE_12, SUPPORTING_SIZE, Weight, control_radius, control_sm_radius, font,
    },
};

/// Visual style variants for [`Button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Variant {
    /// Ink primary button: dark on light, light on dark.
    Default,
    /// Calm muted fill with NO border (distinct from [`Self::Outline`]).
    Secondary,
    /// Elevated control surface with a hairline border and subtle hover.
    Outline,
    /// Transparent at rest, accent fill on hover.
    Ghost,
    /// Tinted fill in the destructive color.
    Destructive,
    /// Inline text link button without background fill.
    Link,
}

/// Size tokens for [`Button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Size {
    /// 24 px high with smaller text, for a corner card.
    Xs,
    /// 28 px high.
    Sm,
    /// 32 px high.
    Default,
    /// 40 px high, for the one button a whole dialog leads to.
    Lg,
    /// 32 px square icon button.
    Icon,
    /// 28 px square icon button.
    IconSm,
    /// 24 px square icon button.
    IconXs,
}

impl Size {
    pub(crate) fn height(self) -> f32 {
        match self {
            Self::Xs | Self::IconXs => 24.0,
            Self::Sm | Self::IconSm => ROW_HEIGHT,
            Self::Default | Self::Icon => CONTROL_HEIGHT,
            Self::Lg => 40.0,
        }
    }

    /// The side padding without and with a leading icon, and the gap
    /// between icon and text.
    pub(crate) fn padding(self) -> (f32, f32, f32) {
        match self {
            Self::Xs | Self::IconXs => (SPACE_8, SPACE_6, SPACE_4), // half-step: a small card's padding
            Self::Sm | Self::IconSm => (SPACE_12, SPACE_8, SPACE_4),
            Self::Default | Self::Lg | Self::Icon => (SPACE_12, SPACE_8, SPACE_6), // half-step: an icon beside its label
        }
    }

    fn text_size(self) -> f32 {
        match self {
            Self::Xs | Self::IconXs => SUPPORTING_SIZE,
            Self::Sm | Self::Default | Self::Lg | Self::Icon | Self::IconSm => BODY_SIZE,
        }
    }

    fn icon_size(self) -> f32 {
        ICON_SMALL
    }

    fn is_compact_corner(self) -> bool {
        matches!(self, Self::Xs | Self::Sm | Self::IconXs | Self::IconSm)
    }
}

/// A Noura button with an optional leading icon, or an icon-only button
/// with its text as its accessible name.
pub(crate) struct Button<'a> {
    text: &'a str,
    name: Option<&'a str>,
    icon: Option<Icon>,
    variant: Variant,
    size: Size,
    enabled: bool,
    icon_only: bool,
    width: Option<f32>,
    centered: bool,
    current: bool,
    fill: Option<Color32>,
    quiet: bool,
    solid: bool,
}

impl<'a> Button<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            name: None,
            icon: None,
            variant: Variant::Outline,
            size: Size::Default,
            enabled: true,
            icon_only: false,
            width: None,
            centered: false,
            current: false,
            fill: None,
            quiet: false,
            solid: false,
        }
    }

    /// A square button that shows `icon` and reads as `label`.
    pub(crate) fn icon_only(icon: Icon, label: &'a str) -> Self {
        Self {
            icon: Some(icon),
            icon_only: true,
            variant: Variant::Ghost,
            ..Self::new(label)
        }
    }

    /// Reads as `name`, which says more than the text does where the row
    /// shows the rest.
    pub(crate) fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub(crate) fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub(crate) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Stretch to `width` with the icon and text at the start, as a nav
    /// item does.
    pub(crate) fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Center the label (and optional icon) inside an explicit `width`.
    pub(crate) fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// Tell screen readers this button stands for the page that shows,
    /// as a nav item does.
    pub(crate) fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Fill the button with `color` while it isn't hovered.
    pub(crate) fn fill(mut self, color: Color32) -> Self {
        self.fill = Some(color);
        self
    }

    /// Draw it muted while it isn't hovered, beside other muted controls.
    pub(crate) fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Draw its icon filled in, where the outline reads as something else.
    pub(crate) fn solid(mut self) -> Self {
        self.solid = true;
        self
    }

    /// What's left of the row for a field before this button, so the two
    /// end exactly at the row's end.
    pub(crate) fn room_before(&self, ui: &Ui) -> f32 {
        (ui.available_width() - self.measure(ui) - ui.spacing().item_spacing.x).max(0.0)
    }

    /// How wide the button draws, so a row can leave it room.
    pub(crate) fn measure(&self, ui: &Ui) -> f32 {
        let height = self.size.height();
        let (pad, pad_icon, gap) = self.size.padding();
        if self.icon_only {
            return self.width.unwrap_or(height);
        }
        let font = font(ui.ctx(), self.size.text_size(), Weight::Medium);
        let text = ui
            .painter()
            .layout_no_wrap(self.text.to_owned(), font, Color32::PLACEHOLDER)
            .size()
            .x;
        let natural = match self.icon {
            Some(_) => pad_icon + self.size.icon_size() + gap + text + pad,
            None if self.variant == Variant::Link => text,
            None => pad * 2.0 + text,
        };
        self.width.unwrap_or(natural).max(natural.min(height))
    }

    pub(crate) fn show(self, ui: &mut Ui) -> Response {
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let enabled = self.enabled && ui.is_enabled();
        let height = self.size.height();
        let (pad, pad_icon, gap) = self.size.padding();
        let icon_size = self.size.icon_size();
        let font = font(ui.ctx(), self.size.text_size(), Weight::Medium);
        let galley = (!self.icon_only).then(|| match self.width {
            Some(width) => {
                let room = width
                    - pad
                    - if self.icon.is_some() {
                        pad_icon + icon_size + gap
                    } else if self.variant == Variant::Link {
                        0.0
                    } else {
                        pad
                    };
                egui::WidgetText::from(RichText::new(self.text).font(font.clone())).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Truncate),
                    room.max(0.0),
                    egui::TextStyle::Button,
                )
            }
            None => ui.painter().layout_no_wrap(
                self.text.to_owned(),
                font.clone(),
                Color32::PLACEHOLDER,
            ),
        });
        let natural = match (&galley, self.icon) {
            (None, _) => height,
            (Some(galley), Some(_)) => pad_icon + icon_size + gap + galley.size().x + pad,
            (Some(galley), None) if self.variant == Variant::Link => galley.size().x,
            (Some(galley), None) => pad * 2.0 + galley.size().x,
        };
        let width = self.width.unwrap_or(natural).max(natural.min(height));
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let label = self.name.unwrap_or(self.text);
        let role = if self.variant == Variant::Link {
            Role::Link
        } else {
            Role::Button
        };
        response.widget_info(|| WidgetInfo::labeled(role, enabled, label));
        if self.current {
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_aria_current(egui::accesskit::AriaCurrent::Page);
            });
        }
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let pressed = enabled && response.is_pointer_button_down_on();
        let hovered = enabled && response.hovered();
        let corner: CornerRadius = if self.icon_only || !self.size.is_compact_corner() {
            control_radius()
        } else {
            control_sm_radius()
        };
        let (mut fill, mut text, stroke) = match self.variant {
            Variant::Default => (
                if pressed {
                    palette.primary.gamma_multiply(0.74)
                } else if hovered {
                    palette.primary.gamma_multiply(0.86)
                } else {
                    palette.primary
                },
                palette.primary_foreground,
                None,
            ),
            Variant::Secondary => (
                if pressed {
                    common::mix(palette.muted, palette.foreground, 0.08)
                } else if hovered {
                    common::mix(palette.muted, palette.foreground, 0.04)
                } else {
                    palette.muted
                },
                palette.foreground,
                None,
            ),
            Variant::Outline => (
                if pressed {
                    common::mix(palette.control_hover, palette.foreground, 0.04)
                } else if hovered {
                    palette.control_hover
                } else {
                    palette.control
                },
                palette.foreground,
                Some(palette.border),
            ),
            Variant::Ghost => (
                if pressed {
                    common::mix(palette.accent, palette.foreground, 0.05)
                } else if hovered {
                    palette.accent
                } else {
                    Color32::TRANSPARENT
                },
                palette.foreground,
                None,
            ),
            Variant::Destructive => (
                palette
                    .destructive
                    .gamma_multiply(match (pressed, hovered, dark) {
                        (true, _, false) => 0.25,
                        (true, _, true) => 0.36,
                        (false, false, false) => 0.1,
                        (false, true, false) | (false, false, true) => 0.2,
                        (false, true, true) => 0.3,
                    }),
                palette.destructive,
                None,
            ),
            Variant::Link => (Color32::TRANSPARENT, palette.brand, None),
        };
        if let Some(color) = self.fill {
            if pressed {
                fill = common::mix(color, palette.foreground, 0.06);
            } else if !hovered {
                fill = color;
            }
        }
        if self.quiet && !hovered && !response.has_focus() {
            text = palette.muted_foreground;
        }
        let mut stroke = stroke.map(|color| Stroke::new(HAIRLINE, color));
        if !enabled {
            fill = fill.gamma_multiply(0.5);
            text = text.gamma_multiply(0.5);
            stroke = stroke.map(|stroke| Stroke::new(HAIRLINE, stroke.color.gamma_multiply(0.5)));
        }
        let painter = ui.painter();
        let paint_rect = if pressed && self.variant != Variant::Link {
            rect.shrink(0.5)
        } else {
            rect
        };
        if self.variant != Variant::Link {
            painter.rect(
                paint_rect,
                corner,
                fill,
                stroke.unwrap_or(Stroke::NONE),
                egui::StrokeKind::Inside,
            );
        }
        if response.has_focus() {
            common::focus_ring(painter, paint_rect, corner, &palette);
        }
        let mut x = if self.icon_only {
            rect.center().x - icon_size / 2.0
        } else if self.centered {
            let content = galley.as_ref().map_or(0.0, |galley| galley.size().x)
                + if self.icon.is_some() {
                    icon_size + gap
                } else {
                    0.0
                };
            rect.center().x - content / 2.0
        } else if self.icon.is_some() {
            rect.left() + pad_icon
        } else if self.variant == Variant::Link {
            rect.left()
        } else if self.width.is_some() {
            rect.left() + pad
        } else {
            rect.center().x - galley.as_ref().map_or(0.0, |galley| galley.size().x) / 2.0
        };
        if let Some(icon) = self.icon {
            let square = egui::Rect::from_min_size(
                pos2(x, rect.center().y - icon_size / 2.0),
                vec2(icon_size, icon_size),
            );
            icons::paint(painter, icon, square, text, self.solid);
            x += icon_size + gap;
        }
        if let Some(galley) = galley {
            let y = rect.center().y - galley.size().y / 2.0;
            let text_width = galley.size().x;
            painter.galley(pos2(x, y), galley, text);
            if self.variant == Variant::Link && hovered {
                let underline_y = y + rect.height() * 0.34;
                painter.hline(
                    x..=(x + text_width),
                    underline_y,
                    Stroke::new(HAIRLINE, text),
                );
            }
        }
        if self.variant == Variant::Link && hovered {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

/// Primary ink button convenience helper.
pub(crate) fn primary_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    Button::new(text)
        .variant(Variant::Default)
        .enabled(enabled)
        .show(ui)
}
