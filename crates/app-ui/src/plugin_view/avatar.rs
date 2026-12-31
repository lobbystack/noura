//! Avatars, pills and side panels. An avatar is the Specular Orb icon
//! tinted in its palette color. It shows small before a list item's label
//! and in a pill, and large at the top of a side panel. A pill is a
//! rounded button with an avatar and a label that opens and closes
//! something, as the name at the top of a conversation opens its side
//! panel. A side panel runs down the page's right edge, beside the rest
//! of the page.

use app_core::{PluginAvatar, PluginEvent, ViewKind, ViewNode};
use egui::{
    Align2, Color32, Frame, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, WidgetInfo, accesskit::Role,
    pos2, vec2,
};

use super::Kit;
use crate::theme::{
    HAIRLINE, ICON_SMALL, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SUBHEADING_SIZE, SUPPORTING_SIZE,
    card_radius, margin, margin_xy,
};
use crate::{
    common::{NodeBounds, mix},
    icons,
    theme::{BODY_SIZE, Palette, Weight, font, pill as pill_radius},
};

/// The radius of a list item's or a pill's avatar.
pub(crate) const SMALL: f32 = 9.0;

/// The radius of a large avatar.
const LARGE: f32 = 28.0;

/// The room around a side panel's contents.
const SIDE_MARGIN: f32 = SPACE_16;

/// Scale factor so `icons::AI` (`r=9` in a `24×24` viewBox) draws its
/// visible circle at the full `radius * 2.0` diameter.
const ORB_ICON_SCALE: f32 = 12.0 / 9.0;

/// Paint `avatar` centered at `center` with visible circle radius `radius`,
/// always using the colored Specular Orb icon.
pub(crate) fn paint(
    ui: &Ui,
    center: Pos2,
    radius: f32,
    avatar: &PluginAvatar,
    _name: Option<&str>,
) {
    let palette = Palette::of(ui.ctx());
    let base = avatar.color.map_or(palette.muted_foreground, |color| {
        crate::theme::plugin_color(ui.ctx(), color)
    });
    let side = radius * 2.0 * ORB_ICON_SCALE;
    crate::icons::paint(
        ui.painter(),
        crate::icons::AI,
        Rect::from_center_size(center, vec2(side, side)),
        base,
        true,
    );
}

/// A large avatar in the middle of the line, as at the top of a profile.
/// Screen readers skip it: the name under it says who it is.
pub(super) fn large(ui: &mut Ui, avatar: &PluginAvatar) {
    let width = ui.available_width();
    let (_, rect) = ui.allocate_space(vec2(width, LARGE * 2.0 + SPACE_4));
    if ui.is_rect_visible(rect) {
        paint(ui, rect.center(), LARGE, avatar, None);
    }
}

/// A pill's height: its avatar and 6 points over and under it.
const PILL_HEIGHT: f32 = SMALL * 2.0 + 12.0;

