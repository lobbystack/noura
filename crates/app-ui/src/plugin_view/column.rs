//! A page that reads top to bottom: a column in the middle of the page,
//! its sections under their titles, and rows that open what they name,
//! as Orbs Home lays out its runs.

use app_core::{ActivityState, PluginEvent, ViewKind, ViewNode};
use egui::{Rect, Sense, Ui, UiBuilder, WidgetInfo, accesskit::Role, pos2, vec2};

use super::{Kit, children};
use crate::{
    common::{NodeBounds, mix},
    icons,
    theme::{
        BODY_SIZE, HAIRLINE, ICON_SMALL, ICON_XS, Palette, SPACE_4, SPACE_8, SPACE_12,
        SUPPORTING_SIZE, TITLE_SIZE, Weight, control_radius, control_sm_radius, font, margin, pill,
    },
};

/// A row narrower than this leaves out its chip, as in a side panel.
const CHIP_ROOM: f32 = 420.0;

/// The column `node`, at most `width` points wide, in the middle of the
/// room it has. A large avatar at its top, which stands in for the page's
/// title, sits lower, where a title's room would end.
pub(super) fn column(ui: &mut Ui, node: &ViewNode, width: u32, kit: &mut Kit) {
    let available = ui.available_rect_before_wrap();
    let width = available.width().min(width as f32);
    let rect = Rect::from_min_size(
        pos2(available.center().x - width / 2.0, available.top()),
        vec2(width, available.height()),
    );
    let leads_with_avatar = node
        .children
        .first()
        .is_some_and(|child| matches!(child.kind, ViewKind::Avatar(_)));
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::top_down(egui::Align::Min))
        .accessibility_role(Role::Group);
    ui.bounded_scope(builder, |ui| {
        ui.set_width(width);
        if leads_with_avatar {
            let room = ui.clip_rect().height();
            ui.add_space((room * 0.14).clamp(24.0, 140.0));
        }
        let outer = std::mem::replace(&mut kit.in_column, true);
        children(ui, &node.children, kit);
        kit.in_column = outer;
    });
}

