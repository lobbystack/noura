//! Moving a calendar grid's entries: what a drag in the grid carries, where
//! it would put the entry, and the keys that do the same. Nothing is written
//! before you drop, and the entry moves once its plugin draws it there.

use std::sync::Arc;

use app_core::{
    CalendarMode, EntryMove, GridEntry, Platform, Shift, Span, format_in, i18n::Lang, lay_out,
};
use egui::{
    CornerRadius, CursorIcon, DragAndDrop, Event, Id, Key, Modifiers, PointerButton, Pos2, Rect,
    Response, Stroke, StrokeKind, Ui, UiBuilder, accesskit::Role, pos2, vec2,
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use super::{
    calendar::{Grid, HOUR_HEIGHT},
    drag::{self, Dragged},
    rows::text,
};
use crate::{
    common::NodeBounds,
    dates::DateNames,
    theme::{Palette, SUPPORTING_SIZE},
};

/// The minutes an entry moves by in a week's or a day's hours.
const STEP: i64 = 15;
/// How close to the edge of the hours a drag scrolls them, and how far each
/// frame.
const SCROLL_EDGE: f32 = 24.0;
const SCROLL_STEP: f32 = 8.0;

/// What a drag in a grid does to the entry it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grab {
    Move,
    End,
}

/// The entry a drag carries.
#[derive(Clone)]
pub(super) struct Carried {
    grid: Id,
    /// The view the grid showed as the drag started, and its first day.
    view: (CalendarMode, Option<Date>),
    /// The entry's node ID.
    pub(super) entry: String,
    /// When the grid showed it as the drag started.
    from: Span,
    grab: Grab,
    /// The day, by index in the grid, and in a week's or a day's hours the
    /// minute after midnight where the pointer took it.
    day: usize,
    minute: f32,
    /// Where the pointer is on the entry, for the label that follows it.
    offset: egui::Vec2,
}

/// The entry of the grid `grid_id` that a drag carries.
pub(super) fn carried(ui: &Ui, grid_id: Id) -> Option<Arc<Carried>> {
    drag::carried::<Carried>(ui).filter(|carried| carried.grid == grid_id)
}

/// Which days the grid shows, and how.
fn view(grid: &Grid) -> (CalendarMode, Option<Date>) {
    (grid.mode, grid.days.first().map(|day| day.date))
}

/// Start to carry the entry `entry`, an index in the grid, when `response`,
/// drawn in `rect` on the day `day`, starts a drag. `starts` is the minute it
/// starts at that day and that minute's y, in a week's or a day's hours.
pub(super) fn start(
    response: &Response,
    grid_id: Id,
    grid: &Grid,
    (entry, day): (usize, usize),
    grab: Grab,
    rect: Rect,
    starts: Option<(u32, f32)>,
) {
    if !response.drag_started_by(PointerButton::Primary) {
        return;
    }
    let at = response
        .ctx
        .input(|input| input.pointer.press_origin())
        .unwrap_or(rect.min);
    DragAndDrop::set_payload(
        &response.ctx,
        Carried {
            grid: grid_id,
            view: view(grid),
            entry: grid.ids[entry].to_owned(),
            from: grid.entries[entry].span,
            grab,
            day,
            minute: starts.map_or(0.0, |(minute, y)| {
                minute as f32 + (at.y - y) / HOUR_HEIGHT * 60.0
            }),
            offset: at - rect.min,
        },
    );
}

