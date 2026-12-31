//! The steps taken between a conversation's messages, each a quiet line
//! that opens on its details. The words of a line change in place as its
//! step goes on, and a line that ends the conversation says what's under
//! way. The line of a step that installed a plugin opens the plugin's
//! page, its caret opens the details, and a second line says what the plugin
//! can do.

use app_core::{ActivityState, OpenAs, ViewKind, ViewNode};
use egui::{Id, Pos2, Rect, Sense, Ui, WidgetInfo, accesskit::Role, pos2, vec2};

use super::{
    blocks,
    motion::{fold, leaving, now, room, smooth, snapped},
    words::{self, Inks, Line},
};
use crate::{
    common::mix,
    icons,
    plugin_view::Kit,
    theme::{
        BODY_SIZE, ICON_XS, Palette, SPACE_4, SPACE_8, SPACE_16, SUPPORTING_SIZE, Weight,
        control_sm_radius, font,
    },
};

/// How tall a step's line is.
const HEIGHT: f32 = 24.0;

/// How long a step takes to open and close, in seconds. You asked for it,
/// so it's quicker than a row that comes on its own.
const OPEN: f32 = 0.22;

/// The words of a line that closes are gone once this much of its room is.
/// What follows has only crossed the space between the two by then.
const WORDS_GO: f32 = 0.7;

/// How strong a step's details show beside the answer.
const DETAILS: f32 = 0.78;

/// The room for the caret after the words.
const CARET: f32 = 20.0;

/// What a step's state reads as.
fn said(state: ActivityState, lang: app_core::i18n::Lang) -> &'static str {
    match state {
        ActivityState::Waiting => lang.pick("Waiting", "En attente", "Esperando"),
        ActivityState::Running => lang.pick("Running", "En cours", "En ejecución"),
        ActivityState::Done => lang.pick("Done", "Terminé", "Listo"),
        ActivityState::Failed => lang.pick("Failed", "Échec", "Error"),
        ActivityState::Denied => lang.pick("Denied", "Refusé", "Denegado"),
        ActivityState::Stopped => lang.pick("Stopped", "Arrêté", "Detenido"),
    }
}

/// Whether `node` is a step that is under way.
pub(super) fn under_way(node: &ViewNode) -> bool {
    matches!(
        node.kind,
        ViewKind::Activity {
            state: ActivityState::Running | ActivityState::Waiting,
            ..
        }
    )
}

fn line_id(id: Id) -> Id {
    id.with("words")
}

/// The step `to` goes on from `from`, which left: its words roll out of
/// the other's.
pub(super) fn hand_over(ui: &Ui, from: Id, to: Id) {
    ui.data_mut(|data| {
        if let Some(line) = data.get_temp::<Line>(line_id(from)) {
            data.insert_temp(line_id(to), line);
        }
    });
}

