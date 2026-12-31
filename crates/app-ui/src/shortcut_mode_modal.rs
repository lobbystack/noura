//! The Dictation `Shortcut mode` row and modal dialog: a single-line row
//! showing the active mode with a right chevron, opening four selectable
//! rounded cards with an original animated keycap and Noura brand waveform
//! visualization.

use std::time::Duration;

use app_core::{App, Choice, DICTATION_PLUGIN, InputValue, Platform, i18n::Lang};
use egui::{
    Id, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
    accesskit::Role, pos2, vec2,
};

use crate::{
    common::{self, Btn, NodeBounds, Variant, mix},
    theme::{
        BODY_SIZE, HAIRLINE, Palette, SPACE_8, SPACE_12, SPACE_16, SUPPORTING_SIZE, Weight,
        card_radius, control_sm_radius, font, prefers_reduced_motion, spacing,
    },
};

const MODAL_ID: &str = "dictation-shortcut-mode-modal";
const OPEN_FLAG: &str = "dictation-shortcut-mode-open";
const WAS_OPEN_FLAG: &str = "dictation-shortcut-mode-was-open";
const MAX_MODAL_WIDTH: f32 = 480.0;
const MIN_MODAL_WIDTH: f32 = 300.0;
const VIZ_SIZE: Vec2 = vec2(124.0, 36.0);
const CYCLE_SECONDS: f32 = 3.6;
const WAVE_BARS: usize = 7;
const WAVE_ENVELOPE: [f32; WAVE_BARS] = [0.42, 0.72, 0.94, 1.0, 0.92, 0.70, 0.44];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModeKind {
    HoldOrDoubleTap,
    Hold,
    Tap,
    DoubleTap,
}

impl ModeKind {
    fn from_id(id: &str) -> Self {
        match id {
            "push-to-talk" => Self::Hold,
            "toggle" => Self::Tap,
            "double-tap" => Self::DoubleTap,
            _ => Self::HoldOrDoubleTap,
        }
    }

    fn subtitle(self, lang: Lang) -> &'static str {
        match self {
            Self::HoldOrDoubleTap => lang.pick(
                "Hold to talk, or double-tap to talk hands-free",
                "Maintenez pour parler, ou appuyez deux fois pour le mode mains libres",
                "Mantén para hablar, o toca dos veces para hablar sin manos",
            ),
            Self::Hold => lang.pick(
                "Hold to talk, let go to paste",
                "Maintenez pour parler, relâchez pour coller",
                "Mantén para hablar, suelta para pegar",
            ),
            Self::Tap => lang.pick(
                "Tap to talk hands-free, tap again to paste",
                "Appuyez pour parler mains libres, appuyez encore pour coller",
                "Toca para hablar sin manos, toca de nuevo para pegar",
            ),
            Self::DoubleTap => lang.pick(
                "Double-tap to talk hands-free, tap again to paste",
                "Appuyez deux fois pour parler mains libres, puis une fois pour coller",
                "Toca dos veces para hablar sin manos, toca de nuevo para pegar",
            ),
        }
    }
}

