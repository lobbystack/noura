//! Seam 1: events that repeat, on the Calendar page and in the Inbox, with
//! the clock stopped at 11:00 on Wednesday 21 October 2026 in Toronto. One
//! file holds a series, and each of its dates is an entry of its own.

use crate::support;
use app_core::{
    App, EntryMove, Field, InputValue, OpenAs, PluginEvent, PluginPlace, Span, ViewKind, ViewNode,
};
use support::{
    FakeSystem, Fixture,
    calendar::{
        PAGE, Shown, change, choice, chosen, control, day, find, go_to, grid, page, press, select,
        send, show, texts_under, with_calendar,
    },
    plugins::{PluginFolder, wait_until},
    settle,
};

const HOME: &str = "calendar_01jbcdefghjkmnpqrstvwxyz0b";
const ROWING: &str = "Events/Rowing.md";
const ID: &str = "event_01jbcdefghjkmnpqrstvwxyz1b";

/// Wednesdays from 18:00 to 19:00 in Toronto, from today on.
const WEDNESDAYS: &str = "start: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\n\
                          repeat: FREQ=WEEKLY;BYDAY=WE\ntime_zone: America/Toronto\n";

fn event(id: &str, properties: &str, body: &str) -> Vec<u8> {
    format!("---\nid: {id}\ntype: event\ncalendar: {HOME}\n{properties}---\n{body}").into_bytes()
}

fn workspace(files: &[(&str, &[u8])]) -> Fixture {
    let calendar = format!("---\nid: {HOME}\ntype: calendar\ncolor: blue\n---\n");
    let mut all: Vec<(&str, &[u8])> = vec![("Calendars/Home.md", calendar.as_bytes())];
    all.extend_from_slice(files);
    Fixture::new(&all)
}

/// Rowing, whose file also holds `more` properties.
fn rowing(more: &str) -> Fixture {
    let file = event(ID, &format!("{WEDNESDAYS}{more}"), "Bring  water.\n");
    workspace(&[(ROWING, &file)])
}

fn app_on(fixture: &Fixture) -> App {
    let system = FakeSystem::new();
    system.set_clock("2026-10-21T15:00:00Z", "America/Toronto");
    fixture.app_with(system)
}

/// The Calendar plugin on, with its page open.
fn opened(app: &mut App) -> Option<PluginFolder> {
    let folder = with_calendar(app)?;
    app.open_page(PAGE, OpenAs::Preview);
    settle(app);
    Some(folder)
}

/// The dates the grid shows of the series: the day each stands for, its
/// title and its start.
fn dates(app: &App) -> Vec<(String, String, String)> {
    let of = |entry: Shown| {
        let (_, date) = entry.id.split_once('@')?;
        Some((date.to_owned(), entry.title, entry.start))
    };
    grid(app).2.into_iter().filter_map(of).collect()
}

fn date(day: &str, title: &str, start: &str) -> (String, String, String) {
    (day.to_owned(), title.to_owned(), start.to_owned())
}

#[test]
fn every_date_of_a_series_shows_at_its_time_on_the_clock() {
    let fixture = rowing(
        "repeat_except:\n- 2026-10-28\nrepeat_changes:\n- date: 2026-11-04\n  \
         start: 2026-11-05T12:00:00-05:00\n  end: 2026-11-05T13:00:00-05:00\n  title: Regatta\n",
    );
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    // The month's six weeks end on November 7.
    assert_eq!(
        dates(&app),
        [
            date("2026-10-21", "Rowing", "2026-10-21T22:00:00Z"),
            date("2026-11-04", "Regatta", "2026-11-05T17:00:00Z"),
        ]
    );
    // It keeps 18:00 once daylight saving is over.
    show(&mut app, "week");
    go_to(&mut app, "2026-11-11");
    assert_eq!(
        dates(&app),
        [date("2026-11-11", "Rowing", "2026-11-11T23:00:00Z")]
    );
    show(&mut app, "day");
    go_to(&mut app, "2026-11-12");
    assert!(dates(&app).is_empty());
}

#[test]
fn a_rule_noura_cant_follow_shows_the_files_own_date() {
    let file = event(
        ID,
        "start: 2026-10-21T18:00:00-04:00\nrepeat: FREQ=HOURLY\n",
        "",
    );
    let fixture = workspace(&[(ROWING, &file)]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let entries = grid(&app).2;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, format!("{ID}:start"));
    assert_eq!(fixture.read(ROWING), file);
}

#[test]
fn another_apps_change_to_a_series_shows() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    assert_eq!(dates(&app).len(), 3);
    let ends = WEDNESDAYS.replace("BYDAY=WE", "BYDAY=WE;COUNT=2");
    support::write(&fixture.root, ROWING, &event(ID, &ends, ""));
    wait_until(&mut app, "the series ends", |app| dates(app).len() == 2);
}

