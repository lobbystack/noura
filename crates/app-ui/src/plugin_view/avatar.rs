//! Avatars, pills and side panels. An avatar is an orb: a circle in a
//! palette color, lighter toward its top left, with a letter or an emoji
//! in it. It shows small before a list item's label and in a pill, and
//! large at the top of a profile. A pill is a rounded button with an
//! avatar and a label that opens and closes something, as the name at the
//! top of a conversation opens its side panel. A side panel runs down the
//! page's right edge, beside the rest of the page.

use app_core::{PluginAvatar, PluginEvent, ViewKind, ViewNode};
use egui::{
    Align2, Color32, Frame, Mesh, Pos2, Rect, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    accesskit::Role, epaint::Vertex, pos2, vec2,
};

use super::Kit;
use crate::theme::{
    HAIRLINE, SPACE_4, SPACE_8, SPACE_12, SPACE_16, SUBHEADING_SIZE, margin, margin_xy,
};
use crate::{
    common::{NodeBounds, mix},
    theme::{BODY_SIZE, Palette, Weight, font, pill as pill_radius},
};

/// The radius of a list item's or a pill's avatar.
pub(crate) const SMALL: f32 = 9.0;

/// The radius of a large avatar.
const LARGE: f32 = 28.0;

/// The room around a side panel's contents.
const SIDE_MARGIN: f32 = SPACE_16;

/// What `avatar` shows in its circle: its emoji or letters when the fonts
/// can draw them, or else the first letter of `name`, the Orb's or the
/// person's, or nothing. A glyph no font has never draws as a box.
pub(crate) fn avatar_text(
    ctx: &egui::Context,
    avatar: &PluginAvatar,
    name: Option<&str>,
) -> Option<String> {
    let family = font(ctx, BODY_SIZE, Weight::Medium);
    let drawable =
        |text: &str| !text.is_empty() && ctx.fonts_mut(|fonts| fonts.has_glyphs(&family, text));
    if let Some(text) = avatar.text.as_deref() {
        // The emoji font is monochrome: a presentation selector or a
        // joiner has no glyph of its own.
        let text: String = text
            .chars()
            .filter(|letter| !matches!(letter, '\u{FE0E}' | '\u{FE0F}' | '\u{200D}'))
            .collect();
        let text = text.trim();
        if drawable(text) {
            return Some(text.to_owned());
        }
    }
    let letter: String = name?
        .chars()
        .find(|letter| letter.is_alphanumeric())?
        .to_uppercase()
        .collect();
    drawable(&letter).then_some(letter)
}