/// The `Shortcut mode` row inside Dictation's settings card and the modal
/// it opens. Returns the newly chosen mode ID when the user clicks a card.
pub(crate) fn row(
    ui: &mut Ui,
    app: &App,
    label: &str,
    value: &InputValue,
    choices: &[Choice],
) -> Option<String> {
    let current_id = match value {
        InputValue::Choice(Some(id)) => id.as_str(),
        _ => "hold-or-double-tap",
    };
    let shown = choices
        .iter()
        .find(|choice| choice.id == current_id)
        .or_else(|| choices.first())
        .map_or(label, |choice| choice.label.as_str());

    let open_id = Id::unique(OPEN_FLAG);
    let was_open_id = Id::unique(WAS_OPEN_FLAG);
    let trigger = common::setting_chevron_row(ui, label, shown);
    if trigger.clicked() {
        ui.data_mut(|data| data.insert_temp(open_id, true));
    }

    let is_open = ui.data(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
    if !is_open {
        ui.data_mut(|data| data.remove::<bool>(was_open_id));
        return None;
    }

    let was_open = ui.data(|data| data.get_temp::<bool>(was_open_id).unwrap_or(false));
    let key_label = shortcut_key_label(app);
    let lang = app.lang();
    let mut picked: Option<String> = None;
    let mut done = false;

    let modal = common::dialog(ui.ctx(), Id::unique(MODAL_ID)).show(ui.ctx(), |ui| {
        let width = MAX_MODAL_WIDTH
            .min(ui.ctx().content_rect().width() - 48.0)
            .max(MIN_MODAL_WIDTH);
        let builder = UiBuilder::new()
            .accessibility_role(Role::Dialog)
            .accessibility_label(label);
        ui.bounded_scope(builder, |ui| {
            ui.set_width(width);
            common::dialog_title(ui, label);
            ui.add_space(SPACE_16);

            let group = UiBuilder::new()
                .accessibility_role(Role::RadioGroup)
                .accessibility_label(label);
            ui.bounded_scope(group, |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_8;
                for (index, choice) in choices.iter().enumerate() {
                    let selected = choice.id == current_id;
                    let response =
                        mode_card(ui, choice, selected, &key_label, lang, index as f32 * 0.45);
                    if !was_open && selected {
                        response.request_focus();
                    }
                    if response.clicked() && !selected {
                        picked = Some(choice.id.clone());
                    }
                }
            });

            let buttons = common::dialog_footer(
                ui,
                vec![Btn::new(lang.pick("Done", "Terminé", "Listo")).variant(Variant::Default)],
            );
            done = buttons[0].clicked();
        });
    });

    crate::escape::keep(ui.ctx(), modal.response.layer_id);

    if done || modal.should_close() || common::clicked_outside(&modal) {
        ui.data_mut(|data| {
            data.remove::<bool>(open_id);
            data.remove::<bool>(was_open_id);
        });
    } else {
        ui.data_mut(|data| data.insert_temp(was_open_id, true));
    }

    picked
}

fn shortcut_key_label(app: &App) -> String {
    let lang = app.lang();
    app.speech_shortcuts()
        .into_iter()
        .find(|shortcut| shortcut.plugin == DICTATION_PLUGIN && shortcut.id == "dictation")
        .map(|shortcut| app.keys_label(&shortcut.keys))
        .unwrap_or_else(|| {
            if app.platform() == Platform::MacOs {
                "\u{2325}".to_owned()
            } else {
                lang.pick("Ctrl+Space", "Ctrl+Espace", "Ctrl+Espacio")
                    .to_owned()
            }
        })
}

fn mode_card(
    ui: &mut Ui,
    choice: &Choice,
    selected: bool,
    key_label: &str,
    lang: Lang,
    phase_offset: f32,
) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let mode = ModeKind::from_id(&choice.id);
    let subtitle = mode.subtitle(lang);
    let width = ui.available_width();
    let text_width = (width - SPACE_16 * 2.0 - VIZ_SIZE.x - SPACE_16).max(80.0);

    let title_galley = ui.painter().layout_no_wrap(
        choice.label.clone(),
        font(ui.ctx(), BODY_SIZE, Weight::Medium),
        palette.foreground,
    );
    let subtitle_galley = ui.painter().layout(
        subtitle.to_owned(),
        font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular),
        palette.muted_foreground,
        text_width,
    );
    let text_gap = spacing(ui.ctx()).gap_tight;
    let text_height = title_galley.size().y + text_gap + subtitle_galley.size().y;
    let height = text_height.max(VIZ_SIZE.y) + SPACE_12 * 2.0;

    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &choice.label));
    ui.ctx().accesskit_node_builder(response.id, |acc| {
        acc.set_description(subtitle);
    });

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let corner = card_radius();
        let fill = if selected {
            palette.brand_soft
        } else if response.is_pointer_button_down_on() {
            mix(palette.control_hover, palette.foreground, 0.04)
        } else if response.hovered() {
            palette.control_hover
        } else {
            palette.surface
        };
        let stroke = if selected {
            Stroke::new(1.5, palette.brand)
        } else {
            Stroke::new(HAIRLINE, palette.border)
        };
        painter.rect(rect, corner, fill, stroke, StrokeKind::Inside);
        if response.has_focus() {
            common::focus_ring(painter, rect, corner, &palette);
        }

        let text_left = rect.left() + SPACE_16;
        let text_top = rect.center().y - text_height * 0.5;
        painter.galley(pos2(text_left, text_top), title_galley, palette.foreground);
        let subtitle_top = text_top + text_height - subtitle_galley.size().y;
        painter.galley(
            pos2(text_left, subtitle_top),
            subtitle_galley,
            palette.muted_foreground,
        );

        let viz_rect = Rect::from_min_size(
            pos2(
                rect.right() - SPACE_16 - VIZ_SIZE.x,
                rect.center().y - VIZ_SIZE.y * 0.5,
            ),
            VIZ_SIZE,
        );
        paint_mode_viz(ui, viz_rect, mode, key_label, &palette, phase_offset);
    }

    response
}

