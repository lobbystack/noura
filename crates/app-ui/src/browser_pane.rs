//! The browser pane (ticket 14): a live screencast of the Orb's browser,
//! its page's address above it, the Orb's cursor with its name, Take over
//! and Done, Expand, and the sign-in or payment wait. Noura draws it
//! wherever a plugin places `host(browser-pane(run))`, and in its own tab
//! when you choose Expand. Frames and input go between `app-core`
//! and this module and never through a plugin.

use std::collections::HashMap;

use app_core::{
    App, BrowserControl, BrowserPane, PaneButton, PaneInput, PaneKey, PaneMouse, PluginAvatar,
};
use egui::{
    Color32, ColorImage, Frame, Id, Label, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::{
    common::{Btn, Size, Variant},
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_4, SPACE_8, SUPPORTING_SIZE, TITLE_SIZE, Weight,
        card_radius, control_sm_radius, font, margin, pill, surface_shadow,
    },
};

/// The prefix of the page ID of a pane open in its own tab.
const LARGER_PREFIX: &str = "browser-pane:";

/// The pane of the run `run` as a host part a plugin places. Draws nothing
/// when the run hasn't used its browser.
pub(crate) fn part(ui: &mut Ui, app: &mut App, run: &str) {
    let Some(pane) = app.browser_pane(run) else {
        return;
    };
    draw(ui, app, &pane, false);
}

/// The pane of a run opened larger, in its own tab.
pub(crate) fn larger(ui: &mut Ui, app: &mut App, run: &str) {
    let Some(pane) = app.browser_pane(run) else {
        return;
    };
    ui.vertical_centered(|ui| {
        ui.set_max_width(960.0);
        draw(ui, app, &pane, true);
    });
}

/// The run a page ID opened larger shows.
pub(crate) fn run_of_page(page_id: &str) -> Option<&str> {
    page_id.strip_prefix(LARGER_PREFIX)
}

/// The cached textures of the panes' newest frames, by run.
#[derive(Default, Clone)]
struct Textures {
    frames: HashMap<String, (u64, TextureHandle)>,
}

fn textures(ui: &Ui) -> Textures {
    ui.ctx()
        .data(|data| data.get_temp::<Textures>(Id::unique("browser-pane-textures")))
        .unwrap_or_default()
}

fn keep_textures(ui: &Ui, held: Textures) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(Id::unique("browser-pane-textures"), held));
}

/// The texture of `pane`'s newest frame, uploaded when its sequence moved
/// on, or none when it has no frame to decode.
fn frame_texture(ui: &Ui, pane: &BrowserPane) -> Option<(TextureHandle, Vec2)> {
    let frame = pane.frame.as_ref()?;
    let mut held = textures(ui);
    let stale = held
        .frames
        .get(&pane.run)
        .is_none_or(|(seq, _)| *seq != frame.seq);
    if stale {
        let decoded = image::load_from_memory(&frame.jpeg).ok()?.to_rgba8();
        let size = vec2(decoded.width() as f32, decoded.height() as f32);
        let image = ColorImage::from_rgba_unmultiplied(
            [decoded.width() as usize, decoded.height() as usize],
            decoded.as_raw(),
        );
        let texture = ui.ctx().load_texture(
            format!("browser-pane:{seq}", seq = frame.seq),
            image,
            TextureOptions::LINEAR,
        );
        held.frames.insert(pane.run.clone(), (frame.seq, texture));
        keep_textures(ui, held);
        let held = textures(ui);
        let (_, texture) = held.frames.get(&pane.run)?.clone();
        return Some((texture, size));
    }
    let (_, texture) = held.frames.get(&pane.run)?.clone();
    let size = texture.size_vec2();
    Some((texture, size))
}