/// A pill button: its avatar and label in a rounded box, filled while what
/// it opens shows or you point at it. Outside the side panel, hovering or
/// focusing reveals a right chevron with a short animation. A press sends
/// `pressed`.
pub(super) fn pill(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Pill {
        label,
        avatar,
        open,
    } = &node.kind
    else {
        return;
    };
    const CHEVRON_ICON: f32 = 12.0;
    const CHEVRON_ROOM: f32 = SPACE_4 + CHEVRON_ICON;
    const SIDE_PILL_ICON: f32 = 14.0;
    let palette = Palette::of(ui.ctx());
    let text_font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let side_activity = kit.side && node.id == "orb-panel-activity";
    let lead = if avatar.is_some() {
        SMALL * 2.0 + 8.0
    } else if side_activity {
        SIDE_PILL_ICON + 6.0
    } else {
        0.0
    };
    let padding = vec2(if avatar.is_some() { 8.0 } else { 14.0 }, 6.0);
    let id = kit.id(&node.id);
    let anim_id = id.with("chevron");
    let chevron_t = if kit.side {
        0.0
    } else {
        let show_last = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(anim_id))
            .unwrap_or(false);
        let duration = crate::theme::anim_time(ui.ctx(), 0.16);
        if duration == 0.0 {
            f32::from(show_last)
        } else {
            ui.ctx()
                .animate_bool_with_time(anim_id, show_last, duration)
        }
    };
    let extra = CHEVRON_ROOM * chevron_t;
    let room = (ui.available_width() - padding.x - lead - 14.0 - extra).max(0.0);
    let galley = egui::WidgetText::from(egui::RichText::new(label).font(text_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room,
        egui::TextStyle::Body,
    );
    let size = vec2(
        (lead + galley.size().x + extra + 14.0 + padding.x).min(ui.available_width()),
        PILL_HEIGHT,
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    if !kit.side {
        let show_last = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(anim_id))
            .unwrap_or(false);
        let show_now = response.hovered() || response.has_focus();
        ui.ctx()
            .data_mut(|data| data.insert_temp(anim_id, show_now));
        if show_now != show_last {
            ui.ctx().request_repaint();
        }
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label.as_str()));
    let expanded = *open;
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_expanded(expanded);
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, border) = if response.is_pointer_button_down_on() {
            (
                mix(palette.control_hover, palette.foreground, 0.10),
                mix(palette.border, palette.foreground, 0.16),
            )
        } else if *open {
            (
                mix(palette.control_hover, palette.foreground, 0.06),
                mix(palette.border, palette.foreground, 0.14),
            )
        } else if response.hovered() {
            (palette.control_hover, palette.border)
        } else {
            (palette.control, palette.border)
        };
        if !response.is_pointer_button_down_on() && !response.hovered() && !*open {
            let shadow =
                crate::theme::surface_shadow(ui.visuals().dark_mode).as_shape(rect, pill_radius());
            painter.add(shadow);
        }
        painter.rect_filled(rect, pill_radius(), fill);
        painter.rect_stroke(
            rect,
            pill_radius(),
            Stroke::new(HAIRLINE, border),
            egui::StrokeKind::Inside,
        );
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, pill_radius(), &palette);
        }
        let mut x = rect.left() + padding.x;
        if let Some(avatar) = avatar {
            paint(
                ui,
                pos2(x + SMALL, rect.center().y),
                SMALL,
                avatar,
                Some(label),
            );
            x += lead;
        } else if side_activity {
            let icon_rect = Rect::from_center_size(
                pos2(x + SIDE_PILL_ICON / 2.0, rect.center().y),
                vec2(SIDE_PILL_ICON, SIDE_PILL_ICON),
            );
            icons::paint(
                painter,
                icons::CHART,
                icon_rect,
                if *open {
                    palette.foreground
                } else {
                    palette.muted_foreground
                },
                false,
            );
            x += lead;
        }
        let at = Align2::LEFT_CENTER.anchor_size(pos2(x, rect.center().y), galley.size());
        let text_right = at.right();
        ui.painter().galley(at.min, galley, palette.foreground);
        if chevron_t > 0.01 {
            let offset = (1.0 - chevron_t) * -4.0;
            let icon_rect = Rect::from_center_size(
                pos2(
                    text_right + SPACE_4 + CHEVRON_ICON / 2.0 + offset,
                    rect.center().y,
                ),
                vec2(CHEVRON_ICON, CHEVRON_ICON),
            );
            crate::icons::paint(
                painter,
                crate::icons::CARET_RIGHT,
                icon_rect,
                palette.muted_foreground.gamma_multiply(chevron_t),
                false,
            );
        }
    }
    if response.clicked() {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}

/// A conversation's name at the top of its page: a pill's text in a pill's
/// place, with no box since it opens nothing.
pub(super) fn name(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    let galley = egui::WidgetText::from(egui::RichText::new(text).font(font(
        ui.ctx(),
        BODY_SIZE,
        Weight::Medium,
    )))
    .into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        ui.available_width(),
        egui::TextStyle::Body,
    );
    let size = vec2(galley.size().x, PILL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Heading, true, text));
    let at = Align2::LEFT_CENTER.anchor_size(rect.left_center(), galley.size());
    ui.painter().galley(at.min, galley, palette.foreground);
}