#[test]
fn the_inbox_lists_the_dates_of_the_next_seven_days() {
    fn items(node: &ViewNode, found: &mut Vec<(String, Option<String>)>) {
        if let ViewKind::Item { label, detail, .. } = &node.kind {
            found.push((label.clone(), detail.clone()));
        }
        for child in &node.children {
            items(child, found);
        }
    }
    let file = event(
        ID,
        "start: 2026-10-01T18:00:00-04:00\nrepeat: FREQ=WEEKLY;BYDAY=TH,SA\n",
        "",
    );
    let fixture = workspace(&[(ROWING, &file)]);
    let mut app = app_on(&fixture);
    let Some(_folder) = with_calendar(&mut app) else {
        return;
    };
    let listed = |app: &App| {
        let sections = app.inbox(&app.plugin_frame()).sections;
        let section = sections
            .into_iter()
            .find(|section| section.plugin_id == "calendar")?;
        let view = std::sync::Arc::unwrap_or_clone(section.content).ok()?;
        let mut found = Vec::new();
        items(view.root(), &mut found);
        Some(found)
    };
    wait_until(&mut app, "the section draws", |app| listed(app).is_some());
    let line = |when: &str| ("Rowing".to_owned(), Some(when.to_owned()));
    assert_eq!(
        listed(&app),
        Some(vec![line("Tomorrow 6:00 PM"), line("Saturday 6:00 PM")])
    );
}

/// Move the date `day` of Rowing to `start` and `end`, as a drop does.
fn drop_on(app: &mut App, day: &str, start: &str, end: &str) {
    let id = format!("{ID}:start@{day}");
    let entries = grid(app).2;
    let entry = entries.into_iter().find(|entry| entry.id == id);
    let entry = entry.unwrap_or_else(|| panic!("{day} shows"));
    let moved = EntryMove {
        node: "calendar".to_owned(),
        entry: entry.id,
        title: entry.title,
        from: Span::parse(&entry.start, entry.end.as_deref()).unwrap(),
        to: Span::parse(start, Some(end)).unwrap(),
    };
    app.move_plugin_entry(&PluginPlace::Page(PAGE.to_owned()), moved);
    settle(app);
}

/// Thursday October 29 from 17:00 to 18:00 in Toronto, a day later and an
/// hour earlier than October 28 of Rowing.
const THURSDAY: (&str, &str) = ("2026-10-29T21:00:00Z", "2026-10-29T22:00:00Z");

/// The buttons of the question that shows, or none when none does.
fn asks(app: &App) -> Option<Vec<String>> {
    let view = page(app);
    let question = find(view.root(), "question")?;
    let label = |node: &ViewNode| match &node.kind {
        ViewKind::Button { label, .. } => Some(label.clone()),
        _ => None,
    };
    Some(question.children.iter().filter_map(label).collect())
}

fn notice(app: &App) -> Option<String> {
    app.notice().map(|notice| notice.title.clone())
}

fn read(fixture: &Fixture, path: &str) -> String {
    String::from_utf8(fixture.read(path)).unwrap()
}

/// The start of each date the grid shows.
fn starts(app: &App) -> Vec<String> {
    dates(app).into_iter().map(|(_, _, start)| start).collect()
}

const OLD: [&str; 3] = [
    "2026-10-21T22:00:00Z",
    "2026-10-28T22:00:00Z",
    "2026-11-04T23:00:00Z",
];

#[test]
fn a_moved_date_waits_where_you_put_it_until_you_say_which_dates_it_is_for() {
    let fixture = rowing("");
    let before = fixture.read(ROWING);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    assert_eq!(starts(&app), OLD);
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    assert_eq!(asks(&app).unwrap(), ALL);
    assert_eq!(starts(&app), [OLD[0], THURSDAY.0, OLD[2]]);
    assert_eq!(notice(&app), None, "nothing happened yet");
    assert!(!app.can_undo());
    assert_eq!(fixture.read(ROWING), before);

    // Another move, as the next press of a key makes, goes on from there.
    drop_on(
        &mut app,
        "2026-10-28",
        "2026-10-30T21:00:00Z",
        "2026-10-30T22:00:00Z",
    );
    assert_eq!(starts(&app), [OLD[0], "2026-10-30T21:00:00Z", OLD[2]]);
    assert_eq!(asks(&app).unwrap(), ALL);
    // Back where it was, there's nothing to ask.
    drop_on(&mut app, "2026-10-28", OLD[1], "2026-10-28T23:00:00Z");
    assert_eq!(asks(&app), None);

    // Escape or a press outside puts it back.
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    send(&mut app, PluginEvent::Cancelled("question".to_owned()));
    assert_eq!(asks(&app), None);
    assert_eq!(starts(&app), OLD);
    // And so does showing other days.
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    press(&mut app, "next");
    press(&mut app, "previous");
    assert_eq!(asks(&app), None);
    assert_eq!(starts(&app), OLD);
    assert_eq!(fixture.read(ROWING), before);
}

#[test]
fn this_one_moves_that_date_alone_and_undo_puts_it_back() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    press(&mut app, "answer-one");
    assert_eq!(asks(&app), None);
    assert_eq!(starts(&app), [OLD[0], THURSDAY.0, OLD[2]]);
    let file = read(&fixture, ROWING);
    assert!(
        file.contains("start: 2026-10-21T18:00:00-04:00\n"),
        "{file}"
    );
    assert!(file.contains("2026-10-29T17:00:00-04:00"), "{file}");
    assert!(file.ends_with("Bring  water.\n"), "{file}");
    assert_eq!(notice(&app).unwrap(), "Moved \u{201c}Rowing\u{201d}");
    assert!(app.notice_undoes() && app.can_undo());

    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
    let file = read(&fixture, ROWING);
    assert!(file.contains(WEDNESDAYS), "{file}");
    assert!(!file.contains("repeat_changes"), "{file}");
}