/// A step taken along the way: a quiet line with what it did and, unless
/// it's done or under way, how it ended. One with children opens on them.
pub(in crate::plugin_view) fn activity(ui: &mut Ui, node: &ViewNode, kit: &mut Kit) {
    let ViewKind::Activity { title, state } = &node.kind else {
        return;
    };
    let palette = Palette::of(ui.ctx());
    let lang = kit.app.lang();
    if *state == ActivityState::Done
        && let Some(routine_title) = kit.app.routine_milestone(&node.id)
    {
        routine_milestone(ui, &routine_title, lang, &palette);
        return;
    }
    let id = kit.id(&node.id);
    let opens = !node.children.is_empty();
    let mut open: bool = opens && ui.data(|data| data.get_temp(id)).unwrap_or(false);
    let said = said(*state, lang);
    // Its words lead to the plugin it installed.
    let page = (*state == ActivityState::Done)
        .then(|| kit.app.plugin_of_step(&node.id))
        .flatten();
    let words_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
    let ending = (!matches!(state, ActivityState::Done | ActivityState::Running)).then(|| {
        let color = if *state == ActivityState::Failed {
            palette.destructive
        } else {
            palette.muted_foreground
        };
        let words = format!(" \u{b7} {said}");
        (words::layout(ui, &words, &words_font, f32::INFINITY), color)
    });
    let ending_width = ending.as_ref().map_or(0.0, |(words, _)| words.size().x);
    let caret_width = if opens { CARET } else { 0.0 };
    let room = (ui.available_width() - ending_width - caret_width).max(24.0);
    let words_width = words::width(ui, title, &words_font, room);
    let sense = if opens || page.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let size = vec2(words_width + ending_width + caret_width, HEIGHT);
    let (_, rect) = ui.allocate_space(size);
    let mut line_rect = rect;
    if page.is_some() {
        line_rect.max.x -= caret_width;
    }
    let mut response = ui.interact(line_rect, id.with("line"), sense);
    let role = match &page {
        Some(_) => Role::Link,
        None if opens => Role::Button,
        None => Role::Label,
    };
    response.widget_info(|| WidgetInfo::labeled(role, true, title.replace('\u{2002}', " ")));
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_description(said);
        if opens && page.is_none() {
            builder.set_expanded(open);
        }
    });
    // The caret beside a line that opens a page.
    let caret_button = (opens && page.is_some()).then(|| {
        let square = Rect::from_min_max(pos2(line_rect.right(), rect.top()), rect.max);
        let response = ui.interact(square, id.with("caret"), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                lang.pick("Details", "Détails", "Detalles"),
            )
        });
        ui.ctx()
            .accesskit_node_builder(response.id, |builder| builder.set_expanded(open));
        response
    });
    let pointed = (opens || page.is_some()) && response.hovered();
    let caret_near = caret_button
        .as_ref()
        .is_some_and(|caret| caret.hovered() || caret.has_focus());
    let near = ui.ctx().animate_bool_responsive(
        id.with("near"),
        pointed || caret_near || open || response.has_focus(),
    );
    if page.is_some() {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let inks = Inks {
        weak: mix(
            palette.muted_foreground,
            palette.foreground,
            if pointed { 0.4 } else { 0.0 },
        ),
        strong: palette.foreground,
    };
    if ui.is_rect_visible(rect) {
        let focused = if response.has_focus() {
            Some(line_rect.expand2(vec2(SPACE_4, 0.0)))
        } else {
            caret_button
                .as_ref()
                .filter(|caret| caret.has_focus())
                .map(|caret| caret.rect)
        };
        if let Some(around) = focused {
            crate::common::focus_ring(ui.painter(), around, control_sm_radius(), &palette);
        }
        let key = line_id(id);
        let mut line: Line = ui
            .data_mut(|data| data.remove_temp(key))
            .unwrap_or_default();
        let inks = if *state == ActivityState::Waiting {
            // What waits for you stands out, and stays still.
            Inks {
                weak: palette.foreground,
                ..inks
            }
        } else {
            inks
        };
        let live = *state == ActivityState::Running;
        let start: Pos2 = rect.left_center();
        let shown = line.show(ui, (title, live), (start, room), &words_font, inks);
        ui.data_mut(|data| data.insert_temp(key, line));
        let mut x = rect.left() + shown;
        if let Some((words, color)) = ending {
            let top = rect.center().y - words.size().y / 2.0;
            ui.painter()
                .galley_with_override_text_color(pos2(x, top), words, color);
            x += ending_width;
        }
        if opens && near > 0.0 {
            let caret = if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            };
            let square = Rect::from_center_size(
                pos2(x + SPACE_4 + ICON_XS / 2.0 + 2.0, rect.center().y),
                vec2(ICON_XS, ICON_XS),
            );
            let color = inks.weak.gamma_multiply(near);
            icons::paint(ui.painter(), caret, square, color, false);
        }
    }
    if let Some(line) = kit.app.line_under_step(&node.id) {
        let text = egui::RichText::new(line)
            .font(font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular))
            .color(palette.muted_foreground);
        // It belongs to the step, so no room parts the two.
        ui.add_space(-ui.spacing().item_spacing.y);
        ui.add(egui::Label::new(text).wrap());
    }
    if let Some(page) = page {
        if response.clicked() {
            kit.app.open_page(&page.page_id, OpenAs::Kept);
        }
        open ^= caret_button.is_some_and(|caret| caret.clicked());
    } else if response.clicked() {
        open = !open;
    }
    if !opens {
        return;
    }
    ui.data_mut(|data| data.insert_temp(id, open));
    let moves = fold(ui, id, open, OPEN, |ui| details(ui, node, id, kit));
    kit.motion.moves |= moves;
}

