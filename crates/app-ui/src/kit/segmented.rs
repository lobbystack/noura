//! Segmented radio and toggle button groups on a recessed track.

use egui::{
    Align, Color32, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use crate::{
    common,
    icons::{self, Icon},
    theme::{
        BODY_SIZE, HAIRLINE, ICON_SMALL, Palette, ROW_HEIGHT, SPACE_0, SPACE_2, SPACE_4, SPACE_8,
        Weight, control_radius, control_sm_radius, font, surface_shadow,
    },
};

/// A row of joined radio options with an elevated thumb on the active choice.
pub(crate) fn segmented<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str)],
    chosen: &mut T,
) -> bool {
    let options: Vec<_> = options
        .iter()
        .map(|(value, label)| (value.clone(), *label, None))
        .collect();
    segmented_with_icons(ui, &options, chosen)
}

/// [`segmented`] with an icon before each option's label.
pub(crate) fn segmented_with_icons<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    chosen: &mut T,
) -> bool {
    segmented_responses(ui, options, chosen).0
}

fn segmented_option_width(ui: &Ui, font: &egui::FontId, label: &str, has_icon: bool) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), Color32::PLACEHOLDER)
        .size()
        .x;
    let icon_width = if has_icon { ICON_SMALL + SPACE_4 } else { 0.0 };
    (text + icon_width + 2.0 * SPACE_8).max(ROW_HEIGHT)
}

/// How wide [`segmented_toggles`] draws `options`, so a row can leave it room.
pub(crate) fn segmented_toggles_width<T>(ui: &Ui, options: &[(T, &str, Option<Icon>)]) -> f32 {
    if options.is_empty() {
        return 0.0;
    }
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    options
        .iter()
        .map(|(_, label, icon)| segmented_option_width(ui, &font, label, icon.is_some()))
        .sum::<f32>()
        + 2.0 * track_pad
}

fn paint_segmented_track(painter: &egui::Painter, rect: Rect, palette: &Palette) {
    painter.rect(
        rect,
        control_radius(),
        palette.muted,
        Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
}

fn paint_segmented_option(
    ui: &Ui,
    response: &Response,
    selected: bool,
    icon: Option<Icon>,
    galley: std::sync::Arc<egui::Galley>,
    palette: &Palette,
) {
    let painter = ui.painter();
    let rect = response.rect;
    let enabled = ui.is_enabled();
    let dark = ui.visuals().dark_mode;
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let thumb_rect = if pressed { rect.shrink(0.5) } else { rect };
    let thumb_corner = control_sm_radius();
    if selected {
        painter.add(surface_shadow(dark).as_shape(thumb_rect, thumb_corner));
        let fill = if pressed {
            common::mix(palette.surface, palette.foreground, 0.05)
        } else {
            palette.surface
        };
        painter.rect_filled(thumb_rect, thumb_corner, fill);
    } else if pressed {
        painter.rect_filled(
            thumb_rect,
            thumb_corner,
            common::mix(palette.accent, palette.foreground, 0.05),
        );
    } else if hovered {
        painter.rect_filled(thumb_rect, thumb_corner, palette.accent);
    }
    if response.has_focus() {
        common::focus_ring(painter, thumb_rect, thumb_corner, palette);
    }
    let icon_width = if icon.is_some() {
        ICON_SMALL + SPACE_4
    } else {
        0.0
    };
    let ink = if selected || hovered || pressed {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    let ink = if enabled {
        ink
    } else {
        ink.gamma_multiply(0.5)
    };
    let mut x = rect.center().x - (galley.size().x + icon_width) / 2.0;
    if let Some(icon) = icon {
        let square = Rect::from_min_size(
            pos2(x, rect.center().y - ICON_SMALL / 2.0),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(painter, icon, square, ink, false);
        x += icon_width;
    }
    let y = rect.center().y - galley.size().y / 2.0;
    painter.galley(pos2(x, y), galley, ink);
}

/// [`segmented_with_icons`], returning each option's response in order.
pub(crate) fn segmented_responses<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    chosen: &mut T,
) -> (bool, Vec<Response>) {
    if options.is_empty() {
        return (false, Vec::new());
    }
    let mut responses = Vec::with_capacity(options.len());
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let mut picked = None;
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    let height = ROW_HEIGHT;
    let option_height = height - 2.0 * track_pad;
    let width = segmented_toggles_width(ui, options);
    let (track_rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(track_rect) {
        paint_segmented_track(ui.painter(), track_rect, &palette);
    }
    let layout = Layout::left_to_right(Align::Center);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(track_rect.shrink(track_pad))
            .layout(layout),
    );
    inner.spacing_mut().item_spacing.x = SPACE_0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    for (value, label, icon) in options {
        let selected = *chosen == *value;
        let galley =
            inner
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER);
        let option_width = segmented_option_width(&inner, &font, label, icon.is_some());
        let (rect, response) = inner.allocate_exact_size(vec2(option_width, option_height), sense);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, *label));
        if inner.is_rect_visible(rect) {
            paint_segmented_option(&inner, &response, selected, *icon, galley, &palette);
        }
        if response.clicked() && !selected {
            picked = Some(value.clone());
        }
        responses.push(response);
    }
    let changed = match picked {
        Some(value) => {
            *chosen = value;
            true
        }
        None => false,
    };
    (changed, responses)
}

/// Recessed track of independent filter toggle buttons.
pub(crate) fn segmented_toggles<T: Clone + PartialEq>(
    ui: &mut Ui,
    options: &[(T, &str, Option<Icon>)],
    on: &mut [bool],
) -> bool {
    if options.is_empty() {
        return false;
    }
    let palette = Palette::of(ui.ctx());
    let enabled = ui.is_enabled();
    let font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let track_pad = SPACE_2; // half-step: concentric inset between 8 px track and 6 px thumb
    let height = ROW_HEIGHT;
    let option_height = height - 2.0 * track_pad;
    let width = segmented_toggles_width(ui, options);
    let (track_rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if ui.is_rect_visible(track_rect) {
        paint_segmented_track(ui.painter(), track_rect, &palette);
    }
    let layout = Layout::left_to_right(Align::Center);
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(track_rect.shrink(track_pad))
            .layout(layout),
    );
    inner.spacing_mut().item_spacing.x = SPACE_0;
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let mut changed = false;
    for (index, (_, label, icon)) in options.iter().enumerate() {
        let selected = on.get(index).copied().unwrap_or(false);
        let galley =
            inner
                .painter()
                .layout_no_wrap((*label).to_owned(), font.clone(), Color32::PLACEHOLDER);
        let option_width = segmented_option_width(&inner, &font, label, icon.is_some());
        let (rect, response) = inner.allocate_exact_size(vec2(option_width, option_height), sense);
        response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, *label));
        if inner.is_rect_visible(rect) {
            paint_segmented_option(&inner, &response, selected, *icon, galley, &palette);
        }
        if response.clicked()
            && let Some(state) = on.get_mut(index)
        {
            *state = !selected;
            changed = true;
        }
    }
    changed
}