/// Show where the entry a drag carries over `days` would land, and return
/// it by its index in the grid, with its new time, once you drop it
/// somewhere else than where it is. `days` are the rectangles of the grid's
/// days, and `hours` the top of a week's or a day's hours when `days` are
/// its columns.
///
/// The drag ends without a drop when the grid shows other days, the entry
/// changed or went away under it, or Escape cancels it.
pub(super) fn carry(
    ui: &mut Ui,
    grid_id: Id,
    grid: &Grid,
    days: &[Rect],
    hours: Option<f32>,
) -> Option<(usize, Span)> {
    let carried = carried(ui, grid_id)?;
    if carried.view != view(grid) {
        drag::finish(ui);
        return None;
    }
    let timed = matches!(carried.from, Span::Timed { .. });
    if grid.mode != CalendarMode::Month && timed != hours.is_some() {
        return None;
    }
    let entry = grid.ids.iter().position(|id| *id == carried.entry);
    let Some(entry) =
        entry.filter(|&entry| grid.movable[entry] && grid.entries[entry].span == carried.from)
    else {
        drag::finish(ui);
        return None;
    };
    let clip = ui.clip_rect();
    let pointer = drag::pointer(ui)?;
    let at = clip.clamp(pointer);
    let day = nearest(days, at)?;
    let mut by = Shift {
        days: day as i64 - carried.day as i64,
        minutes: 0,
    };
    if let Some(top) = hours {
        let minute = ((at.y - top) / HOUR_HEIGHT * 60.0).clamp(0.0, 1440.0);
        let steps = ((minute - carried.minute) / STEP as f32).round() as i64;
        by.minutes = steps * STEP;
        if carried.grab == Grab::Move {
            by.minutes = on_its_day(by.minutes, grid, &carried);
        }
    }
    let to = match carried.grab {
        Grab::Move => carried.from.moved(by, &grid.time_zone),
        Grab::End => carried.from.ending(by, &grid.time_zone),
    };
    ui.ctx().set_cursor_icon(match carried.grab {
        Grab::Move => CursorIcon::Grabbing,
        Grab::End => CursorIcon::ResizeVertical,
    });
    if drag::released(ui) {
        drag::finish(ui);
        return (to != carried.from).then_some((entry, to));
    }

    let title = grid.entries[entry].title;
    let lang = crate::common::lang(ui.ctx());
    let label = when(grid.names, to, &grid.time_zone, lang);
    if let Some(top) = hours {
        let entry = GridEntry { title, span: to };
        landing(ui, grid, days, top, entry, carried.grab);
        // Near an edge the hours scroll on, as far as they go.
        let speed = if pointer.y < clip.top() + SCROLL_EDGE {
            SCROLL_STEP
        } else if pointer.y > clip.bottom() - SCROLL_EDGE {
            -SCROLL_STEP
        } else {
            0.0
        };
        if speed != 0.0 {
            ui.scroll_with_delta_animation(vec2(0.0, speed), egui::style::ScrollAnimation::none());
            ui.ctx().request_repaint();
        }
    } else {
        let palette = Palette::of(ui.ctx());
        let covers = |day: Date| match to {
            Span::AllDay { start, end } => start <= day && day < end,
            Span::Timed { start, .. } => local(start, &grid.time_zone).0 == day,
        };
        for (day, rect) in grid.days.iter().zip(days) {
            if covers(day.date) {
                let rect = rect.shrink(1.0);
                let corner = CornerRadius::same(4);
                let painter = ui.painter();
                painter.rect_filled(rect, corner, palette.brand.gamma_multiply(0.08));
                let stroke = Stroke::new(1.5, palette.brand);
                painter.rect_stroke(rect, corner, stroke, StrokeKind::Inside);
            }
        }
        drag::follow_pointer(
            ui,
            &Dragged {
                owner: grid_id,
                item: carried.entry.clone(),
                label: title.to_owned(),
                grab_offset: carried.offset,
            },
        );
    }
    let rect = days[day].intersect(clip);
    let builder = UiBuilder::new()
        .id_salt("drop-time")
        .max_rect(rect)
        .accessibility_role(Role::Status)
        .accessibility_label(label);
    ui.new_child(builder).set_node_bounds(rect);
    None
}

/// `minutes`, but no further than midnight at either end of the day an entry
/// starts on, when the drag took it there.
fn on_its_day(minutes: i64, grid: &Grid, carried: &Carried) -> i64 {
    let Span::Timed { start, .. } = carried.from else {
        return minutes;
    };
    let (day, time) = local(start, &grid.time_zone);
    if grid.days.get(carried.day).map(|shown| shown.date) != Some(day) {
        return minutes;
    }
    let starts = i64::from(time.hour()) * 60 + i64::from(time.minute());
    minutes.clamp(-starts, (24 * 60 - STEP - starts).max(0))
}

/// The index of the one of `days` nearest to `at`.
fn nearest(days: &[Rect], at: Pos2) -> Option<usize> {
    days.iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let far = |rect: &Rect| rect.distance_sq_to_pos(at);
            far(a).total_cmp(&far(b))
        })
        .map(|(index, _)| index)
}