/// The view's own panel when its last child is a side panel: the side
/// panel down the page's right edge, from its top to its bottom, and the
/// other children in the room to its left.
/// Minimum viewport width before the side panel shares the page beside the
/// main content instead of filling the viewport.
const SIDE_BY_SIDE_MIN: f32 = 480.0;

pub(super) fn page_with_side_panel(
    ui: &mut Ui,
    rest: &[ViewNode],
    side: &ViewNode,
    (label, width): (&str, u32),
    kit: &mut Kit,
) {
    let palette = Palette::of(ui.ctx());
    let available = ui.available_rect_before_wrap();
    // The page scrolls inside its viewport, which the clip rect is; the
    // panel runs past the page's margins to the viewport's edges.
    let viewport = ui.clip_rect();
    let full_panel = viewport.width() < SIDE_BY_SIDE_MIN;
    let width = if full_panel {
        viewport.width()
    } else {
        (width as f32).min(available.width() / 2.0)
    };
    let panel = Rect::from_min_max(
        pos2(viewport.right() - width, viewport.top()),
        viewport.right_bottom(),
    );
    if !full_panel {
        let main = Rect::from_min_max(
            available.min,
            pos2(
                (panel.left() - 24.0).max(available.left()),
                available.bottom(),
            ),
        );
        let mut main_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(main)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        super::page_children(&mut main_ui, rest, kit);
        // Only the room to the panel's left counts toward the page's size, so
        // the page never scrolls sideways.
        ui.allocate_rect(
            Rect::from_min_size(
                available.min,
                vec2(main.width(), main_ui.min_rect().height()),
            ),
            Sense::hover(),
        );
    }
    ui.painter()
        .rect_filled(panel, egui::CornerRadius::ZERO, palette.background);
    if !full_panel {
        ui.painter().vline(
            panel.left(),
            panel.y_range(),
            Stroke::new(HAIRLINE, palette.border),
        );
    }
    let inside = if full_panel {
        panel
    } else {
        Rect::from_min_max(pos2(panel.left() + 1.0, panel.top()), panel.max)
    };
    let mut panel_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(inside)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(inside.intersect(viewport));
    egui::ScrollArea::vertical()
        .id_salt((&side.id, "side-panel"))
        .auto_shrink(false)
        .show(&mut panel_ui, |ui| {
            // kit-ok: side panel scroll content padding
            Frame::new()
                .inner_margin(crate::theme::margin(SIDE_MARGIN))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let builder = UiBuilder::new()
                        .accessibility_role(Role::Complementary)
                        .accessibility_label(label);
                    ui.push_id(&side.id, |ui| {
                        ui.bounded_scope(builder, |ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_16;
                            let side_before = std::mem::replace(&mut kit.side, true);
                            side_panel_children(ui, &side.children, kit);
                            kit.side = side_before;
                        });
                    });
                });
        });
}

/// Whether `node` belongs inside the side panel's grouped settings card.
/// `orb-routines` renders its own calm section in the Profile view.
fn is_side_setting(node: &ViewNode) -> bool {
    if node.id == "orb-routines" {
        return false;
    }
    matches!(
        node.kind,
        ViewKind::GroupedPicker { .. }
            | ViewKind::Input {
                value: app_core::InputValue::Choice(_),
                ..
            }
            | ViewKind::Host(app_core::HostKind::OrbCapabilities(_))
    )
}