#[test]
fn all_moves_every_date_as_far() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    press(&mut app, "answer-all");
    let file = read(&fixture, ROWING);
    assert!(
        file.contains("start: 2026-10-22T17:00:00-04:00\n"),
        "{file}"
    );
    assert!(file.contains("repeat: FREQ=WEEKLY;BYDAY=TH\n"), "{file}");
    assert_eq!(
        starts(&app),
        ["2026-10-22T21:00:00Z", THURSDAY.0, "2026-11-05T22:00:00Z"]
    );
    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
}

#[test]
fn the_following_dates_get_a_file_of_the_same_name_and_one_undo_takes_it_back() {
    const SECOND: &str = "Events/2026-10-29/Rowing.md";
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    press(&mut app, "answer-following");
    let (old, new) = (read(&fixture, ROWING), read(&fixture, SECOND));
    assert!(old.contains("UNTIL=20261028T035959Z"), "{old}");
    assert!(new.contains("start: 2026-10-29T17:00:00-04:00\n"), "{new}");
    assert!(new.contains("repeat: FREQ=WEEKLY;BYDAY=TH\n"), "{new}");
    assert!(new.contains(&format!("calendar: {HOME}\n")), "{new}");
    assert!(new.ends_with("Bring  water.\n"), "{new}");
    assert!(!new.contains(ID), "it's an event of its own");
    let titles: Vec<String> = dates(&app).into_iter().map(|(_, title, _)| title).collect();
    assert_eq!(titles, ["Rowing"; 3]);
    assert_eq!(notice(&app).unwrap(), "Moved \u{201c}Rowing\u{201d}");

    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
    assert!(!fixture.root.join("Events/2026-10-29").exists());
    assert!(!app.can_undo());
}

/// Someone writes in the second file before you undo: both files stay.
#[test]
fn undo_leaves_both_files_when_the_new_one_changed_since() {
    const SECOND: &str = "Events/2026-10-29/Rowing.md";
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    press(&mut app, "answer-following");
    let theirs = read(&fixture, SECOND) + "Ada comes too.\n";
    support::write(&fixture.root, SECOND, theirs.as_bytes());
    let old = read(&fixture, ROWING);
    app.undo();
    settle(&mut app);
    assert_eq!(read(&fixture, SECOND), theirs);
    assert_eq!(read(&fixture, ROWING), old);
    assert_eq!(notice(&app).unwrap(), "Couldn't undo it");
}

#[test]
fn the_first_date_offers_no_following_ones() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(
        &mut app,
        "2026-10-21",
        "2026-10-22T22:00:00Z",
        "2026-10-22T23:00:00Z",
    );
    assert_eq!(asks(&app).unwrap(), ["This one", "All"]);
}

/// A rule Noura has no way to shift moves one date without a question.
#[test]
fn a_date_only_it_can_move_asks_nothing() {
    let file = event(
        ID,
        "start: 2026-10-27T18:00:00-04:00\nend: 2026-10-27T19:00:00-04:00\n\
         time_zone: America/Toronto\nrepeat: FREQ=MONTHLY;BYDAY=MO,TU;BYSETPOS=-1\n",
        "",
    );
    let fixture = workspace(&[(ROWING, &file)]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(
        &mut app,
        "2026-10-27",
        "2026-10-28T22:00:00Z",
        "2026-10-28T23:00:00Z",
    );
    assert_eq!(asks(&app), None);
    assert!(read(&fixture, ROWING).contains("repeat_changes:"));
    assert_eq!(notice(&app).unwrap(), "Moved \u{201c}Rowing\u{201d}");
    assert!(app.can_undo());
}

/// Another app changes the file while the question shows. Whatever you
/// answer, its change stays and yours doesn't go in.
#[test]
fn an_answer_never_goes_over_what_another_app_wrote_meanwhile() {
    for answer in ["answer-one", "answer-following", "answer-all"] {
        let fixture = rowing("");
        let mut app = app_on(&fixture);
        let Some(_folder) = opened(&mut app) else {
            return;
        };
        drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
        let theirs = read(&fixture, ROWING).replace("T19:00", "T20:00");
        support::write(&fixture.root, ROWING, theirs.as_bytes());
        press(&mut app, answer);
        assert_eq!(read(&fixture, ROWING), theirs, "{answer}");
        assert!(!fixture.exists("Events/2026-10-29/Rowing.md"), "{answer}");
        assert_eq!(asks(&app), None);
        assert_eq!(starts(&app), OLD, "{answer}");
        assert_eq!(
            texts_under(&app, "details"),
            Some(vec!["The event changed in another app. Try again.".into()]),
            "{answer}"
        );
        assert_eq!(notice(&app), None);
        assert!(!app.can_undo());
    }
}

/// Notes someone writes meanwhile don't stand in the way, and the second
/// file takes them too.
#[test]
fn notes_written_while_it_asks_stay_in_both_files() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    let theirs = read(&fixture, ROWING) + "And a towel.\n";
    support::write(&fixture.root, ROWING, theirs.as_bytes());
    press(&mut app, "answer-following");
    for path in [ROWING, "Events/2026-10-29/Rowing.md"] {
        let file = read(&fixture, path);
        assert!(file.ends_with("Bring  water.\nAnd a towel.\n"), "{file}");
    }
}

#[test]
fn a_question_about_an_event_that_went_away_goes_too() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
    std::fs::remove_file(fixture.root.join(ROWING)).unwrap();
    wait_until(&mut app, "the event leaves", |app| dates(app).is_empty());
    assert_eq!(asks(&app), None);
    press(&mut app, "answer-all");
    assert!(!fixture.exists(ROWING));
}

