//! Moving events on the Calendar page's grid through AccessKit and the
//! pointer: a drag by 15 minutes or by days, the bottom edge that moves an
//! end, the keys that do the same, and what stays as before: a click opens
//! the event, a small movement does nothing and the hours scroll. The fake
//! system keeps Toronto's time zone and US English, and its clock reads
//! 11:00 on Wednesday 21 October 2026.

use std::path::Path;

use crate::support;
use egui::{
    Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Vec2, accesskit::Role, vec2,
};
use egui_kittest::kittest::Queryable;
use support::{
    kit::{Ui, focused, labels},
    press, press_with, read_only,
    scenes::{self, Scene},
    settle, wait_until,
};

const DENTIST: &str = "Dentist, 10:00 AM–11:00 AM";
/// The height of an hour in a week or a day.
const HOUR: f32 = 56.0;

fn file(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("Events/Dentist.md")).unwrap()
}

/// Show the grid by `Week` or `Day`, once it shows `label`.
fn show(harness: &mut Ui, view: &str, label: &str) {
    harness
        .get_by_role_and_label(Role::RadioButton, view)
        .click();
    let next = format!("Next {}", view.to_lowercase());
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, &next)
            .is_some()
    });
    harness.get_by_label(label).scroll_to_me();
    settle(harness);
}

/// Press at `from` and take the pointer to `to` in a few steps, without
/// letting go.
fn drag(harness: &mut Ui, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    for step in 1..=4_u8 {
        harness.hover_at(from + (to - from) * (f32::from(step) / 4.0));
        harness.run();
    }
}

fn drag_by(harness: &mut Ui, label: &str, by: Vec2) -> Pos2 {
    let from = harness
        .query_all_by_label(label)
        .next()
        .expect("the entry shows")
        .rect()
        .center();
    drag(harness, from, from + by);
    from + by
}

fn drop_at(harness: &mut Ui, at: Pos2) {
    harness.drop_at(at);
    settle(harness);
}

/// The time the drag would drop at.
fn landing(harness: &Ui) -> Option<String> {
    labels(harness.query_all_by_role(Role::Status))
        .into_iter()
        .find(|label| label.contains("AM") || label.contains("PM") || label.contains(','))
}

fn shows(harness: &mut Ui, label: &str) {
    wait_until(harness, |harness| {
        harness.query_all_by_label(label).next().is_some()
    });
}

/// How wide the week's days are.
fn day_width(harness: &Ui) -> f32 {
    harness
        .get_by_role_and_label(Role::ColumnHeader, "Friday, October 23, 2026")
        .rect()
        .width()
}

#[test]
fn a_drag_in_a_week_moves_an_event_by_fifteen_minutes_and_to_another_day() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let before = file(&folder);

    // 40 minutes' worth lands on the nearest step, a day later.
    let by = vec2(day_width(harness), HOUR * 40.0 / 60.0);
    let at = drag_by(harness, DENTIST, by);
    assert_eq!(
        landing(harness).as_deref(),
        Some("Fri, Oct 23, 10:45 AM to 11:45 AM")
    );
    assert_eq!(file(&folder), before, "nothing is written before the drop");
    drop_at(harness, at);
    shows(harness, "Dentist, 10:45 AM–11:45 AM");
    assert!(
        file(&folder)
            .contains("start: 2026-10-23T10:45:00-04:00\nend: 2026-10-23T11:45:00-04:00\n"),
        "{}",
        file(&folder)
    );
    harness.get_by_label("Moved \u{201c}Dentist\u{201d}");
    assert_eq!(landing(harness), None, "the notice doesn't repeat the time");

    // Undo in the notice puts it back.
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    settle(harness);
    shows(harness, DENTIST);
    assert!(file(&folder).contains("start: 2026-10-22T14:00:00Z\nend: 2026-10-22T15:00:00Z\n"));
}

#[test]
fn a_click_opens_the_event_and_a_small_movement_or_escape_changes_nothing() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let before = file(&folder);

    // Under half a step, the event stays.
    for minutes in [7.0, -7.0] {
        let at = drag_by(harness, DENTIST, vec2(0.0, HOUR * minutes / 60.0));
        assert_eq!(
            landing(harness).as_deref(),
            Some("Thu, Oct 22, 10:00 AM to 11:00 AM")
        );
        drop_at(harness, at);
        assert_eq!(file(&folder), before);
    }
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Undo")
            .is_none()
    );

    // Escape lets go of it.
    let at = drag_by(harness, DENTIST, vec2(0.0, HOUR));
    assert!(landing(harness).is_some());
    press(harness, Key::Escape);
    assert!(landing(harness).is_none());
    drop_at(harness, at);
    assert_eq!(file(&folder), before);

    // A click opens it, and one on the edge that moves its end does too.
    let rect = harness.get_by_label(DENTIST).rect();
    for at in [rect.center(), rect.center_bottom() - vec2(0.0, 2.0)] {
        harness.hover_at(at);
        harness.run();
        harness.drag_at(at);
        harness.run();
        drop_at(harness, at);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, "Dentist")
                .is_some()
        });
        press(harness, Key::Escape);
        wait_until(harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, "Dentist")
                .is_none()
        });
    }
    assert_eq!(file(&folder), before);
}