/// Draw `entry` over the hours where a drop would put it, on each day it
/// touches, with its time, or only the one `grab` changes where both don't
/// fit.
fn landing(ui: &Ui, grid: &Grid, days: &[Rect], top: f32, entry: GridEntry, grab: Grab) {
    let palette = Palette::of(ui.ctx());
    let dates: Vec<Date> = grid.days.iter().map(|day| day.date).collect();
    let laid_out = lay_out(&[entry], &dates, &grid.time_zone);
    let Span::Timed { start, end } = entry.span else {
        return;
    };
    let starts = grid.names.time(grid.local(start));
    let ends = grid.names.time(grid.local(end));
    let times = format!("{starts}\u{2013}{ends}");
    for (day, column) in laid_out.iter().zip(days) {
        for segment in &day.timed {
            let y = |minute: u32| top + minute as f32 / 60.0 * HOUR_HEIGHT;
            let rect = Rect::from_min_max(
                pos2(column.left() + 3.0, y(segment.start_minute) + 1.0),
                pos2(column.right() - 5.0, y(segment.end_minute) - 1.0),
            );
            let corner = CornerRadius::same(4);
            let painter = ui.painter();
            let fill = palette.background.lerp_to_gamma(palette.brand, 0.16);
            painter.rect_filled(rect, corner, fill);
            let stroke = Stroke::new(1.5, palette.brand);
            painter.rect_stroke(rect, corner, stroke, StrokeKind::Inside);
            let width = rect.width() - 14.0;
            let title = text(ui, entry.title, width, SUPPORTING_SIZE);
            let line = title.size().y;
            // The time you drop it at matters more than its name, which
            // you know, so a short one shows only that.
            let mut when = text(ui, &times, width, SUPPORTING_SIZE);
            if when.elided {
                let changes = match grab {
                    Grab::Move => &starts,
                    Grab::End => &ends,
                };
                when = text(ui, changes, width, SUPPORTING_SIZE);
            }
            let at = pos2(rect.left() + 7.0, rect.top() + 3.0);
            if rect.height() >= line * 2.0 + 8.0 {
                painter.galley(at, title, palette.foreground);
                painter.galley(at + vec2(0.0, line + 1.0), when, palette.foreground);
            } else {
                painter.galley(at, when, palette.foreground);
            }
        }
    }
}

/// The date and time of `at` in `time_zone`.
fn local(at: Timestamp, time_zone: &TimeZone) -> (Date, jiff::civil::Time) {
    let at = at.to_zoned(time_zone.clone());
    (at.date(), at.time())
}

/// When `span` is, in words: its day or days, and its times.
fn when(names: &DateNames, span: Span, time_zone: &TimeZone, lang: Lang) -> String {
    match span {
        Span::AllDay { start, end } => {
            let last = end.yesterday().unwrap_or(start);
            if last <= start {
                names.day(start)
            } else {
                format!("{} \u{2013} {}", names.day(start), names.day(last))
            }
        }
        Span::Timed { start, end } => {
            let (first, starts) = local(start, time_zone);
            let (last, ends) = local(end, time_zone);
            let (starts, ends) = (names.time(starts), names.time(ends));
            let first_day = names.day(first);
            if first == last {
                format_in!(
                    lang,
                    "{}, {} to {}",
                    "{}, {} à {}",
                    "{}, {} a {}",
                    first_day,
                    starts,
                    ends
                )
            } else {
                format!("{first_day}, {starts} \u{2013} {}, {ends}", names.day(last))
            }
        }
    }
}

/// The change that puts the entry `entry` of the grid `node` from `from` to
/// `to`.
pub(super) fn entry_move(node: &str, grid: &Grid, entry: usize, from: Span, to: Span) -> EntryMove {
    EntryMove {
        node: node.to_owned(),
        entry: grid.ids[entry].to_owned(),
        title: grid.entries[entry].title.to_owned(),
        from,
        to,
    }
}

/// An entry you moved with the keyboard, until the grid draws it there.
#[derive(Debug, Clone)]
pub(super) struct Moving {
    /// The entry's node ID.
    pub(super) entry: String,
    /// Where the last key puts it.
    pub(super) to: Span,
    /// The widget that had the keyboard.
    pub(super) focused: Id,
}