/// Circular icon button used in the Orb side panel top bar (Settings gear,
/// Back arrow, Close `×`).
fn side_icon_button(ui: &mut Ui, id: egui::Id, icon: icons::Icon, label: &str) -> egui::Response {
    const BUTTON: f32 = 28.0;
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.is_pointer_button_down_on() {
            mix(palette.control_hover, palette.foreground, 0.10)
        } else if response.hovered() {
            palette.control_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, pill_radius(), fill);
        }
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, pill_radius(), &palette);
        }
        let icon_rect = Rect::from_center_size(rect.center(), vec2(ICON_SMALL, ICON_SMALL));
        let ink = if response.hovered() {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        icons::paint(painter, icon, icon_rect, ink, false);
    }
    response
}

/// A subtle muted section heading matching the kernel-drawn Routines header.
fn side_section_heading(ui: &mut Ui, text: &str) {
    let palette = Palette::of(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Heading)
        .accessibility_label(text);
    ui.bounded_scope(builder, |ui| {
        ui.label(
            egui::RichText::new(text)
                .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium))
                .color(palette.muted_foreground),
        );
    });
}

/// A contextual suggestion row card (clock icon + label) in the Profile panel.
fn suggested_row(ui: &mut Ui, node: &ViewNode, label: &str, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let id = kit.id(&node.id);
    let height = 40.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.is_pointer_button_down_on() {
            mix(palette.control_hover, palette.foreground, 0.08)
        } else if response.hovered() {
            palette.control_hover
        } else {
            palette.control
        };
        painter.rect_filled(rect, card_radius(), fill);
        painter.rect_stroke(
            rect,
            card_radius(),
            Stroke::new(HAIRLINE, palette.border),
            egui::StrokeKind::Inside,
        );
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, card_radius(), &palette);
        }
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + SPACE_12 + ICON_SMALL / 2.0, rect.center().y),
            vec2(ICON_SMALL, ICON_SMALL),
        );
        icons::paint(
            painter,
            icons::CLOCK,
            icon_rect,
            palette.muted_foreground,
            false,
        );
        let text_left = icon_rect.right() + SPACE_8;
        let room = (rect.right() - SPACE_12 - text_left).max(0.0);
        let galley = egui::WidgetText::from(egui::RichText::new(label).font(font(
            ui.ctx(),
            BODY_SIZE,
            Weight::Medium,
        )))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            room,
            egui::TextStyle::Body,
        );
        let at = Align2::LEFT_CENTER.anchor_size(pos2(text_left, rect.center().y), galley.size());
        painter.galley(at.min, galley, palette.foreground);
    }
    if response.clicked() {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}

/// Subtle muted text action (such as "Hide" on the Suggested heading).
fn muted_text_button(ui: &mut Ui, node: &ViewNode, label: &str, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    let id = kit.id(&node.id);
    let galley = egui::WidgetText::from(egui::RichText::new(label).font(font(
        ui.ctx(),
        SUPPORTING_SIZE,
        Weight::Medium,
    )))
    .into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let size = galley.size() + vec2(SPACE_8, SPACE_4);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.has_focus() {
            crate::common::focus_ring(painter, rect, pill_radius(), &palette);
        }
        let ink = if response.hovered() || response.is_pointer_button_down_on() {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        let at = Align2::CENTER_CENTER.anchor_size(rect.center(), galley.size());
        painter.galley(at.min, galley, ink);
    }
    if response.clicked() {
        kit.events.push(PluginEvent::Pressed(node.id.clone()));
    }
}

/// A full-width hairline divider separating rows inside a side panel card.
fn side_divider(ui: &mut Ui) {
    let palette = Palette::of(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HAIRLINE), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(HAIRLINE, palette.border),
    );
}

/// The tallest a side panel draws a body before the text scrolls, so the
/// settings under it stay in reach.
const BODY_HEIGHT: f32 = 220.0;

/// A body you edit in place, in a card of its own.
fn body_card(ui: &mut Ui, body: &ViewNode, kit: &mut Kit) {
    crate::kit::section_card(ui.ctx())
        .inner_margin(margin_xy(SPACE_8, SPACE_8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt((&body.id, "body"))
                .max_height(BODY_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| super::node(ui, body, kit));
        });
}