/// Going to another view or other days ends the drag, since the days under
/// the pointer are others by then.
#[test]
fn a_drag_ends_when_the_calendar_shows_other_days() {
    for (role, to, next) in [
        (Role::RadioButton, "Month", "Next month"),
        (Role::RadioButton, "Day", "Next day"),
        (Role::Button, "Next week", "Next week"),
    ] {
        let Some(Scene {
            mut harness,
            folder,
            ..
        }) = scenes::build("calendar-page")
        else {
            return;
        };
        let harness = &mut harness;
        show(harness, "Week", DENTIST);
        let before = file(&folder);
        let at = drag_by(harness, DENTIST, vec2(0.0, HOUR));
        assert!(landing(harness).is_some());
        harness.get_by_role_and_label(role, to).click_accesskit();
        wait_until(harness, |harness| {
            let there = harness.query_by_role_and_label(Role::Button, next);
            there.is_some() && landing(harness).is_none()
        });
        settle(harness);
        // Also once the pointer goes on.
        let at = at + vec2(HOUR, 0.0);
        harness.hover_at(at);
        harness.run();
        assert_eq!(landing(harness), None, "{to}");
        drop_at(harness, at);
        assert_eq!(file(&folder), before, "{to}");
        assert!(harness.state().app().notice().is_none(), "{to}");
    }
}

/// Only the button that took the event drops it.
#[test]
fn another_button_during_a_drag_doesnt_drop_the_event() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let before = file(&folder);
    let at = drag_by(harness, DENTIST, vec2(0.0, HOUR));
    for button in [PointerButton::Secondary, PointerButton::Middle] {
        for pressed in [true, false] {
            harness.event(Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
            harness.run();
        }
        settle(harness);
        assert_eq!(file(&folder), before, "{button:?}");
        assert_eq!(
            landing(harness).as_deref(),
            Some("Thu, Oct 22, 11:00 AM to 12:00 PM"),
            "{button:?}"
        );
    }
    let at = at + vec2(0.0, HOUR);
    harness.hover_at(at);
    harness.run();
    drop_at(harness, at);
    shows(harness, "Dentist, 12:00 PM–1:00 PM");
}

#[test]
fn the_bottom_edge_moves_an_events_end_and_never_under_fifteen_minutes() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);

    let edge = harness.get_by_label(DENTIST).rect().center_bottom() - vec2(0.0, 2.0);
    let to = edge + vec2(0.0, HOUR / 2.0);
    drag(harness, edge, to);
    drop_at(harness, to);
    let longer = "Dentist, 10:00 AM–11:30 AM";
    shows(harness, longer);
    // The start keeps the bytes it had.
    assert!(
        file(&folder).contains("start: 2026-10-22T14:00:00Z\nend: 2026-10-22T11:30:00-04:00\n")
    );
    harness.get_by_label("Changed \u{201c}Dentist\u{201d}");

    let edge = harness.get_by_label(longer).rect().center_bottom() - vec2(0.0, 2.0);
    let to = edge - vec2(0.0, 3.0 * HOUR);
    drag(harness, edge, to);
    drop_at(harness, to);
    shows(harness, "Dentist, 10:00 AM–10:15 AM");
}

#[test]
fn a_drag_in_a_month_moves_by_days_and_what_isnt_yours_stays() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    let cell = |harness: &Ui, label: &str| {
        harness
            .get_by_role_and_label(Role::Cell, label)
            .rect()
            .center()
    };
    // A week and a day later, at the same time.
    let from = harness.get_by_label(DENTIST).rect().center();
    let to = cell(harness, "Friday, October 30, 2026");
    drag(harness, from, to);
    drop_at(harness, to);
    wait_until(harness, |harness| {
        harness
            .get_by_role_and_label(Role::Cell, "Friday, October 30, 2026")
            .query_by_label(DENTIST)
            .is_some()
    });
    assert!(file(&folder).contains("start: 2026-10-30T10:00:00-04:00\n"));

    // A task and a project's days, whose files Calendar can't write.
    for label in ["Standup, 9:00 AM–9:30 AM", "Retreat, all day"] {
        let from = harness
            .query_all_by_label(label)
            .next()
            .unwrap()
            .rect()
            .center();
        drag(harness, from, to);
        assert!(landing(harness).is_none(), "{label}");
        drop_at(harness, to);
    }
    let task = std::fs::read_to_string(folder.join("tasks/Standup.md")).unwrap();
    assert!(task.contains("start: 2026-10-21T13:00:00Z\n"));
}