/// The new file can't be written: nothing changes, and it says so.
#[test]
fn an_answer_that_cant_be_written_changes_nothing() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let before = fixture.read(ROWING);
    for answer in ["answer-one", "answer-following", "answer-all"] {
        drop_on(&mut app, "2026-10-28", THURSDAY.0, THURSDAY.1);
        support::read_only(&fixture.root.join("Events"), true);
        press(&mut app, answer);
        support::read_only(&fixture.root.join("Events"), false);
        assert_eq!(fixture.read(ROWING), before, "{answer}");
        assert_eq!(starts(&app), OLD, "{answer}");
        assert!(!app.can_undo(), "{answer}");
        assert_eq!(notice(&app), None, "{answer}");
    }
}

/// Select the date `day` of Rowing, as a click does.
fn open_date(app: &mut App, day: &str) {
    select(app, &format!("{ID}:start@{day}"));
}

/// The title the details show, or none while they don't.
fn detail_title(app: &App) -> Option<String> {
    let view = page(app);
    let title = find(view.root(), &control(app, "event-title"))?;
    match &title.kind {
        ViewKind::Editable { value, .. } => Some(value.clone()),
        _ => None,
    }
}

fn titled(title: &str) -> InputValue {
    InputValue::Text(title.to_owned())
}

/// The titles of the dates the grid shows.
fn names(app: &App) -> Vec<String> {
    dates(app).into_iter().map(|(_, title, _)| title).collect()
}

fn close(app: &mut App, popover: &str) {
    send(app, PluginEvent::Cancelled(popover.to_owned()));
}

const ALL: [&str; 3] = ["This one", "This and the following", "All"];

#[test]
fn a_dates_details_show_its_own_time_and_a_new_one_asks() {
    let fixture = rowing("");
    let before = fixture.read(ROWING);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-11-04");
    assert_eq!(chosen(&app, "event-start").as_deref(), Some("18:00"));
    // The time it has already asks nothing.
    change(&mut app, "event-start", choice("18:00"));
    assert_eq!(asks(&app), None);
    assert!(detail_title(&app).is_some());

    change(&mut app, "event-start", choice("19:30"));
    assert_eq!(asks(&app).unwrap(), ALL);
    assert_eq!(detail_title(&app), None, "the question takes their place");
    assert_eq!(fixture.read(ROWING), before);
    press(&mut app, "answer-one");
    assert_eq!(starts(&app), [OLD[0], OLD[1], "2026-11-05T00:30:00Z"]);
    // Its details are back, with the new time.
    assert_eq!(chosen(&app, "event-start").as_deref(), Some("19:30"));

    // All moves every date, and the details stay on the one you changed.
    change(&mut app, "event-day", day("2026-11-05"));
    press(&mut app, "answer-all");
    assert_eq!(
        starts(&app),
        [
            "2026-10-22T22:00:00Z",
            "2026-10-29T22:00:00Z",
            "2026-11-06T00:30:00Z"
        ]
    );
    assert_eq!(chosen(&app, "event-start").as_deref(), Some("19:30"));
    app.undo();
    settle(&mut app);
    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
}

#[test]
fn all_day_and_the_length_ask_too_and_the_following_dates_details_show_after() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-end", choice("90"));
    press(&mut app, "answer-following");
    let new = read(&fixture, "Events/2026-10-28/Rowing.md");
    assert!(new.contains("end: 2026-10-28T19:30:00-04:00\n"), "{new}");
    assert_eq!(chosen(&app, "event-end").as_deref(), Some("90"));
    // They show the new series, whose first date this is.
    change(&mut app, "event-all-day", InputValue::Checkbox(true));
    assert_eq!(asks(&app).unwrap(), ["This one", "All"]);
    press(&mut app, "answer-all");
    let new = read(&fixture, "Events/2026-10-28/Rowing.md");
    assert!(new.contains("start: 2026-10-28\n"), "{new}");
    assert!(new.contains("repeat: FREQ=WEEKLY;BYDAY=WE\n"), "{new}");
    assert!(!new.contains("time_zone:"), "{new}");
}

/// The calendar and the notes are the whole series', so they never ask.
#[test]
fn notes_and_the_calendar_ask_nothing() {
    const WORK: &str = "calendar_01jbcdefghjkmnpqrstvwxyz0c";
    let fixture = rowing("");
    let work = format!("---\nid: {WORK}\ntype: calendar\ncolor: green\n---\n");
    support::write(&fixture.root, "Calendars/Work.md", work.as_bytes());
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    let notes = InputValue::Multiline("Bring  water and oars.".to_owned());
    change(&mut app, "event-notes", notes);
    assert_eq!(asks(&app), None);
    change(&mut app, "event-calendar", choice(WORK));
    assert_eq!(asks(&app), None);
    let file = read(&fixture, ROWING);
    assert!(file.contains(&format!("calendar: {WORK}\n")), "{file}");
    assert!(file.contains(WEDNESDAYS), "{file}");
    assert!(
        file.trim_end().ends_with("Bring  water and oars."),
        "{file}"
    );
}

const CHANGED: &str = "Changed \u{201c}Rowing\u{201d}";