/// Paint `avatar` centered at `center` with `radius`. When no custom text
/// or emoji is set, paint the colored Specular Orb icon; otherwise draw
/// the colored sphere with the custom text or emoji (falling back to
/// `name`'s first letter when the fonts can't draw that text).
pub(crate) fn paint(ui: &Ui, center: Pos2, radius: f32, avatar: &PluginAvatar, name: Option<&str>) {
    let palette = Palette::of(ui.ctx());
    let base = avatar.color.map_or(palette.muted_foreground, |color| {
        crate::theme::plugin_color(ui.ctx(), color)
    });
    let painter = ui.painter();
    if avatar.text.is_none() {
        crate::icons::paint(
            painter,
            crate::icons::AI,
            Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0)),
            base,
            true,
        );
        return;
    }
    // A fan of triangles from a light spot up and to the left of the
    // center, so the circle reads as a sphere.
    let light = mix(base, Color32::WHITE, 0.45);
    let spot = center + vec2(-radius * 0.35, -radius * 0.4);
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: spot,
        uv: Pos2::ZERO,
        color: light,
    });
    let steps = 48;
    for step in 0..=steps {
        let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
        mesh.vertices.push(Vertex {
            pos: center + radius * vec2(angle.cos(), angle.sin()),
            uv: Pos2::ZERO,
            color: base,
        });
    }
    for step in 0..steps {
        mesh.add_triangle(0, step + 1, step + 2);
    }
    painter.add(mesh);
    let Some(text) = avatar_text(ui.ctx(), avatar, name) else {
        return;
    };
    let text = text.as_str();
    // Dark text on the light colors, white on the others.
    let ink = if matches!(
        avatar.color,
        Some(app_core::PluginColor::Yellow | app_core::PluginColor::Orange)
    ) {
        Color32::from_black_alpha(200)
    } else {
        Color32::WHITE
    };
    let size = radius * if text.chars().count() > 2 { 0.7 } else { 1.0 };
    let galley = painter.layout_no_wrap(text.to_owned(), font(ui.ctx(), size, Weight::Medium), ink);
    let at = Align2::CENTER_CENTER.anchor_size(center, galley.size());
    painter.galley(at.min, galley, ink);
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
/// it opens shows or you point at it. A press sends `pressed`.
pub(super) fn pill(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Pill {
        label,
        avatar,
        open,
    } = &node.kind
    else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let text_font = font(ui.ctx(), BODY_SIZE, Weight::Medium);
    let lead = if avatar.is_some() {
        SMALL * 2.0 + 8.0
    } else {
        0.0
    };
    let padding = vec2(if avatar.is_some() { 8.0 } else { 14.0 }, 6.0);
    let room = (ui.available_width() - padding.x - lead - 14.0).max(0.0);
    let galley = egui::WidgetText::from(egui::RichText::new(label).font(text_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room,
        egui::TextStyle::Body,
    );
    let size = vec2(
        (lead + galley.size().x + 14.0 + padding.x).min(ui.available_width()),
        PILL_HEIGHT,
    );
    let id = kit.id(&node.id);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(rect, id, Sense::click());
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
        }
        let at = Align2::LEFT_CENTER.anchor_size(pos2(x, rect.center().y), galley.size());
        ui.painter().galley(at.min, galley, palette.foreground);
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
    let width = (width as f32).min(available.width() / 2.0);
    let panel = Rect::from_min_max(
        pos2(viewport.right() - width, viewport.top()),
        viewport.right_bottom(),
    );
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
    ui.painter()
        .rect_filled(panel, egui::CornerRadius::ZERO, palette.background);
    ui.painter().vline(
        panel.left(),
        panel.y_range(),
        Stroke::new(HAIRLINE, palette.border),
    );
    let inside = Rect::from_min_max(pos2(panel.left() + 1.0, panel.top()), panel.max);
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
fn is_side_setting(node: &ViewNode) -> bool {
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
    crate::common::section_card(ui.ctx())
        .inner_margin(margin_xy(SPACE_8, SPACE_8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt((&body.id, "body"))
                .max_height(BODY_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| super::node(ui, body, kit));
        });
}

/// Lay out a side panel's nodes as a centered header, a single card for
/// contiguous settings, and elevated cards under section headings.
fn side_panel_children(ui: &mut Ui, nodes: &[ViewNode], kit: &mut Kit) {
    let mut index = 0;
    while index < nodes.len() {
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
                                    ui.label(
                                        egui::RichText::new(text)
                                            .font(font(ui.ctx(), SUBHEADING_SIZE, Weight::Semibold))
                                            .color(Palette::of(ui.ctx()).foreground),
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
            });
            index += consumed;
            continue;
        }
        if is_side_setting(&nodes[index]) {
            let mut end = index + 1;
            while end < nodes.len() && is_side_setting(&nodes[end]) {
                end += 1;
            }
            crate::common::section_card(ui.ctx())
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
            for child in &nodes[index..end] {
                if let ViewKind::Host(app_core::HostKind::OrbCapabilities(orb)) = &child.kind {
                    crate::orb_capabilities::routines(ui, kit.app, orb);
                }
            }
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
                    crate::common::section_card(ui.ctx())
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

    use super::{avatar_text, paint};

    fn avatar(text: &str) -> PluginAvatar {
        PluginAvatar {
            text: Some(text.to_owned()),
            color: Some(PluginColor::Orange),
        }
    }

    /// An emoji the fonts hold draws as itself; one they lack, or a
    /// codepoint no font has, draws as the name's first letter, never as
    /// a box.
    #[test]
    fn an_avatar_draws_its_emoji_or_else_the_name_s_letter() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        let text = |shown: &str, name: Option<&str>| avatar_text(&ctx, &avatar(shown), name);
        assert_eq!(text("📒", Some("Bookkeeping")).as_deref(), Some("📒"));
        assert_eq!(text("✉️", Some("Mail")).as_deref(), Some("✉"));
        assert_eq!(text("AB", Some("Mail")).as_deref(), Some("AB"));
        assert_eq!(
            text("\u{10FFFD}", Some("bookkeeping")).as_deref(),
            Some("B")
        );
        assert_eq!(text("\u{10FFFD}", None), None);
        assert_eq!(
            avatar_text(
                &ctx,
                &PluginAvatar {
                    text: None,
                    color: None
                },
                Some("Research")
            )
            .as_deref(),
            Some("R")
        );
    }

    /// Without custom text, painting an avatar draws the colored Specular Orb
    /// icon (textured mesh, no text shape); with custom text, it draws the
    /// sphere mesh and text shape.
    #[test]
    fn paint_draws_specular_orb_when_text_is_none_and_sphere_when_set() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let orb = PluginAvatar {
            text: None,
            color: Some(PluginColor::Blue),
        };
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint(ui, pos2(20.0, 20.0), 9.0, &orb, Some("Noura"));
        });
        assert!(
            !output
                .shapes
                .iter()
                .any(|clipped| matches!(clipped.shape, Shape::Text(_))),
            "Specular Orb avatar should not paint an initial letter"
        );
        output.textures_delta.clear();

        let custom = avatar("📒");
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint(ui, pos2(20.0, 20.0), 9.0, &custom, Some("Bookkeeping"));
        });
        assert!(
            output
                .shapes
                .iter()
                .any(|clipped| matches!(clipped.shape, Shape::Text(_))),
            "custom avatar text should paint text over the sphere"
        );
        output.textures_delta.clear();
    }
}
