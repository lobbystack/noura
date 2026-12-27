//! Seam 1: events that repeat, on the Calendar page and in the Inbox, with
//! the clock stopped at 11:00 on Wednesday 21 October 2026 in Toronto. One
//! file holds a series, and each of its dates is an entry of its own.

use crate::support;
use app_core::{App, EntryMove, OpenAs, PluginEvent, PluginPlace, Span, ViewKind, ViewNode};
use support::{
    FakeSystem, Fixture,
    calendar::{PAGE, Shown, find, go_to, grid, page, press, send, show, with_calendar},
    plugins::{PluginFolder, wait_until},
    settle,
};

const HOME: &str = "calendar_01jbcdefghjkmnpqrstvwxyz0b";
const ROWING: &str = "Events/Rowing.md";
const ID: &str = "event_01jbcdefghjkmnpqrstvwxyz1b";

/// Wednesdays from 18:00 to 19:00 in Toronto, from today on.
const WEDNESDAYS: &str = "start: 2026-10-21T18:00:00-04:00\nend: 2026-10-21T19:00:00-04:00\n\
                          time_zone: America/Toronto\nrepeat: FREQ=WEEKLY;BYDAY=WE\n";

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
    let all = ["This one", "This and the following", "All"];
    assert_eq!(asks(&app).unwrap(), all);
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
    assert_eq!(asks(&app).unwrap(), all);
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
            support::calendar::texts_under(&app, "details"),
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