/// What you type is in the file before you answer, for that date alone.
#[test]
fn a_typed_title_is_that_dates_until_you_say_more() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Regatta"));
    assert_eq!(names(&app), ["Rowing", "Regatta", "Rowing"]);
    assert!(read(&fixture, ROWING).contains("title: Regatta"));
    assert_eq!(asks(&app).unwrap(), ALL);
    assert!(app.can_undo());
    assert_eq!(notice(&app), None, "it still asks");
    // Closing the question changes nothing more.
    let file = fixture.read(ROWING);
    close(&mut app, "question");
    assert_eq!(asks(&app), None);
    assert_eq!(notice(&app).unwrap(), CHANGED);
    assert!(app.notice_undoes());
    assert_eq!(fixture.read(ROWING), file);
    // Its details show that title, and the others theirs.
    open_date(&mut app, "2026-10-28");
    assert_eq!(detail_title(&app).unwrap(), "Regatta");
    open_date(&mut app, "2026-11-04");
    assert_eq!(detail_title(&app).unwrap(), "Rowing");

    app.undo();
    settle(&mut app);
    assert_eq!(names(&app), ["Rowing"; 3]);
    assert!(!read(&fixture, ROWING).contains("repeat_changes"));
}

/// The click that leaves the title can also close the details, or open
/// another date's: the title is safe either way.
#[test]
fn a_title_left_with_a_click_elsewhere_stays_too() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Regatta"));
    close(&mut app, "details");
    assert_eq!(asks(&app).unwrap(), ALL);
    assert_eq!(notice(&app), None, "it still asks");
    press(&mut app, "answer-one");
    assert_eq!(notice(&app).unwrap(), CHANGED);
    assert_eq!(detail_title(&app), None, "you closed them");

    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Finals"));
    close(&mut app, "details");
    open_date(&mut app, "2026-11-04");
    assert_eq!(asks(&app), None);
    assert_eq!(detail_title(&app).unwrap(), "Rowing");
    assert_eq!(names(&app), ["Rowing", "Finals", "Rowing"]);

    // A control of its own details brings that change too.
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Relay"));
    change(&mut app, "event-start", choice("20:00"));
    assert_eq!(asks(&app).unwrap(), ALL);
    press(&mut app, "answer-one");
    assert_eq!(names(&app), ["Rowing", "Relay", "Rowing"]);
    assert_eq!(starts(&app)[1], "2026-10-29T00:00:00Z");
}

#[test]
fn a_title_for_all_renames_the_file_and_one_for_the_following_makes_theirs() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Regatta"));
    press(&mut app, "answer-all");
    assert!(!fixture.exists(ROWING));
    let file = read(&fixture, "Events/Regatta.md");
    assert!(file.contains(WEDNESDAYS), "{file}");
    assert!(!file.contains("repeat_changes"), "{file}");
    assert_eq!(names(&app), ["Regatta"; 3]);
    assert_eq!(detail_title(&app).unwrap(), "Regatta");
    // Undo doesn't rename files, so nothing offers it.
    let changed = "Changed \u{201c}Regatta\u{201d}";
    assert_eq!(notice(&app).unwrap(), changed);
    assert!(!app.notice_undoes() && !app.can_undo());
    app.dismiss_notice();

    change(&mut app, "event-title", titled("Finals"));
    assert_eq!(notice(&app), None);
    press(&mut app, "answer-following");
    assert_eq!(notice(&app).unwrap(), changed);
    // The name is free, so the new file is right beside the old one.
    let new = read(&fixture, "Events/Finals.md");
    assert!(new.contains("start: 2026-10-28T18:00:00-04:00\n"), "{new}");
    assert!(!new.contains("repeat_changes"), "{new}");
    assert!(read(&fixture, "Events/Regatta.md").contains("UNTIL"));
    let mut shown = names(&app);
    shown.sort();
    assert_eq!(shown, ["Finals", "Finals", "Regatta"]);
    assert_eq!(detail_title(&app).unwrap(), "Finals");
    // One Undo takes back the title you typed and the answer.
    app.undo_notice();
    settle(&mut app);
    assert_eq!(names(&app), ["Regatta"; 3]);
    assert!(!fixture.exists("Events/Finals.md"));
    let file = read(&fixture, "Events/Regatta.md");
    assert!(!file.contains("repeat_changes") && !file.contains("UNTIL"));
    assert!(!app.can_undo());
}

/// A change you make while a title still asks has its own Undo.
#[test]
fn a_change_after_a_title_that_asks_is_undone_on_its_own() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let ask_twice = |app: &mut App| {
        open_date(app, "2026-10-28");
        change(app, "event-title", titled("Regatta"));
        change(app, "event-start", choice("20:00"));
        assert_eq!(asks(app).unwrap(), ALL);
        assert_eq!(notice(app), None);
    };
    ask_twice(&mut app);
    press(&mut app, "answer-one");
    assert_eq!(notice(&app).unwrap(), CHANGED);
    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
    assert_eq!(names(&app), ["Rowing", "Regatta", "Rowing"]);
    app.undo();
    settle(&mut app);
    assert_eq!(names(&app), ["Rowing"; 3]);
    assert!(!app.can_undo());

    // Without an answer, only the title is left to tell of.
    ask_twice(&mut app);
    close(&mut app, "question");
    assert_eq!(notice(&app).unwrap(), CHANGED);
    assert_eq!(starts(&app), OLD);
    app.undo_notice();
    settle(&mut app);
    assert_eq!(names(&app), ["Rowing"; 3]);
}