#[test]
fn an_all_day_event_over_several_days_moves_and_shortens_by_days() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    let days = file(&folder)
        .replace("2026-10-22T14:00:00Z", "2026-10-22")
        .replace("2026-10-22T15:00:00Z", "2026-10-24");
    std::fs::write(folder.join("Events/Dentist.md"), days).unwrap();
    let label = "Dentist, all day";
    shows(harness, label);
    show_first(harness, "Week", label);

    // Taken by its second day.
    let from = harness
        .query_all_by_label(label)
        .nth(1)
        .unwrap()
        .rect()
        .center();
    let to = from + vec2(day_width(harness), 0.0);
    drag(harness, from, to);
    drop_at(harness, to);
    wait_until(harness, |_| {
        file(&folder).contains("start: 2026-10-23\nend: 2026-10-25\n")
    });
    shows(harness, label);

    // The keyboard takes a day off its end.
    harness.query_all_by_label(label).next().unwrap().focus();
    settle(harness);
    press_with(harness, moving(Modifiers::SHIFT), Key::ArrowLeft);
    settle(harness);
    let file = file(&folder);
    assert!(
        file.contains("start: 2026-10-23\n") && !file.contains("end:"),
        "{file}"
    );
}

/// As [`show`], for an entry on several days.
fn show_first(harness: &mut Ui, view: &str, label: &str) {
    harness
        .get_by_role_and_label(Role::RadioButton, view)
        .click();
    let next = format!("Next {}", view.to_lowercase());
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, &next)
            .is_some()
            && harness.query_all_by_label(label).count() > 1
    });
}

/// The modifiers that move an event with the arrows here, with `more`.
fn moving(more: Modifiers) -> Modifiers {
    let held = if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    };
    held | more
}

#[test]
fn the_keyboard_moves_an_event_and_its_end_and_stays_on_it() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    harness.get_by_label(DENTIST).focus();
    settle(harness);

    // Faster than the plugin answers.
    for _ in 0..3 {
        harness.key_press_modifiers(moving(Modifiers::NONE), Key::ArrowDown);
    }
    harness.key_press_modifiers(moving(Modifiers::NONE), Key::ArrowRight);
    settle(harness);
    let moved = "Dentist, 10:45 AM–11:45 AM";
    shows(harness, moved);
    assert!(file(&folder).contains("start: 2026-10-23T10:45:00-04:00\n"));
    assert_eq!(focused(harness).as_deref(), Some(moved));

    press_with(harness, moving(Modifiers::SHIFT), Key::ArrowUp);
    settle(harness);
    shows(harness, "Dentist, 10:45 AM–11:30 AM");
    assert_eq!(
        focused(harness).as_deref(),
        Some("Dentist, 10:45 AM–11:30 AM")
    );

    // ⌘Z, or Ctrl+Z, takes back the last one.
    press_with(harness, Modifiers::COMMAND, Key::Z);
    settle(harness);
    shows(harness, moved);
}

#[test]
fn an_event_another_app_changes_or_deletes_while_you_drag_it_stays_as_it_is() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let path = folder.join("Events/Dentist.md");

    // The window hasn't seen the change yet when you let go.
    let at = drag_by(harness, DENTIST, vec2(0.0, HOUR));
    let theirs = file(&folder).replace("T14:00", "T13:00");
    std::fs::write(&path, &theirs).unwrap();
    drop_at(harness, at);
    assert_eq!(file(&folder), theirs);
    harness.get_by_label("Couldn't move \u{201c}Dentist\u{201d}");
    harness.get_by_label("It changed elsewhere.");

    // And here it saw the file go.
    let label = "Dentist, 9:00 AM–11:00 AM";
    shows(harness, label);
    let at = drag_by(harness, label, vec2(0.0, HOUR));
    std::fs::remove_file(&path).unwrap();
    wait_until(harness, |harness| harness.query_by_label(label).is_none());
    assert!(landing(harness).is_none());
    drop_at(harness, at);
    assert!(!path.exists());
}

#[test]
fn an_event_whose_file_cant_be_written_goes_back() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let before = file(&folder);
    read_only(&folder.join("Events"), true);
    let at = drag_by(harness, DENTIST, vec2(0.0, HOUR));
    drop_at(harness, at);
    read_only(&folder.join("Events"), false);
    assert_eq!(file(&folder), before);
    harness.get_by_label("Couldn't move \u{201c}Dentist\u{201d}");
    assert!(harness.query_by_label("It changed elsewhere.").is_none());
    harness.get_by_label(DENTIST);
}

#[test]
fn the_wheel_scrolls_the_hours_with_the_pointer_on_an_event() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    show(harness, "Week", DENTIST);
    let before = harness.get_by_label(DENTIST).rect();
    harness.hover_at(before.center());
    harness.run();
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -40.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    settle(harness);
    let after = harness.get_by_label(DENTIST).rect();
    assert!(after.top() < before.top(), "{before:?} {after:?}");
    assert!(file(&folder).contains("start: 2026-10-22T14:00:00Z\n"));
}