fn draw(ui: &mut Ui, app: &mut App, pane: &BrowserPane, large: bool) {
    let lang = app.lang();
    let palette = Palette::of(ui.ctx());
    let orb_color = pane.orb_avatar.color.map_or(palette.foreground, |color| {
        crate::theme::plugin_color(ui.ctx(), color)
    });
    let taking_over = pane.control == BrowserControl::You;
    let mut take_over = false;
    let mut done = false;
    let mut open_larger = false;

    ui.push_id(("browser-pane", &pane.run), |ui| {
        // The heading row: Browser, at the start; Open larger and Take over
        // or Done at the end.
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(lang.pick("Browser", "Navigateur", "Navegador"))
                    .font(font(ui.ctx(), TITLE_SIZE, Weight::Medium))
                    .color(palette.foreground),
            );
            let actions = if taking_over {
                lang.pick("Done", "Terminé", "Listo")
            } else {
                lang.pick("Take over", "Prendre le contrôle", "Tomar el control")
            };
            let room = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(room, ui.min_rect().height()),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_8;
                    let done_label = actions;
                    if Btn::new(done_label)
                        .variant(if taking_over {
                            Variant::Default
                        } else {
                            Variant::Outline
                        })
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    {
                        if taking_over {
                            done = true;
                        } else {
                            take_over = true;
                        }
                    }
                    if Btn::new(lang.pick("Expand", "Agrandir", "Ampliar"))
                        .variant(Variant::Ghost)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    {
                        open_larger = true;
                    }
                },
            );
        });
        ui.add_space(SPACE_8);

        // The card around the address and the page keeps a constant outer
        // border width so Take over never shifts layout.
        let width = ui
            .available_width()
            .min(if large { 960.0 } else { f32::INFINITY });
        ui.set_max_width(width);
        let dark = ui.visuals().dark_mode;
        let card = Frame::new()
            .fill(palette.surface)
            .stroke(Stroke::new(HAIRLINE, palette.border))
            .corner_radius(card_radius())
            .inner_margin(margin(SPACE_8))
            .shadow(surface_shadow(dark))
            .show(ui, |ui| {
                ui.set_width(width - 2.0 * SPACE_8);
                // The page's address above the page.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_4;
                    let (lock_rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    paint_lock_icon(ui.painter(), lock_rect, palette.muted_foreground);
                    let address = if pane.address.is_empty() {
                        "about:blank"
                    } else {
                        pane.address.as_str()
                    };
                    ui.add(
                        Label::new(
                            RichText::new(address)
                                .size(SUPPORTING_SIZE)
                                .color(palette.muted_foreground),
                        )
                        .truncate(),
                    );
                });
                ui.add_space(SPACE_4);

                // The viewport: the newest frame, or a placeholder until one
                // arrives.
                let ratio = pane.frame.as_ref().map_or(0.625, |frame| {
                    if frame.viewport_width > 0.0 {
                        (frame.viewport_height / frame.viewport_width) as f32
                    } else {
                        0.625
                    }
                });
                let image_size = vec2(
                    ui.available_width(),
                    (ui.available_width() * ratio).max(120.0),
                );
                let (rect, response) = ui.allocate_exact_size(image_size, Sense::click_and_drag());
                let address = if pane.address.is_empty() {
                    "about:blank".to_owned()
                } else {
                    pane.address.clone()
                };
                let name = app_core::format_in!(
                    lang,
                    "{}'s browser, {}",
                    "Navigateur de {0}, {1}",
                    "Navegador de {0}, {1}",
                    pane.orb_name,
                    address
                );
                response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, control_sm_radius(), palette.muted);
                if let Some((texture, _)) = frame_texture(ui, pane) {
                    egui::Image::new(&texture)
                        .corner_radius(control_sm_radius())
                        .paint_at(ui, rect);
                }

                if response.clicked() && taking_over {
                    response.request_focus();
                }
                if response.clicked() && !taking_over && pane.wait_title().is_none() {
                    take_over = true;
                }
                if taking_over {
                    forward_input(ui, app, pane, &response, rect);
                    if response.has_focus() {
                        painter.rect_stroke(
                            rect,
                            control_sm_radius(),
                            Stroke::new(HAIRLINE, palette.ring),
                            StrokeKind::Inside,
                        );
                        crate::common::focus_ring(&painter, rect, control_sm_radius(), &palette);
                    }
                }

                // The Orb's cursor and its name in the Orb's color.
                if let Some((x, y)) = pane.cursor
                    && let Some(frame) = &pane.frame
                    && frame.viewport_width > 0.0
                    && frame.viewport_height > 0.0
                {
                    let at = pos2(
                        rect.left() + (x / frame.viewport_width) as f32 * rect.width(),
                        rect.top() + (y / frame.viewport_height) as f32 * rect.height(),
                    );
                    paint_cursor(ui, rect, at, &pane.orb_name, &pane.orb_avatar, orb_color);
                }

                // The sign-in or payment wait lies over the page.
                if let (Some(title), Some(action)) = (pane.wait_title(), pane.wait_action()) {
                    let dim = Color32::from_rgba_unmultiplied(
                        palette.surface.r(),
                        palette.surface.g(),
                        palette.surface.b(),
                        235,
                    );
                    painter.rect_filled(rect, control_sm_radius(), dim);
                    let center = rect.center();
                    let mut child = ui.new_child(
                        UiBuilder::new()
                            .max_rect(rect)
                            .layout(egui::Layout::top_down(egui::Align::Center)),
                    );
                    child.add_space((rect.height() / 2.0 - 36.0).max(0.0));
                    child.label(
                        RichText::new(lang.action(&title))
                            .font(font(ui.ctx(), BODY_SIZE, Weight::Medium))
                            .color(palette.foreground),
                    );
                    child.add_space(SPACE_8);
                    let _ = center;
                    if Btn::new(&lang.action(action))
                        .variant(Variant::Default)
                        .size(Size::Sm)
                        .show(&mut child)
                        .clicked()
                    {
                        take_over = true;
                    }
                }
            });
        if taking_over {
            ui.painter().rect_stroke(
                card.response.rect,
                card_radius(),
                Stroke::new(2.0, orb_color),
                StrokeKind::Inside,
            );
        }
    });

    if take_over {
        let _ = app.browser_take_over(&pane.run);
        ui.ctx().request_repaint();
    }
    if done {
        app.browser_done(&pane.run);
        ui.ctx().request_repaint();
    }
    if open_larger {
        app.open_browser_pane_larger(&pane.run);
    }
}