/// ⌘Z while the question is open takes the title back, and closing it then
/// has nothing to say.
#[test]
fn a_title_undone_while_it_asks_says_nothing_after() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let before = fixture.read(ROWING);
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Regatta"));
    app.undo();
    settle(&mut app);
    assert_eq!(names(&app), ["Rowing"; 3]);
    close(&mut app, "question");
    assert_eq!(notice(&app), None);
    assert!(!app.can_undo());
    let after = read(&fixture, ROWING);
    assert!(after.contains(WEDNESDAYS), "{after}");
    assert!(!after.contains("repeat_changes"), "{after}");
    assert!(after.ends_with("Bring  water.\n"), "{after}");
    let _ = before;
}

/// The series' own name again takes the date's away and asks nothing.
#[test]
fn the_series_name_again_is_no_name_of_its_own() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-title", titled("Regatta"));
    press(&mut app, "answer-one");
    change(&mut app, "event-title", titled("Rowing"));
    assert_eq!(asks(&app), None);
    assert_eq!(names(&app), ["Rowing"; 3]);
    let file = read(&fixture, ROWING);
    assert!(!file.contains("repeat_changes"), "{file}");
}

/// Another app gave the date another title since its details showed it:
/// both are kept, the other one in the file and yours in the notice.
#[test]
fn a_title_never_goes_over_one_another_app_wrote() {
    let own = |title: &str| {
        format!(
            "repeat_changes:\n- date: 2026-10-28\n  start: 2026-10-28T18:00:00-04:00\n  \
             end: 2026-10-28T19:00:00-04:00\n  title: {title}\n"
        )
    };
    let fixture = rowing(&own("Regatta"));
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    let node = control(&app, "event-title");
    let theirs = event(
        ID,
        &format!("{WEDNESDAYS}{}", own("Finals")),
        "Bring  water.\n",
    );
    support::write(&fixture.root, ROWING, &theirs);
    let typed = PluginEvent::Changed(Field {
        node,
        value: titled("Relay"),
    });
    app.send_plugin_text(&PluginPlace::Page(PAGE.to_owned()), &typed, Some("Regatta"));
    settle(&mut app);
    assert_eq!(fixture.read(ROWING), theirs);
    assert_eq!(asks(&app), None);
    assert_eq!(notice(&app).unwrap(), "Your text wasn't saved");
}

#[test]
fn delete_asks_and_undo_brings_the_dates_back() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    press(&mut app, "delete-event");
    assert_eq!(asks(&app).unwrap(), ALL);
    assert_eq!(starts(&app), OLD, "nothing is gone yet");
    close(&mut app, "question");
    assert_eq!(starts(&app), OLD);

    open_date(&mut app, "2026-10-28");
    press(&mut app, "delete-event");
    press(&mut app, "answer-one");
    assert_eq!(starts(&app), [OLD[0], OLD[2]]);
    assert_eq!(detail_title(&app), None);
    assert_eq!(notice(&app).unwrap(), "Deleted \u{201c}Rowing\u{201d}");
    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);

    open_date(&mut app, "2026-10-28");
    press(&mut app, "delete-event");
    press(&mut app, "answer-following");
    assert_eq!(starts(&app), [OLD[0]]);
    assert_eq!(notice(&app).unwrap(), "Deleted \u{201c}Rowing\u{201d}");
    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);

    open_date(&mut app, "2026-10-28");
    press(&mut app, "delete-event");
    press(&mut app, "answer-all");
    assert!(!fixture.exists(ROWING));
    assert!(dates(&app).is_empty());
    app.undo();
    settle(&mut app);
    assert!(fixture.exists(ROWING));
    wait_until(&mut app, "the dates are back", |app| starts(app) == OLD);
}

/// An event that happens once goes without a question, and Undo brings it
/// back just the same.
#[test]
fn deleting_an_event_that_happens_once_can_be_undone() {
    let file = event(ID, "start: 2026-10-28T18:00:00-04:00\n", "Bring  water.\n");
    let fixture = workspace(&[(ROWING, &file)]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    select(&mut app, &format!("{ID}:start"));
    press(&mut app, "delete-event");
    assert_eq!(asks(&app), None);
    assert!(!fixture.exists(ROWING));
    assert!(app.can_undo());
    app.undo();
    settle(&mut app);
    assert_eq!(fixture.read(ROWING), file);
}

/// Another app deletes or moves the event while Delete asks: it says so and
/// changes nothing.
#[test]
fn delete_never_takes_what_changed_meanwhile() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    for answer in ["answer-one", "answer-following", "answer-all"] {
        support::write(&fixture.root, ROWING, &event(ID, WEDNESDAYS, "Water.\n"));
        wait_until(&mut app, "the series is back", |app| starts(app) == OLD);
        open_date(&mut app, "2026-10-28");
        press(&mut app, "delete-event");
        let theirs = read(&fixture, ROWING).replace("T19:00", "T20:00");
        support::write(&fixture.root, ROWING, theirs.as_bytes());
        press(&mut app, answer);
        assert_eq!(read(&fixture, ROWING), theirs, "{answer}");
        assert!(!app.can_undo(), "{answer}");
        close(&mut app, "details");
    }
}

/// The names of the details' controls that say how an event repeats.
fn repeat_controls(app: &App) -> Vec<String> {
    fn under(node: &ViewNode, found: &mut Vec<String>) {
        if node.id.starts_with("event-repeat") {
            found.push(node.id.clone());
        }
        for child in &node.children {
            under(child, found);
        }
    }
    let mut found = Vec::new();
    under(page(app).root(), &mut found);
    found
}

