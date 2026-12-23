//! Selecting text with the pointer in what scrolls: labels whose selection
//! lasts while they're out of view, and scrolling as a drag nears an edge.

use egui::{
    Label, Pos2, Rect, Response, Sense, Stroke, Ui, WidgetInfo, WidgetText, accesskit::Role,
    text_selection::LabelSelectionState, vec2,
};

/// How near the top or bottom of the view a drag that selects text
/// scrolls it, in points, and how fast at most, in points a second.
const EDGE: f32 = 32.0;
const EDGE_SPEED: f32 = 1200.0;

/// While a drag that selects text is within [`EDGE`] of the top or bottom
/// of the view `shown`, or past it, scroll the view that way, faster the
/// nearer the edge. `ui` is the scrolling contents'.
pub(crate) fn scroll_near_edges(ui: &Ui, shown: Rect, pointer: Pos2) {
    let depth = if pointer.y < shown.top() + EDGE {
        shown.top() + EDGE - pointer.y
    } else if pointer.y > shown.bottom() - EDGE {
        shown.bottom() - EDGE - pointer.y
    } else {
        return;
    };
    let speed = EDGE_SPEED * (depth.abs() / EDGE).min(1.0);
    let dt = ui.input(|input| input.stable_dt).min(0.1);
    ui.scroll_with_delta_animation(
        vec2(0.0, depth.signum() * speed * dt),
        egui::style::ScrollAnimation::none(),
    );
    ui.ctx().request_repaint();
}

/// Where the pointer is while it drags out a selection of labels' text
/// that began in `area`.
pub(crate) fn dragging_from(ui: &Ui, area: Rect) -> Option<Pos2> {
    let pointer = ui.input(|input| {
        let pointer = &input.pointer;
        let began = pointer.press_origin()?;
        (pointer.primary_down() && pointer.is_decidedly_dragging() && area.contains(began))
            .then(|| pointer.latest_pos())
            .flatten()
    });
    // A press on anything but a label clears the selection.
    pointer.filter(|_| has_selection(ui))
}

/// Whether text of labels is selected.
pub(crate) fn has_selection(ui: &Ui) -> bool {
    ui.ctx()
        .plugin::<LabelSelectionState>()
        .lock()
        .has_selection()
}

/// [`Ui::add`] for a label in what scrolls. Its text stays selected when
/// it scrolls out of view.
pub(crate) fn label(ui: &mut Ui, label: Label) -> Response {
    text(ui, label, Role::Label)
}

/// [`Ui::link`], as [`label`].
pub(crate) fn link(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    self::text(ui, Label::new(text).sense(Sense::click()), Role::Link)
}

fn text(ui: &mut Ui, label: Label, role: Role) -> Response {
    let (at, galley, response) = label.layout_in_ui(ui);
    response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), galley.text()));
    let (color, underlined) = if role == Role::Link {
        (
            ui.visuals().hyperlink_color,
            response.hovered() || response.has_focus(),
        )
    } else {
        (
            ui.visuals().text_color(),
            response.has_focus() || response.highlighted(),
        )
    };
    let underline = if underlined {
        let width = if role == Role::Link {
            ui.style().interact(&response).fg_stroke.width
        } else {
            1.0
        };
        Stroke::new(width, color)
    } else {
        Stroke::NONE
    };
    if ui.is_rect_visible(response.rect) {
        LabelSelectionState::label_text_selection(ui, &response, at, galley, color, underline);
        if role == Role::Link && response.hovered() {
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    } else if !ui.is_sizing_pass() && has_selection(ui) {
        // egui drops a selection once a frame passes without the labels at
        // both its ends, and its own labels sit out while they're out of
        // view. This one takes part, but paints nothing. It does so at its
        // whole size: cut to the view, it would seem to lie at the view's
        // edge, and a drag past the edge would select it from far away.
        let (clip, opacity) = (ui.clip_rect(), ui.opacity());
        ui.set_clip_rect(Rect::EVERYTHING);
        ui.set_opacity(0.0);
        LabelSelectionState::label_text_selection(ui, &response, at, galley, color, underline);
        ui.set_opacity(opacity);
        ui.set_clip_rect(clip);
    }
    response
}