/// Paint a crisp padlock outline matching Noura's icon stroke weight.
fn paint_lock_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.25, color);
    let body = Rect::from_min_max(
        pos2(
            rect.left() + rect.width() * 0.16,
            rect.top() + rect.height() * 0.44,
        ),
        pos2(
            rect.right() - rect.width() * 0.16,
            rect.bottom() - rect.height() * 0.08,
        ),
    );
    painter.rect_stroke(
        body,
        egui::CornerRadius::same(2),
        stroke,
        StrokeKind::Middle,
    );
    let shackle_r = rect.width() * 0.21;
    let shackle_center = pos2(rect.center().x, body.top());
    let steps = 12;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let angle = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / steps as f32);
            pos2(
                shackle_center.x + shackle_r * angle.cos(),
                shackle_center.y + shackle_r * angle.sin(),
            )
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
    painter.circle_filled(body.center(), 1.0, color);
}

/// Draws the Orb's cursor as an arrow in its color, with its name beside
/// it in a pill of the same color clamped inside `bounds`.
fn paint_cursor(
    ui: &mut Ui,
    bounds: Rect,
    at: Pos2,
    name: &str,
    avatar: &PluginAvatar,
    color: Color32,
) {
    let _ = avatar;
    let painter = ui.painter_at(bounds);
    let ink = crate::theme::contrast_ink(color);
    let tip = pos2(
        at.x.clamp(bounds.left(), bounds.right()),
        at.y.clamp(bounds.top(), bounds.bottom()),
    );
    let points = vec![
        tip,
        tip + vec2(9.0, 6.0),
        tip + vec2(5.0, 6.5),
        tip + vec2(7.0, 11.0),
        tip + vec2(4.5, 12.0),
        tip + vec2(2.5, 7.5),
        tip,
    ];
    painter.add(egui::Shape::convex_polygon(
        points,
        color,
        Stroke::new(1.0, ink),
    ));
    let galley = painter.layout_no_wrap(
        name.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
        ink,
    );
    let pad = vec2(6.0, 2.0);
    let badge_size = galley.size() + pad * 2.0;
    let raw_pos = tip + vec2(12.0, 10.0);
    let clamped_x = raw_pos.x.clamp(
        bounds.left() + 4.0,
        (bounds.right() - badge_size.x - 4.0).max(bounds.left() + 4.0),
    );
    let clamped_y = raw_pos.y.clamp(
        bounds.top() + 4.0,
        (bounds.bottom() - badge_size.y - 4.0).max(bounds.top() + 4.0),
    );
    let text_pos = pos2(clamped_x, clamped_y);
    let badge_rect = Rect::from_min_size(text_pos, badge_size);
    painter.rect(badge_rect, pill(), color, Stroke::NONE, StrokeKind::Inside);
    painter.galley(text_pos + pad, galley, ink);
    // The cursor's name is in the accessibility tree, so a screen reader
    // and the tests know whose cursor it is.
    let mut child = ui.new_child(UiBuilder::new().max_rect(badge_rect).layout(
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    ));
    child.add(Label::new(
        RichText::new(name)
            .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium))
            .color(Color32::TRANSPARENT),
    ));
}