/// Lay out a side panel's nodes with a right-aligned Close button, a
/// centered header (Avatar + editable name + Activity pill), calm Profile
/// sections (About, Routines, Suggested, and settings card), or Activity runs.
fn side_panel_children(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let mut index = 0;
    while index < nodes.len() {
        // Top bar: right-aligned Close `×` button.
        if nodes[index].id == "orb-panel-close"
            && let ViewKind::Button {
                label: close_label, ..
            } = &nodes[index].kind
        {
            let close_node = &nodes[index];
            ui.horizontal(|ui| {
                ui.set_width(ui.available_width());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if side_icon_button(ui, kit.id(&close_node.id), icons::CLOSE, close_label)
                        .clicked()
                    {
                        kit.events.push(PluginEvent::Pressed(close_node.id.clone()));
                    }
                });
            });
            index += 1;
            continue;
        }
        if let ViewKind::Avatar(avatar) = &nodes[index].kind {
            let mut consumed = 1;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_8;
                large(ui, avatar);
                if let Some(next) = nodes.get(index + 1) {
                    match &next.kind {
                        ViewKind::Heading {
                            level: app_core::HeadingLevel::Section,
                            text,
                            detail: None,
                            icon: None,
                        } if next.children.is_empty() => {
                            let builder = UiBuilder::new()
                                .accessibility_role(Role::Heading)
                                .accessibility_label(text);
                            ui.bounded_scope(builder, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(text)
                                                .font(font(
                                                    ui.ctx(),
                                                    SUBHEADING_SIZE,
                                                    Weight::Semibold,
                                                ))
                                                .color(Palette::of(ui.ctx()).foreground),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                            consumed = 2;
                        }
                        ViewKind::Editable {
                            style: app_core::EditableStyle::Title,
                            ..
                        } => {
                            super::node(ui, next, kit);
                            consumed = 2;
                        }
                        _ => {}
                    }
                }
                if let Some(after) = nodes.get(index + consumed)
                    && matches!(after.kind, ViewKind::Pill { .. })
                {
                    ui.add_space(SPACE_4);
                    ui.vertical_centered(|ui| pill(ui, after, kit));
                    consumed += 1;
                }
            });
            index += consumed;
            continue;
        }
        // Kernel-drawn Routines section in Profile view (hidden when empty).
        if nodes[index].id == "orb-routines"
            && let ViewKind::Host(app_core::HostKind::OrbCapabilities(orb)) = &nodes[index].kind
        {
            crate::orb_capabilities::routines(ui, kit.app, orb);
            index += 1;
            continue;
        }
        // Profile About section: muted heading + scrollable editable description card.
        if nodes[index].id == "orb-about"
            && let ViewKind::Heading { text, .. } = &nodes[index].kind
        {
            let mut consumed = 1;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_8;
                side_section_heading(ui, text);
                if let Some(next) = nodes.get(index + 1) {
                    match &next.kind {
                        ViewKind::Editable {
                            style: app_core::EditableStyle::Body,
                            ..
                        } => {
                            body_card(ui, next, kit);
                            consumed = 2;
                        }
                        ViewKind::Text(_) if next.id == "instructions-problem" => {
                            super::node(ui, next, kit);
                            consumed = 2;
                        }
                        _ => {}
                    }
                }
            });
            index += consumed;
            continue;
        }
        // Profile Suggested section: muted heading + right-aligned Hide + card rows.
        if nodes[index].id == "orb-suggested-heading"
            && let ViewKind::Heading { text, .. } = &nodes[index].kind
        {
            let mut end = index + 1;
            while end < nodes.len()
                && matches!(nodes[end].kind, ViewKind::Button { .. })
                && nodes[end].id.starts_with("orb-suggest-")
            {
                end += 1;
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_8;
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    side_section_heading(ui, text);
                    if let Some(hide) = nodes[index].children.first()
                        && let ViewKind::Button { label, .. } = &hide.kind
                    {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            muted_text_button(ui, hide, label, kit);
                        });
                    }
                });
                for item in &nodes[index + 1..end] {
                    if let ViewKind::Button { label, .. } = &item.kind {
                        suggested_row(ui, item, label, kit);
                    }
                }
            });
            index = end;
            continue;
        }
        // Activity runs list inside a card.
        if nodes[index].id == "orb-runs" && matches!(nodes[index].kind, ViewKind::List { .. }) {
            crate::kit::section_card(ui.ctx())
                .inner_margin(margin(SPACE_12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    super::node(ui, &nodes[index], kit);
                });
            index += 1;
            continue;
        }
        if nodes[index].id == "activity-empty"
            && let ViewKind::Text(text) = &nodes[index].kind
        {
            ui.add_space(SPACE_8);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(text)
                        .font(font(ui.ctx(), BODY_SIZE, Weight::Regular))
                        .color(Palette::of(ui.ctx()).muted_foreground),
                );
            });
            index += 1;
            continue;
        }
        if is_side_setting(&nodes[index]) {
            let mut end = index + 1;
            while end < nodes.len() && is_side_setting(&nodes[end]) {
                end += 1;
            }
            crate::kit::section_card(ui.ctx())
                .inner_margin(margin_xy(SPACE_16, SPACE_12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = SPACE_8;
                    for (pos, child) in nodes[index..end].iter().enumerate() {
                        if pos > 0 {
                            side_divider(ui);
                        }
                        super::node(ui, child, kit);
                    }
                });
            index = end;
            continue;
        }
        if matches!(
            nodes[index].kind,
            ViewKind::Editable {
                style: app_core::EditableStyle::Body,
                ..
            }
        ) {
            body_card(ui, &nodes[index], kit);
            index += 1;
            continue;
        }
        if matches!(
            nodes[index].kind,
            ViewKind::Heading {
                level: app_core::HeadingLevel::Section,
                ..
            }
        ) {
            let mut end = index + 1;
            while end < nodes.len()
                && !matches!(
                    nodes[end].kind,
                    ViewKind::Heading { .. } | ViewKind::Section { .. } | ViewKind::Avatar(_)
                )
                && !is_side_setting(&nodes[end])
            {
                end += 1;
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = SPACE_8;
                super::node(ui, &nodes[index], kit);
                if index + 1 < end {
                    crate::kit::section_card(ui.ctx())
                        .inner_margin(margin(SPACE_12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = SPACE_8;
                            super::children(ui, &nodes[index + 1..end], kit);
                        });
                }
            });
            index = end;
            continue;
        }
        super::node(ui, &nodes[index], kit);
        index += 1;
    }
}