/// The rule in the file at `path`.
fn rule(fixture: &Fixture, path: &str) -> Option<String> {
    let file = read(fixture, path);
    let line = file.lines().find_map(|line| line.strip_prefix("repeat: "));
    line.map(str::to_owned)
}

#[test]
fn an_event_starts_repeating_from_its_details_and_stops_again() {
    let once = "start: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\n";
    let fixture = workspace(&[(ROWING, &event(ID, once, "Bring  water.\n"))]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    select(&mut app, &format!("{ID}:start"));
    assert_eq!(repeat_controls(&app), ["event-repeat"]);
    assert_eq!(chosen(&app, "event-repeat"), None);
    change(&mut app, "event-repeat", choice("week"));
    let file = read(&fixture, ROWING);
    assert!(file.contains(once), "{file}");
    assert!(file.contains("repeat: FREQ=WEEKLY;BYDAY=WE\n"), "{file}");
    // Its time stays the same once the clocks change.
    assert!(file.contains("time_zone: America/Toronto\n"), "{file}");
    assert_eq!(starts(&app), OLD);
    assert_eq!(asks(&app), None, "it had one date");
    assert_eq!(chosen(&app, "event-repeat").as_deref(), Some("week"));

    change(&mut app, "event-repeat", choice("never"));
    assert_eq!(asks(&app), None, "the first date is all of them");
    let file = read(&fixture, ROWING);
    assert!(file.contains(once), "{file}");
    assert!(!file.contains("repeat") && !file.contains("time_zone"));
    assert!(detail_title(&app).is_some());
    assert_eq!(grid(&app).2.len(), 1);
}

#[test]
fn a_new_event_can_repeat_with_its_first_change() {
    let fixture = workspace(&[]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    press(&mut app, "new-event");
    change(&mut app, "event-repeat", choice("custom"));
    let file = read(&fixture, "Events/New event.md");
    assert!(file.contains("repeat: FREQ=WEEKLY;BYDAY=WE\n"), "{file}");
    assert!(file.contains("time_zone: America/Toronto\n"), "{file}");
    // Custom's rows stay open on the event it became.
    assert!(repeat_controls(&app).contains(&"event-repeat-interval".to_owned()));
    change(&mut app, "event-title", titled("Choir"));
    press(&mut app, "answer-all");
    assert_eq!(names(&app), ["Choir"; 3]);
    assert!(repeat_controls(&app).contains(&"event-repeat-interval".to_owned()));
}

#[test]
fn a_new_rule_asks_for_the_following_or_all_and_not_for_one() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let before = fixture.read(ROWING);
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-repeat", choice("day"));
    assert_eq!(asks(&app).unwrap(), ["This and the following", "All"]);
    assert_eq!(fixture.read(ROWING), before);
    press(&mut app, "answer-following");
    const SECOND: &str = "Events/2026-10-28/Rowing.md";
    assert_eq!(rule(&fixture, SECOND).unwrap(), "FREQ=DAILY");
    assert!(rule(&fixture, ROWING).unwrap().contains("UNTIL"));
    assert_eq!(chosen(&app, "event-repeat").as_deref(), Some("day"));
    // From the 21st, then every day from the 28th to November 7.
    assert_eq!(starts(&app).len(), 12);

    app.undo();
    settle(&mut app);
    assert_eq!(starts(&app), OLD);
    assert!(!fixture.exists(SECOND));
}

/// A rule of your own takes several controls. The first asks, the others
/// go on for the same dates.
#[test]
fn the_rows_of_a_rule_ask_once() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-28");
    change(&mut app, "event-repeat", choice("custom"));
    assert_eq!(asks(&app), None, "nothing changed yet");
    // An event isn't done, so nothing counts from then.
    assert!(!repeat_controls(&app).contains(&"event-repeat-from".to_owned()));
    change(&mut app, "event-repeat-day-FR", InputValue::Checkbox(true));
    assert_eq!(asks(&app).unwrap(), ["This and the following", "All"]);
    press(&mut app, "answer-all");
    assert_eq!(rule(&fixture, ROWING).unwrap(), "FREQ=WEEKLY;BYDAY=WE,FR");
    change(&mut app, "event-repeat-interval", choice("2"));
    assert_eq!(asks(&app), None, "you said all");
    // October 28 isn't one of its dates anymore, so the next one shows.
    assert_eq!(
        starts(&app),
        [
            "2026-10-21T22:00:00Z",
            "2026-10-23T22:00:00Z",
            "2026-11-04T23:00:00Z",
            "2026-11-06T23:00:00Z",
        ]
    );
    let view = page(&app);
    assert!(matches!(
        &find(view.root(), "event-day").unwrap().kind,
        ViewKind::DatePicker { value: Some(day), .. } if day == "2026-11-04"
    ));
    assert!(repeat_controls(&app).contains(&"event-repeat-interval".to_owned()));
    change(&mut app, "event-repeat-ends", choice("times"));
    assert_eq!(asks(&app), None);
    assert_eq!(notice(&app).unwrap(), CHANGED);
    assert!(rule(&fixture, ROWING).unwrap().ends_with("COUNT=10"));

    // Other details ask again.
    open_date(&mut app, "2026-10-23");
    change(&mut app, "event-repeat", choice("day"));
    assert!(asks(&app).is_some());
}

