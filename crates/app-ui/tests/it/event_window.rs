//! Where the rows of an event's popover start, in each language and with
//! 12- and 24-hour times: its title, date, times, All day, calendar, notes
//! and Delete share one left edge, sit equally far apart, and the start and
//! the end of an event stay on one line.

use app_core::{LanguageChoice, PluginEvent, PluginPlace, Target};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use crate::support::{
    kit::Ui,
    painted::text_start,
    plugins::{CALENDAR, TASKS},
    scenes::{Draw, Scene, Stage, open_rail_page},
    settle, wait_until,
};

const PAGE: &str = "plugin:calendar:calendar";

/// How far a chip starts what it shows from its own edge, where its hover
/// fill ends, and the room its icon or dot takes before its text.
const CHIP: f32 = 8.0;
const LEAD: f32 = 20.0;

/// The names of the controls in one language.
struct Words {
    title: &'static str,
    date: &'static str,
    starts: &'static str,
    ends: &'static str,
    all_day: &'static str,
    reminder: &'static str,
    repeat: &'static str,
    calendar: &'static str,
    notes: &'static str,
    delete: &'static str,
}

const EN: Words = Words {
    title: "Title",
    date: "Date",
    starts: "Starts",
    ends: "Ends",
    all_day: "All day",
    reminder: "Reminder",
    repeat: "Repeat",
    calendar: "Calendar",
    notes: "Notes",
    delete: "Delete",
};
const FR: Words = Words {
    title: "Titre",
    date: "Date",
    starts: "Début",
    ends: "Fin",
    all_day: "Toute la journée",
    reminder: "Rappel",
    repeat: "Répéter",
    calendar: "Calendrier",
    notes: "Notes",
    delete: "Supprimer",
};
const ES: Words = Words {
    title: "Título",
    date: "Fecha",
    starts: "Inicio",
    ends: "Fin",
    all_day: "Todo el día",
    reminder: "Recordatorio",
    repeat: "Repetir",
    calendar: "Calendario",
    notes: "Notas",
    delete: "Eliminar",
};

/// The locales of the computer, with 12-hour times in every other one.
const LOCALES: [(&str, &Words); 6] = [
    ("en-US", &EN),
    ("en-GB", &EN),
    ("es-MX", &ES),
    ("es-ES", &ES),
    ("fr-CA", &FR),
    ("fr-FR", &FR),
];

const SOON: &str = "event_01jbcdefghjkmnpqrstvwxyz1a";
const FAR: &str = "event_01jbcdefghjkmnpqrstvwxyz1b";
const TRIP: &str = "event_01jbcdefghjkmnpqrstvwxyz1c";
const PARTY: &str = "event_01jbcdefghjkmnpqrstvwxyz1e";
const WEEKLY: &str = "event_01jbcdefghjkmnpqrstvwxyz1d";
const TASK: &str = "task_01jbcdefghjkmnpqrstvwxyz0a";

/// The Calendar page on Monday 28 December 2026 in `locale`, with an event
/// on Wednesday, one past midnight, one in January, one of several days, one that repeats and a
/// task.
fn calendar(locale: &str) -> Option<Scene> {
    let stage = Stage::workspace("Garden").now("2026-12-28T15:00:00Z");
    let event = |id: &str, rest: &str| {
        format!(
            "---\nid: {id}\ntype: event\ncalendar: calendar_01jbcdefghjkmnpqrstvwxyz0c\n{rest}---\nBring the card.\n"
        )
    };
    stage
        .write(
            "Calendars/Work.md",
            "---\nid: calendar_01jbcdefghjkmnpqrstvwxyz0c\ntype: calendar\ncolor: green\n---\n",
        )
        .write(
            "Events/Soon.md",
            &event(
                SOON,
                "start: 2026-12-30T17:30:00Z\nend: 2026-12-30T17:45:00Z\n",
            ),
        )
        .write(
            "Events/Far.md",
            &event(
                FAR,
                "start: 2027-01-08T17:30:00Z\nend: 2027-01-08T18:45:00Z\n",
            ),
        )
        .write(
            "Events/Trip.md",
            &event(TRIP, "start: 2026-12-28\nend: 2027-01-03\n"),
        )
        .write(
            "Events/Party.md",
            &event(
                PARTY,
                "start: 2026-12-31T04:30:00Z\nend: 2026-12-31T05:45:00Z\n",
            ),
        )
        .write(
            "Events/Weekly.md",
            &event(
                WEEKLY,
                "start: 2026-12-29T14:00:00Z\nend: 2026-12-29T15:00:00Z\nrrule: FREQ=WEEKLY\n",
            ),
        )
        .write(
            "tasks/Standup.md",
            &format!(
                "---\nid: {TASK}\ntype: task\nstatus: todo\nstart: 2026-12-28T13:00:00Z\nend: 2026-12-28T13:30:00Z\n---\n"
            ),
        )
        .install(&[TASKS, CALENDAR], true)?;
    let mut scene = stage.draw(Draw::Test);
    open_rail_page(&mut scene.harness, "Calendar", Role::Grid, "Calendar");
    locale.clone_into(&mut scene.system.locale.lock().unwrap());
    let app = scene.harness.state_mut().app_mut();
    // The plugins draw again in the locale.
    app.set_language(LanguageChoice::Fr);
    app.set_language(LanguageChoice::System);
    settle(&mut scene.harness);
    Some(scene)
}