#[cfg(test)]
mod tests {
    use app_core::{PluginAvatar, PluginColor};
    use egui::{Shape, pos2};

    use super::{ORB_ICON_SCALE, SMALL, paint};

    /// Every avatar paints the Specular Orb icon scaled so its visible
    /// circle matches `radius * 2.0`, ignoring any legacy `text` value.
    #[test]
    fn paint_always_draws_scaled_specular_orb_without_text() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for text in [None, Some("🌱".to_owned()), Some("📒".to_owned())] {
            let orb = PluginAvatar {
                text,
                color: Some(PluginColor::Green),
            };
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                paint(ui, pos2(20.0, 20.0), SMALL, &orb, Some("Garden"));
            });
            assert!(
                !output
                    .shapes
                    .iter()
                    .any(|clipped| matches!(clipped.shape, Shape::Text(_))),
                "Orb avatar should never paint text or emoji"
            );
            let bounds = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                    _ => None,
                })
                .next()
                .expect("Specular Orb icon should paint a mesh");
            let expected = SMALL * 2.0 * ORB_ICON_SCALE;
            assert!(
                (bounds.width() - expected).abs() < 0.5 && (bounds.height() - expected).abs() < 0.5,
                "expected scaled icon rect {expected}x{expected}, got {bounds:?}"
            );
            output.textures_delta.clear();
        }
    }
}