/// Take the keys that move an entry out of this frame's input: Option on
/// macOS, or Ctrl, whose arrows no other key of the app uses, and an arrow.
/// Shift as well moves only its end. Returns where they put `span`, or none
/// when no such key was pressed.
pub(super) fn take_moves(
    ui: &Ui,
    mode: CalendarMode,
    time_zone: &TimeZone,
    platform: Platform,
    span: Span,
) -> Option<Span> {
    let held = |modifiers: &Modifiers| match platform {
        Platform::MacOs => modifiers.alt && !modifiers.ctrl && !modifiers.command,
        Platform::Windows | Platform::Linux | Platform::Ios | Platform::Android => {
            modifiers.ctrl && !modifiers.alt
        }
    };
    let timed = matches!(span, Span::Timed { .. });
    let shift = |key: Key| {
        let days = |days| Some(Shift { days, minutes: 0 });
        let up = |sign: i64| {
            if mode == CalendarMode::Month {
                days(sign * 7)
            } else if timed {
                Some(Shift {
                    days: 0,
                    minutes: sign * STEP,
                })
            } else {
                // An all-day entry has no time to change.
                days(0)
            }
        };
        match key {
            Key::ArrowUp => up(-1),
            Key::ArrowDown => up(1),
            Key::ArrowLeft => days(-1),
            Key::ArrowRight => days(1),
            _ => None,
        }
    };
    let mut to = None;
    ui.input_mut(|input| {
        input.events.retain(|event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let Some(by) = shift(*key).filter(|_| held(modifiers)) else {
                return true;
            };
            let now = to.unwrap_or(span);
            to = Some(if modifiers.shift {
                now.ending(by, time_zone)
            } else {
                now.moved(by, time_zone)
            });
            false
        });
    });
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the arrow `key` with `modifiers` puts an hour from 10:00 on
    /// May 14 on `platform`, and whether the key is left for others.
    fn pressed(
        platform: Platform,
        mode: CalendarMode,
        modifiers: Modifiers,
        key: Key,
    ) -> (Option<Span>, bool) {
        let time_zone = TimeZone::get("America/Toronto").unwrap();
        let from = span("14T10:00", "14T11:00");
        let (mut to, mut left) = (None, false);
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            to = take_moves(ui, mode, &time_zone, platform, from).or(to);
            left |= ui.input(|input| input.key_pressed(key));
        });
        output.textures_delta.clear();
        (to, left)
    }

    fn span(start: &str, end: &str) -> Span {
        let at = |time| format!("2026-05-{time}:00-04:00");
        Span::parse(&at(start), Some(&at(end))).unwrap()
    }

    /// Alt and an arrow go back and forward on Windows and Linux, so Ctrl
    /// moves an entry there.
    #[test]
    fn option_moves_an_entry_on_macos_and_ctrl_elsewhere() {
        let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
        let later = (Some(span("14T10:15", "14T11:15")), false);
        for (platform, held, others) in [
            (Platform::MacOs, Modifiers::ALT, ctrl),
            (Platform::Windows, ctrl, Modifiers::ALT),
            (Platform::Linux, ctrl, Modifiers::ALT),
        ] {
            let press =
                |modifiers| pressed(platform, CalendarMode::Week, modifiers, Key::ArrowDown);
            assert_eq!(press(held), later);
            assert_eq!(
                press(held | Modifiers::SHIFT),
                (Some(span("14T10:00", "14T11:15")), false)
            );
            assert_eq!(press(others), (None, true));
            assert_eq!(press(Modifiers::NONE), (None, true));
        }
    }

    #[test]
    fn in_a_month_the_keys_move_an_entry_by_a_week_and_a_day() {
        let press = |key| pressed(Platform::MacOs, CalendarMode::Month, Modifiers::ALT, key).0;
        assert_eq!(press(Key::ArrowDown), Some(span("21T10:00", "21T11:00")));
        assert_eq!(press(Key::ArrowUp), Some(span("07T10:00", "07T11:00")));
        assert_eq!(press(Key::ArrowRight), Some(span("15T10:00", "15T11:00")));
        assert_eq!(press(Key::ArrowLeft), Some(span("13T10:00", "13T11:00")));
    }
}