/// Open the popover of the object `id`, named `title`.
fn open(harness: &mut Ui, id: &str, title: &str) {
    harness.state_mut().app_mut().send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Selected(Target {
            node: "calendar".to_owned(),
            item: format!("{id}:start"),
        }),
    );
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, title)
            .is_some()
    });
    settle(harness);
}

/// Check the popover named `title`, and return whether its date and times
/// share a line.
fn lines_up(harness: &Ui, title: &str, words: &Words, case: &str) -> bool {
    let popover = harness.get_by_role_and_label(Role::Dialog, title);
    let rect = |role: Role, name: &str| popover.get_by_role_and_label(role, name).rect();
    let same = |what: &str, found: f32, wanted: f32| {
        assert!(
            (found - wanted).abs() <= 0.6,
            "{case}: {what} starts at {found} and not {wanted}"
        );
    };
    let delete = rect(Role::Button, words.delete);
    let edge = delete.left();
    let title = rect(Role::TextInput, words.title);
    let notes = rect(Role::MultilineTextInput, words.notes);
    same("the title", text_start(harness, title), edge);
    same("the notes", text_start(harness, notes), edge);
    let all_day = rect(Role::CheckBox, words.all_day);
    same("All day", all_day.left(), edge);
    let reminder = rect(Role::Button, words.reminder);
    same("the reminder", reminder.left() + CHIP, edge);
    let repeat = rect(Role::Button, words.repeat);
    let calendar = rect(Role::Button, words.calendar);
    same("the calendar", calendar.left() + CHIP, edge);

    let ends = rect(Role::Button, words.ends);
    let starts = rect(Role::Button, words.starts);
    let date = popover
        .query_by_role_and_label(Role::Button, words.date)
        .map(|date| date.rect());
    let first = date.unwrap_or(starts);
    same("the date", first.left() + CHIP, edge);
    for (what, label) in [
        ("the date's words", first),
        ("All day's words", all_day),
        ("the reminder's words", reminder),
        ("the calendar's name", calendar),
    ] {
        same(what, text_start(harness, label), edge + LEAD);
    }

    let mut rows = vec![title, first];
    let mut together = true;
    if date.is_some() {
        same("the end's line", ends.top(), starts.top());
        assert!(starts.right() <= ends.left(), "{case}: the times overlap");
        together = starts.top() == first.top();
        if !together {
            same("the start", text_start(harness, starts), edge);
            rows.push(starts);
        }
    } else if ends.top() != starts.top() {
        same("the last day", ends.left() + CHIP, edge);
        rows.push(ends);
    }
    let right = popover.rect().right() - (edge - popover.rect().left());
    assert!(
        ends.right() - CHIP <= right + 0.6,
        "{case}: the end at {ends:?} runs past {right}"
    );
    rows.extend([all_day, reminder]);
    if repeat.top() != reminder.top() {
        same("the repeat", repeat.left() + CHIP, edge);
        rows.push(repeat);
    }
    rows.extend([calendar, notes, delete]);
    for pair in rows.windows(2) {
        same(
            "the next row",
            pair[1].top(),
            pair[0].bottom() + app_ui::theme::SPACE_8,
        );
    }
    together
}

#[test]
fn the_rows_of_an_events_window_start_on_one_line_and_its_times_stay_together() {
    for (locale, words) in LOCALES {
        let Some(Scene { mut harness, .. }) = calendar(locale) else {
            return;
        };
        for (id, title) in [
            (SOON, "Soon"),
            (FAR, "Far"),
            (TRIP, "Trip"),
            (WEEKLY, "Weekly"),
            (PARTY, "Party"),
        ] {
            open(&mut harness, id, title);
            let case = format!("{title} in {locale}");
            let together = lines_up(&harness, title, words, &case);
            // Only times past midnight, whose end names its day, may be too
            // long to stay beside the date.
            assert!(together || title == "Party", "{case}: the times wrap");
            if case == "Party in en-US" {
                assert!(!together, "{case}: the times fit");
            }
        }
    }
}

#[test]
fn the_rows_of_a_new_events_window_start_on_one_line() {
    for (locale, words) in LOCALES {
        let Some(Scene { mut harness, .. }) = calendar(locale) else {
            return;
        };
        harness.state_mut().app_mut().send_plugin_event(
            &PluginPlace::Page(PAGE.to_owned()),
            &PluginEvent::Pressed("new-event".to_owned()),
        );
        let title = match &locale[..2] {
            "fr" => "Nouvel événement",
            "es" => "Nuevo evento",
            _ => "New event",
        };
        wait_until(&mut harness, |harness| {
            harness
                .query_by_role_and_label(Role::Dialog, title)
                .is_some()
        });
        settle(&mut harness);
        assert!(lines_up(&harness, title, words, locale), "{locale}");
    }
}

/// The window of a task, which you can only open from there.
#[test]
fn the_rows_of_a_tasks_window_start_on_one_line() {
    let Some(Scene { mut harness, .. }) = calendar("en-US") else {
        return;
    };
    open(&mut harness, TASK, "Standup");
    let popover = harness.get_by_role_and_label(Role::Dialog, "Standup");
    let open = popover.get_by_role_and_label(Role::Button, "Open").rect();
    let title = popover
        .get_by_role_and_label(Role::Heading, "Standup")
        .rect();
    let mut starts = vec![text_start(&harness, title)];
    for line in popover.query_all_by_role(Role::Label) {
        starts.push(text_start(&harness, line.rect()));
    }
    assert!(starts.len() > 3, "its title, what it is and when");
    for start in starts {
        assert!((start - open.left()).abs() <= 0.6, "{start} and {open:?}");
    }
}