/// The section `node`: its title, with its count after it, then what it
/// holds. A section that opens and closes has a title that is a button,
/// and shows what it holds only while open.
pub(super) fn section(
    ui: &mut Ui,
    node: &ViewNode,
    (title, count, open): (&str, Option<u32>, Option<bool>),
    kit: &mut Kit,
) {
    if header(ui, title, count, open) {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
    if open != Some(false) && !node.children.is_empty() {
        ui.add_space(-ui.spacing().item_spacing.y + SPACE_4);
        let builder = UiBuilder::new()
            .accessibility_role(Role::Group)
            .accessibility_label(title);
        ui.bounded_scope(builder, |ui| {
            ui.spacing_mut().item_spacing.y = crate::theme::spacing(ui.ctx()).gap_tight;
            if kit.side {
                crate::common::section_card(ui.ctx())
                    .inner_margin(margin(SPACE_12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = SPACE_8;
                        children(ui, &node.children, kit);
                    });
            } else {
                children(ui, &node.children, kit);
            }
        });
    }
}

/// A section's title, with its count after it, as a heading at level 1.
/// With `open` set, the title is a button that opens and closes the
/// section. Returns whether you pressed it. Waiting for you, which Noura
/// draws itself, heads its list with the same title.
pub(crate) fn header(ui: &mut Ui, title: &str, count: Option<u32>, open: Option<bool>) -> bool {
    header_with_icon(ui, title, count, open, None)
}

/// [`header`] with an optional icon before its title, as the Inbox's
/// sections use.
pub(crate) fn header_with_icon(
    ui: &mut Ui,
    title: &str,
    count: Option<u32>,
    open: Option<bool>,
    icon: Option<icons::Icon>,
) -> bool {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Heading)
        .accessibility_label(title);
    ui.bounded_scope(builder, |ui| {
        let heading_id = ui.unique_id();
        ui.ctx().accesskit_node_builder(heading_id, |builder| {
            builder.set_level(1);
        });
        let title_font = font(ui.ctx(), TITLE_SIZE, Weight::Medium);
        let count_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
        let title_galley =
            ui.painter()
                .layout_no_wrap(title.to_owned(), title_font, palette.foreground);
        let count_galley = count.map(|count| {
            ui.painter()
                .layout_no_wrap(count.to_string(), count_font, palette.muted_foreground)
        });
        let caret = open.map(|open| {
            if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            }
        });
        let icon_room = if icon.is_some() {
            crate::theme::ICON_SMALL + crate::theme::spacing(ui.ctx()).gap_icon
        } else {
            0.0
        };
        let mut width = icon_room + title_galley.size().x;
        if let Some(galley) = &count_galley {
            width += 8.0 + galley.size().x;
        }
        if caret.is_some() {
            width += 6.0 + 12.0;
        }
        let height = 28.0;
        let sense = if open.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width + 4.0, height), sense);
        if let Some(open) = open {
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
            let spoken = count.map(|count| count.to_string());
            ui.ctx().accesskit_node_builder(response.id, |builder| {
                builder.set_expanded(open);
                if let Some(count) = spoken {
                    builder.set_description(count);
                }
            });
        } else if let Some(count) = count {
            let spoken = count.to_string();
            ui.ctx().accesskit_node_builder(heading_id, |builder| {
                builder.set_description(spoken);
            });
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            let pressed = open.is_some() && response.is_pointer_button_down_on();
            let hovered = open.is_some() && response.hovered();
            if pressed {
                painter.rect_filled(
                    rect,
                    control_sm_radius(),
                    mix(palette.accent, palette.foreground, 0.05),
                );
            } else if hovered {
                painter.rect_filled(
                    rect,
                    control_sm_radius(),
                    palette.accent.gamma_multiply(0.55),
                );
            }
            if response.has_focus() {
                crate::common::focus_ring(painter, rect.expand(2.0), control_radius(), &palette);
            }
            let mut x = rect.left();
            let y = rect.center().y;
            if let Some(icon) = icon {
                let square = Rect::from_center_size(
                    pos2(x + crate::theme::ICON_SMALL / 2.0, y),
                    vec2(crate::theme::ICON_SMALL, crate::theme::ICON_SMALL),
                );
                icons::paint(painter, icon, square, palette.muted_foreground, false);
                x += icon_room;
            }
            let title_width = title_galley.size().x;
            painter.galley(
                pos2(x, y - title_galley.size().y / 2.0),
                title_galley,
                palette.foreground,
            );
            x += title_width;
            if let Some(galley) = count_galley {
                x += 8.0;
                let count_width = galley.size().x;
                painter.galley(
                    pos2(x, y - galley.size().y / 2.0 + 1.0),
                    galley,
                    palette.muted_foreground,
                );
                x += count_width;
            }
            if let Some(caret) = caret {
                let square = Rect::from_center_size(pos2(x + 6.0 + 6.0, y), vec2(ICON_XS, ICON_XS));
                let color = if pressed {
                    palette.foreground.gamma_multiply(0.75)
                } else if hovered {
                    palette.foreground
                } else {
                    palette.muted_foreground
                };
                icons::paint(painter, caret, square, color, false);
            }
        }
        open.is_some() && response.clicked()
    })
    .inner
}

/// The mark before a row's title for how far it has come.
fn mark(
    ctx: &egui::Context,
    state: ActivityState,
    palette: &Palette,
) -> (icons::Icon, egui::Color32) {
    match state {
        ActivityState::Waiting => (icons::CIRCLE, palette.muted_foreground),
        ActivityState::Running => (
            icons::SPINNER,
            crate::theme::plugin_color(ctx, app_core::PluginColor::Blue),
        ),
        ActivityState::Done => (icons::DONE, palette.muted_foreground),
        ActivityState::Failed => (icons::FAILED, palette.destructive),
        ActivityState::Denied => (icons::CLOSE, palette.muted_foreground),
        ActivityState::Stopped => (icons::STOP, palette.muted_foreground),
    }
}