/// Forwards pointer, wheel, key and text events from the pane to the
/// browser while you have control (ticket 26's live view input).
fn forward_input(
    ui: &Ui,
    app: &mut App,
    pane: &BrowserPane,
    response: &egui::Response,
    rect: Rect,
) {
    let Some(frame) = &pane.frame else {
        return;
    };
    if frame.viewport_width <= 0.0 || frame.viewport_height <= 0.0 {
        return;
    }
    let to_css = |pos: Pos2| {
        (
            ((pos.x - rect.left()) / rect.width()) as f64 * frame.viewport_width,
            ((pos.y - rect.top()) / rect.height()) as f64 * frame.viewport_height,
        )
    };
    let mut inputs = Vec::new();
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let (x, y) = to_css(pos);
        inputs.push(PaneInput::Mouse {
            kind: PaneMouse::Pressed,
            x,
            y,
            button: PaneButton::Left,
            clicks: 1,
            modifiers: 0,
        });
        inputs.push(PaneInput::Mouse {
            kind: PaneMouse::Released,
            x,
            y,
            button: PaneButton::Left,
            clicks: 1,
            modifiers: 0,
        });
    }
    if response.hovered() {
        let (scroll, pos) =
            ui.input(|input| (input.smooth_scroll_delta, input.pointer.hover_pos()));
        if let Some(pos) = pos
            && (scroll.x != 0.0 || scroll.y != 0.0)
        {
            let (x, y) = to_css(pos);
            inputs.push(PaneInput::Wheel {
                x,
                y,
                delta_x: scroll.x as f64,
                delta_y: scroll.y as f64,
                modifiers: 0,
            });
        }
    }
    if response.has_focus() {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed,
                    modifiers,
                    ..
                } => {
                    let (dom_key, code, key_code) = key_names(key, physical_key);
                    inputs.push(PaneInput::Key {
                        kind: if pressed { PaneKey::Down } else { PaneKey::Up },
                        key: dom_key,
                        code,
                        text: None,
                        key_code,
                        modifiers: modifier_bits(modifiers),
                    });
                }
                egui::Event::Text(text) if !text.is_empty() => {
                    inputs.push(PaneInput::Text(text));
                }
                _ => {}
            }
        }
    }
    for input in &inputs {
        let _ = app.browser_input(&pane.run, input);
    }
    if !inputs.is_empty() {
        ui.ctx().request_repaint();
    }
}

fn modifier_bits(modifiers: egui::Modifiers) -> u8 {
    let mut bits = 0u8;
    if modifiers.alt {
        bits |= 1;
    }
    if modifiers.ctrl {
        bits |= 2;
    }
    if modifiers.command || modifiers.mac_cmd {
        bits |= 4;
    }
    if modifiers.shift {
        bits |= 8;
    }
    bits
}

/// The DOM key, code and Windows virtual key code of an egui key.
fn key_names(key: egui::Key, physical: Option<egui::Key>) -> (String, String, u32) {
    use egui::Key;
    let named =
        |key: &str, code: &str, code_number: u32| (key.to_owned(), code.to_owned(), code_number);
    match key {
        Key::Enter => named("Enter", "Enter", 13),
        Key::Tab => named("Tab", "Tab", 9),
        Key::Escape => named("Escape", "Escape", 27),
        Key::Backspace => named("Backspace", "Backspace", 8),
        Key::Delete => named("Delete", "Delete", 46),
        Key::ArrowUp => named("ArrowUp", "ArrowUp", 38),
        Key::ArrowDown => named("ArrowDown", "ArrowDown", 40),
        Key::ArrowLeft => named("ArrowLeft", "ArrowLeft", 37),
        Key::ArrowRight => named("ArrowRight", "ArrowRight", 39),
        Key::Home => named("Home", "Home", 36),
        Key::End => named("End", "End", 35),
        Key::PageUp => named("PageUp", "PageUp", 33),
        Key::PageDown => named("PageDown", "PageDown", 34),
        Key::Space => named(" ", "Space", 32),
        other => {
            let key = physical.unwrap_or(other);
            let name = key.name();
            let (dom, code) = if name.len() == 1 {
                let ch = name.chars().next().unwrap_or('a');
                if ch.is_ascii_alphabetic() {
                    (
                        ch.to_ascii_lowercase().to_string(),
                        format!("Key{}", ch.to_ascii_uppercase()),
                    )
                } else if ch.is_ascii_digit() {
                    (ch.to_string(), format!("Digit{ch}"))
                } else {
                    (ch.to_string(), String::new())
                }
            } else {
                (name.to_ascii_lowercase(), String::new())
            };
            let code_number = dom
                .chars()
                .next()
                .filter(|ch| ch.is_ascii_alphanumeric())
                .map(|ch| ch.to_ascii_uppercase() as u32)
                .unwrap_or(0);
            named(&dom, &code, code_number)
        }
    }
}