struct VizState {
    press: f32,
    active: f32,
    pulse: f32,
    ripple: Option<(f32, f32)>,
    wave_time: f32,
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn window(t: f32, start: f32, end: f32, fade_in: f32, fade_out: f32) -> f32 {
    smooth((t - start) / fade_in) * (1.0 - smooth((t - end) / fade_out))
}

fn ripple_at(t: f32, at: f32) -> Option<(f32, f32)> {
    let age = t - at;
    if (0.0..0.44).contains(&age) {
        let progress = age / 0.44;
        Some((progress, 1.0 - progress))
    } else {
        None
    }
}

fn viz_state(mode: ModeKind, t: f32, reduced: bool) -> VizState {
    if reduced {
        return match mode {
            ModeKind::HoldOrDoubleTap => VizState {
                press: 0.0,
                active: 0.85,
                pulse: 0.0,
                ripple: Some((0.42, 0.55)),
                wave_time: 0.85,
            },
            ModeKind::Hold => VizState {
                press: 1.0,
                active: 1.0,
                pulse: 0.0,
                ripple: None,
                wave_time: 0.95,
            },
            ModeKind::Tap => VizState {
                press: 0.0,
                active: 0.95,
                pulse: 0.0,
                ripple: Some((0.35, 0.6)),
                wave_time: 1.15,
            },
            ModeKind::DoubleTap => VizState {
                press: 0.0,
                active: 0.95,
                pulse: 0.0,
                ripple: Some((0.55, 0.65)),
                wave_time: 1.35,
            },
        };
    }

    match mode {
        ModeKind::HoldOrDoubleTap => {
            let hold = window(t, 0.14, 1.24, 0.07, 0.09);
            let tap1 = window(t, 1.80, 1.94, 0.04, 0.06);
            let tap2 = window(t, 2.04, 2.18, 0.04, 0.06);
            let tap3 = window(t, 3.06, 3.20, 0.04, 0.06);
            let press = hold.max(tap1).max(tap2).max(tap3);
            let active = hold.max(window(t, 2.10, 3.12, 0.08, 0.09));
            let pulse = window(t, 1.24, 1.48, 0.05, 0.16).max(window(t, 3.16, 3.40, 0.05, 0.16));
            let ripple = ripple_at(t, 1.80)
                .or_else(|| ripple_at(t, 2.04))
                .or_else(|| ripple_at(t, 3.06));
            VizState {
                press,
                active,
                pulse,
                ripple,
                wave_time: t,
            }
        }
        ModeKind::Hold => {
            let press = window(t, 0.35, 2.15, 0.08, 0.10);
            let pulse = window(t, 2.15, 2.45, 0.05, 0.18);
            VizState {
                press,
                active: press,
                pulse,
                ripple: None,
                wave_time: t,
            }
        }
        ModeKind::Tap => {
            let tap1 = window(t, 0.35, 0.51, 0.05, 0.06);
            let tap2 = window(t, 2.28, 2.44, 0.05, 0.06);
            let active = window(t, 0.42, 2.34, 0.08, 0.10);
            let pulse = window(t, 2.34, 2.64, 0.05, 0.18);
            let ripple = ripple_at(t, 0.35).or_else(|| ripple_at(t, 2.28));
            VizState {
                press: tap1.max(tap2),
                active,
                pulse,
                ripple,
                wave_time: t,
            }
        }
        ModeKind::DoubleTap => {
            let tap1 = window(t, 0.30, 0.44, 0.04, 0.06);
            let tap2 = window(t, 0.56, 0.70, 0.04, 0.06);
            let tap3 = window(t, 2.42, 2.56, 0.04, 0.06);
            let active = window(t, 0.62, 2.48, 0.08, 0.10);
            let pulse = window(t, 2.48, 2.78, 0.05, 0.18);
            let ripple = ripple_at(t, 0.30)
                .or_else(|| ripple_at(t, 0.56))
                .or_else(|| ripple_at(t, 2.42));
            VizState {
                press: tap1.max(tap2).max(tap3),
                active,
                pulse,
                ripple,
                wave_time: t,
            }
        }
    }
}

/// Paint Noura's keycap + 7-capsule brand waveform cluster inside `rect`.
fn paint_mode_viz(
    ui: &Ui,
    rect: Rect,
    mode: ModeKind,
    key_label: &str,
    palette: &Palette,
    phase_offset: f32,
) {
    let reduced = prefers_reduced_motion(ui.ctx());
    let t = if reduced {
        0.0
    } else {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        (ui.input(|input| input.time) as f32 + phase_offset) % CYCLE_SECONDS
    };
    let state = viz_state(mode, t, reduced);
    let painter = ui.painter();

    let single_glyph = key_label.chars().count() <= 2;
    let label_size = if single_glyph { 13.0 } else { 10.5 };
    let label_font = font(ui.ctx(), label_size, Weight::Medium);
    let key_ink = mix(palette.foreground, palette.brand, state.press * 0.65);
    let galley = egui::WidgetText::from(RichText::new(key_label).font(label_font)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        52.0,
        egui::TextStyle::Body,
    );
    let key_width = (galley.size().x + 14.0).clamp(30.0, 62.0);
    let key_height = 28.0;
    let base_rect = Rect::from_min_size(
        pos2(rect.left(), rect.center().y - key_height * 0.5 - 1.0),
        vec2(key_width, key_height),
    );
    let key_corner = control_sm_radius();

    if let Some((progress, alpha)) = state.ripple {
        let spread = 2.0 + 6.5 * progress;
        let ring_rect = base_rect.expand(spread);
        let ring_corner = egui::CornerRadius::same(key_corner.nw.saturating_add(spread as u8));
        painter.rect_stroke(
            ring_rect,
            ring_corner,
            Stroke::new(1.2, palette.brand.gamma_multiply(0.55 * alpha)),
            StrokeKind::Outside,
        );
    }

    // Subtle resting keycap lip that flattens as the keycap depresses.
    let lip_height = 2.0 * (1.0 - state.press);
    if lip_height > 0.25 {
        let lip_rect = Rect::from_min_size(
            pos2(base_rect.left(), base_rect.top() + lip_height),
            base_rect.size(),
        );
        painter.rect_filled(
            lip_rect,
            key_corner,
            mix(palette.border, palette.foreground, 0.08),
        );
    }

    let key_rect = base_rect.translate(vec2(0.0, 1.5 * state.press));
    let key_fill = mix(palette.control, palette.brand_soft, state.press);
    let key_edge = mix(
        palette.box_edge.gamma_multiply(0.55),
        palette.brand,
        state.press,
    );
    painter.rect(
        key_rect,
        key_corner,
        key_fill,
        Stroke::new(if state.press > 0.3 { 1.25 } else { HAIRLINE }, key_edge),
        StrokeKind::Inside,
    );
    painter.galley(key_rect.center() - galley.size() * 0.5, galley, key_ink);

    // 7 slender vertical waveform capsules beside the keycap.
    let wave_left = base_rect.right() + 12.0;
    let wave_right = rect.right() - 2.0;
    let bar_width = 3.0;
    let span = (wave_right - wave_left - bar_width).max(0.0);
    let step = if WAVE_BARS > 1 {
        span / (WAVE_BARS - 1) as f32
    } else {
        0.0
    };
    let intensity = state.active.max(state.pulse);
    let bar_color = mix(
        palette.muted_foreground.gamma_multiply(0.35),
        palette.brand,
        intensity,
    );
    for (index, envelope) in WAVE_ENVELOPE.iter().enumerate() {
        let i = index as f32;
        let organic = ((state.wave_time * (5.2 + i * 0.38) + i * 0.92).sin() * 0.5 + 0.5)
            * (0.72 + 0.28 * (state.wave_time * 3.1 + i * 1.4).cos());
        let wave_height = 6.0 + 18.0 * envelope * (0.28 + 0.72 * organic);
        let height = 3.2 + (wave_height - 3.2) * state.active + 5.0 * state.pulse * envelope;
        let cx = wave_left + bar_width * 0.5 + i * step;
        let bar_rect = Rect::from_center_size(pos2(cx, rect.center().y), vec2(bar_width, height));
        painter.rect_filled(bar_rect, bar_width * 0.5, bar_color);
    }
}

/// Remove modal open state when Settings closes so reopening starts clean.
pub(crate) fn clear_state(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.remove::<bool>(Id::unique(OPEN_FLAG));
        data.remove::<bool>(Id::unique(WAS_OPEN_FLAG));
    });
}