/// Quiet centered milestone line rendered when an Orb creates a routine:
/// `Created routine  [clock]  <title>`.
fn routine_milestone(
    ui: &mut Ui,
    routine_title: &str,
    lang: app_core::i18n::Lang,
    palette: &Palette,
) {
    let prefix = lang.pick("Created routine", "Routine créée", "Rutina creada");
    let text_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
    let prefix_galley = ui.painter().layout_no_wrap(
        prefix.to_owned(),
        text_font.clone(),
        palette.muted_foreground,
    );
    let title_galley = ui.painter().layout_no_wrap(
        routine_title.to_owned(),
        text_font,
        palette.muted_foreground,
    );
    const CLOCK_SIZE: f32 = 13.0;
    let total_width =
        prefix_galley.size().x + SPACE_8 + CLOCK_SIZE + SPACE_4 + title_galley.size().x;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Label, true, format!("{prefix} {routine_title}"))
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let mut x = (rect.center().x - total_width / 2.0).max(rect.left());
        let cy = rect.center().y;
        let prefix_w = prefix_galley.size().x;
        painter.galley(
            pos2(x, cy - prefix_galley.size().y / 2.0),
            prefix_galley,
            palette.muted_foreground,
        );
        x += prefix_w + SPACE_8;
        let clock_rect =
            Rect::from_center_size(pos2(x + CLOCK_SIZE / 2.0, cy), vec2(CLOCK_SIZE, CLOCK_SIZE));
        icons::paint(
            &painter,
            icons::CLOCK,
            clock_rect,
            palette.muted_foreground,
            false,
        );
        x += CLOCK_SIZE + SPACE_4;
        painter.galley(
            pos2(x, cy - title_galley.size().y / 2.0),
            title_galley,
            palette.muted_foreground,
        );
    }
}

/// What a step holds, set in from its line.
fn details(ui: &mut Ui, node: &ViewNode, id: Id, kit: &mut Kit) {
    let palette = Palette::of(ui.ctx());
    // kit-ok: indented step details with vertical guideline
    let inner = egui::Frame::new()
        .inner_margin(egui::Margin {
            left: SPACE_16 as i8,
            top: SPACE_4 as i8,
            bottom: SPACE_4 as i8,
            right: 0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_8;
            if !node
                .children
                .iter()
                .any(|child| matches!(child.kind, ViewKind::Activity { .. }))
            {
                ui.multiply_opacity(DETAILS);
            }
            blocks(ui, &node.children, id.with("details"), kit);
        });
    let rect = inner.response.rect;
    ui.painter().vline(
        rect.left() + 3.5,
        rect.top() + SPACE_4..=rect.bottom() - SPACE_4,
        egui::Stroke::new(1.0, palette.border),
    );
}

/// The words of a run that ended, as they leave.
#[derive(Clone)]
pub(super) struct Leaving {
    /// The step that left, and the row it came after.
    pub id: String,
    pub after: Option<String>,
    pub since: f64,
    /// How much of the column it took last, with the room above it.
    pub took: f32,
    /// How much of its room the footer of the row before it took over.
    pub handed: f32,
}

impl Leaving {
    /// How much of it is left, from 1 to 0.
    fn share(&self, ui: &Ui) -> f32 {
        let share = leaving(self.since, now(ui));
        if share > 0.01 { share } else { 0.0 }
    }

    /// How much of the column it takes now, in rows `space` apart.
    pub fn takes(&self, ui: &Ui, space: f32) -> f32 {
        let share = self.share(ui);
        if self.handed > 0.0 {
            return snapped(ui, (space + HEIGHT - self.handed).max(0.0) * share);
        }
        let above = match self.after {
            Some(_) => space + room(ui, space, 0.0, share),
            None => 0.0,
        };
        above + snapped(ui, HEIGHT * share)
    }

    /// Draw it closing up. Returns whether it's gone.
    pub fn show(&mut self, ui: &mut Ui, id: Id) -> bool {
        let share = self.share(ui);
        let line = ui.data(|data| data.get_temp::<Line>(line_id(id)));
        let (Some(line), true) = (line, share > 0.0) else {
            return true;
        };
        let palette = Palette::of(ui.ctx());
        let space = ui.spacing().item_spacing.y;
        self.took = self.takes(ui, space);
        let end = ui.cursor().min;
        let top = if self.handed > 0.0 {
            // The words leave from where they were, over the footer's room.
            // Room added here would count, even where the line ends sooner.
            end + vec2(0.0, room(ui, space, 0.0, share) - self.handed)
        } else {
            if self.after.is_some() {
                ui.add_space(room(ui, space, 0.0, share));
            }
            ui.cursor().min
        };
        let words_font = font(ui.ctx(), BODY_SIZE, Weight::Regular);
        let room = ui.available_width();
        let galley = words::layout(ui, line.words(), &words_font, room);
        let strength = 1.0 - smooth((1.0 - share) / WORDS_GO);
        let ink = palette.muted_foreground.gamma_multiply(strength);
        let place = pos2(top.x, top.y + (HEIGHT - galley.size().y) / 2.0);
        ui.painter()
            .galley_with_override_text_color(place, galley, ink);
        let takes = if self.handed > 0.0 {
            Rect::from_min_size(end - vec2(0.0, space), vec2(0.0, self.took))
        } else {
            Rect::from_min_size(top, vec2(0.0, snapped(ui, HEIGHT * share)))
        };
        ui.advance_cursor_after_rect(takes);
        ui.ctx().request_repaint();
        false
    }
}