/// An end before the event starts would leave a file without a date.
#[test]
fn an_end_before_the_first_date_changes_nothing() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    open_date(&mut app, "2026-10-21");
    change(&mut app, "event-repeat", choice("custom"));
    change(&mut app, "event-repeat-ends", choice("date"));
    let before = fixture.read(ROWING);
    change(&mut app, "event-repeat-until", day("2026-10-01"));
    assert_eq!(asks(&app), None);
    assert_eq!(fixture.read(ROWING), before);
    assert_eq!(detail_title(&app).unwrap(), "Rowing");
}

#[test]
fn a_rule_noura_cant_follow_says_so_and_takes_a_new_one() {
    let odd = "start: 2026-10-21T18:00:00-04:00\nrepeat: FREQ=HOURLY\n";
    let fixture = workspace(&[(ROWING, &event(ID, odd, ""))]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    select(&mut app, &format!("{ID}:start"));
    assert_eq!(
        texts_under(&app, "details").unwrap(),
        ["The repeat rule can't be read. Pick a new one."]
    );
    change(&mut app, "event-repeat", choice("week"));
    assert_eq!(rule(&fixture, ROWING).unwrap(), "FREQ=WEEKLY;BYDAY=WE");
    assert_eq!(texts_under(&app, "details").unwrap(), Vec::<String>::new());
}

/// Another app moves the event while the new rule asks: the rule was for the
/// dates you saw.
#[test]
fn a_rule_never_goes_over_what_another_app_wrote() {
    for answer in ["answer-following", "answer-all"] {
        let fixture = rowing("");
        let mut app = app_on(&fixture);
        let Some(_folder) = opened(&mut app) else {
            return;
        };
        open_date(&mut app, "2026-10-28");
        change(&mut app, "event-repeat", choice("day"));
        let theirs = read(&fixture, ROWING).replace("T18:00", "T17:00");
        support::write(&fixture.root, ROWING, theirs.as_bytes());
        press(&mut app, answer);
        assert_eq!(read(&fixture, ROWING), theirs, "{answer}");
        assert!(!fixture.exists("Events/2026-10-28/Rowing.md"), "{answer}");
        assert!(!app.can_undo(), "{answer}");
    }
}

/// A repeating task shows the dates it comes back on, which stay put, and
/// each opens the one task.
#[test]
fn a_repeating_tasks_dates_to_come_show_and_stay_put() {
    const TASK: &str = "task_01jbcdefghjkmnpqrstvwxyz2b";
    let file = |more: &str| {
        format!(
            "---\nid: {TASK}\ntype: task\nstatus: todo\ndue: 2026-10-22\n\
             repeat: FREQ=WEEKLY;BYDAY=TH\n{more}---\n"
        )
    };
    let fixture = workspace(&[("Tasks/Water.md", file("").as_bytes())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let shown = |app: &App| -> Vec<String> {
        let entries = grid(app).2.into_iter();
        entries.map(|entry| entry.id).collect()
    };
    assert_eq!(
        shown(&app),
        [
            format!("{TASK}:due"),
            format!("{TASK}:due@2026-10-29"),
            format!("{TASK}:due@2026-11-05"),
        ]
    );
    let view = page(&app);
    let movable = |node: &ViewNode| {
        matches!(
            node.kind,
            ViewKind::Entry {
                changeable: true,
                ..
            }
        )
    };
    let entries = &find(view.root(), "calendar").unwrap().children;
    assert!(!entries.iter().any(movable));
    select(&mut app, &format!("{TASK}:due@2026-10-29"));
    let texts = texts_under(&app, "details").unwrap();
    assert!(texts.contains(&"Task due".to_owned()), "{texts:?}");
    assert_eq!(repeat_controls(&app), Vec::<String>::new());

    // Its next date depends on the day it's done, so nobody knows it yet.
    let counted = file("repeat_from: completion\n");
    support::write(&fixture.root, "Tasks/Water.md", counted.as_bytes());
    wait_until(&mut app, "only the date it stands at shows", |app| {
        shown(app) == [format!("{TASK}:due")]
    });
}

#[test]
fn calendar_settings_exposes_a_single_reminders_switch() {
    let fixture = rowing("");
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let section = "plugin-settings:calendar";
    let view = app
        .plugin_frame()
        .settings(section)
        .cloned()
        .expect("Calendar adds a settings page")
        .expect("Calendar settings draws");
    let switch = view
        .root()
        .children
        .iter()
        .find(|node| node.id == "reminders-enabled")
        .expect("Reminders checkbox shows");
    assert!(matches!(
        switch.kind,
        ViewKind::Input {
            value: InputValue::Checkbox(true),
            ..
        }
    ));

    app.send_plugin_event(
        &PluginPlace::Settings(section.to_owned()),
        &PluginEvent::Changed(Field {
            node: "reminders-enabled".to_owned(),
            value: InputValue::Checkbox(false),
        }),
    );
    settle(&mut app);
    let view = app
        .plugin_frame()
        .settings(section)
        .cloned()
        .unwrap()
        .unwrap();
    let switch = view
        .root()
        .children
        .iter()
        .find(|node| node.id == "reminders-enabled")
        .unwrap();
    assert!(matches!(
        switch.kind,
        ViewKind::Input {
            value: InputValue::Checkbox(false),
            ..
        }
    ));
}