/// What a link row shows.
pub(super) struct RowParts<'a> {
    pub(super) title: &'a str,
    pub(super) subtitle: Option<&'a str>,
    pub(super) state: Option<ActivityState>,
    pub(super) chip: Option<&'a str>,
    pub(super) detail: Option<&'a str>,
}

/// A row that opens what it names: its mark, its title over its
/// subtitle, then its chip and its detail at its end. Screen readers read
/// it as a link named by its title, described by its subtitle and chip.
pub(super) fn link_row(ui: &mut Ui, node: &ViewNode, parts: &RowParts, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let width = ui.available_width();
    let height = if parts.subtitle.is_some() { 52.0 } else { 36.0 };
    let id = kit.id(&node.id);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    let chip = parts.chip.filter(|_| width >= CHIP_ROOM);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, parts.title));
    let description: Vec<&str> = [parts.subtitle, chip].into_iter().flatten().collect();
    if !description.is_empty() {
        let description = description.join(", ");
        ui.ctx().accesskit_node_builder(response.id, |builder| {
            builder.set_description(description);
        });
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.is_pointer_button_down_on() {
            painter.rect_filled(
                rect,
                control_sm_radius(),
                mix(palette.accent, palette.foreground, 0.04),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, control_sm_radius(), palette.accent);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, control_sm_radius(), &palette);
        }
        let mut left = rect.left() + 10.0;
        let mut right = rect.right() - 10.0;
        let first_line = if parts.subtitle.is_some() {
            rect.top() + 17.0
        } else {
            rect.center().y
        };
        if let Some(state) = parts.state {
            let (icon, color) = mark(ui.ctx(), state, &palette);
            let square =
                Rect::from_center_size(pos2(left + 8.0, first_line), vec2(ICON_SMALL, ICON_SMALL));
            if state == ActivityState::Running {
                crate::common::paint_spinner(ui, square, color);
            } else {
                icons::paint(ui.painter(), icon, square, color, false);
            }
            left += 26.0;
        }
        let painter = ui.painter();
        if let Some(detail) = parts.detail {
            let galley = painter.layout_no_wrap(
                detail.to_owned(),
                font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular),
                palette.muted_foreground,
            );
            let at = pos2(right - galley.size().x, first_line - galley.size().y / 2.0);
            right = at.x - 12.0;
            painter.galley(at, galley, palette.muted_foreground);
        }
        if let Some(chip) = chip {
            let galley = painter.layout_no_wrap(
                chip.to_owned(),
                font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
                palette.foreground,
            );
            let chip_rect = Rect::from_min_max(
                pos2(right - galley.size().x - 20.0, first_line - 12.0),
                pos2(right, first_line + 12.0),
            );
            painter.rect(
                chip_rect,
                pill(),
                palette.muted,
                egui::Stroke::new(HAIRLINE, palette.border),
                egui::StrokeKind::Inside,
            );
            painter.galley(
                chip_rect.center() - galley.size() / 2.0,
                galley,
                palette.foreground,
            );
            right = chip_rect.left() - 12.0;
        }
        let room = (right - left).max(24.0);
        // A title too long for the row is cut between words, as run
        // titles are everywhere they show.
        let title_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
        let fits = |text: &str| {
            painter
                .layout_no_wrap(text.to_owned(), title_font.clone(), palette.foreground)
                .size()
                .x
                <= room
        };
        let title = painter.layout_no_wrap(
            app_core::shorten(parts.title, fits),
            title_font.clone(),
            palette.foreground,
        );
        painter.galley(
            pos2(left, first_line - title.size().y / 2.0),
            title,
            palette.foreground,
        );
        if let Some(subtitle) = parts.subtitle {
            let galley = egui::WidgetText::from(egui::RichText::new(subtitle).font(font(
                ui.ctx(),
                BODY_SIZE,
                Weight::Regular,
            )))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                (rect.right() - 10.0 - left).max(24.0),
                egui::TextStyle::Body,
            );
            painter.galley(
                pos2(left, first_line + 11.0),
                galley,
                palette.muted_foreground,
            );
        }
    }
    kit.anchor(&node.id, rect, false);
    if response.clicked() {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}
