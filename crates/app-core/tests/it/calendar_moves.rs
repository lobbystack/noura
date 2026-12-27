//! Seam 1: moving an entry of the Calendar page, as a drag or the keyboard
//! does. The event's file takes the new time and Undo puts the old one
//! back; one that changed or went away since you saw it stays as it is; and
//! what Calendar can't write, and an event that repeats, can't move.

use crate::support;
use app_core::{App, EntryMove, OpenAs, PluginPlace, Span, ViewKind};
use support::{
    FakeSystem, Fixture,
    calendar::{PAGE, find, grid, page, with_calendar},
    plugins::PluginFolder,
    settle,
};

const HOME: &str = "calendar_01jbcdefghjkmnpqrstvwxyz0b";
const DINNER: &str = "Events/Dinner.md";

fn event(suffix: &str, properties: &str, body: &str) -> Vec<u8> {
    format!(
        "---\nid: event_01jbcdefghjkmnpqrstvwxyz{suffix}\ntype: event\ncalendar: {HOME}\n\
         {properties}---\n{body}"
    )
    .into_bytes()
}

fn workspace(events: &[(&str, &[u8])]) -> Fixture {
    let calendar = format!("---\nid: {HOME}\ntype: calendar\ncolor: blue\n---\n");
    let mut files: Vec<(&str, &[u8])> = vec![("Calendars/Home.md", calendar.as_bytes())];
    files.extend_from_slice(events);
    Fixture::new(&files)
}

/// Dinner tonight, 18:00 to 19:00 in Toronto, with notes.
fn dinner() -> Vec<u8> {
    event(
        "1a",
        "start: 2026-10-21T22:00:00Z\nend: 2026-10-21T23:00:00Z\n",
        "Bring  wine.\n",
    )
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

fn span(start: &str, end: &str) -> Span {
    Span::parse(start, Some(end)).unwrap()
}

/// The move of the entry titled `title` from where the grid shows it.
fn to(app: &App, title: &str, start: &str, end: &str) -> EntryMove {
    let entry = grid(app)
        .2
        .into_iter()
        .find(|entry| entry.title == title)
        .unwrap_or_else(|| panic!("{title} shows"));
    EntryMove {
        node: "calendar".to_owned(),
        entry: entry.id,
        title: title.to_owned(),
        from: Span::parse(&entry.start, entry.end.as_deref()).unwrap(),
        to: span(start, end),
    }
}

fn send(app: &mut App, moved: EntryMove) {
    app.move_plugin_entry(&PluginPlace::Page(PAGE.to_owned()), moved);
    settle(app);
}

fn notice(app: &App) -> Option<(String, String)> {
    app.notice()
        .map(|notice| (notice.title.clone(), notice.message.clone()))
}

fn read(fixture: &Fixture, path: &str) -> String {
    String::from_utf8(fixture.read(path)).unwrap()
}

/// The titles of the entries you can move.
fn movable(app: &App) -> Vec<String> {
    let view = page(app);
    let mut titles: Vec<String> = find(view.root(), "calendar")
        .unwrap()
        .children
        .iter()
        .filter_map(|entry| match &entry.kind {
            ViewKind::Entry {
                title,
                changeable: true,
                ..
            } => Some(title.clone()),
            _ => None,
        })
        .collect();
    titles.sort();
    titles
}

#[test]
fn a_moved_event_takes_its_new_time_and_undo_puts_the_old_one_back() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    assert!(!app.can_undo());

    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:00:00Z",
    );
    send(&mut app, moved);
    let file = read(&fixture, DINNER);
    assert!(
        file.contains("start: 2026-10-22T19:00:00-04:00\nend: 2026-10-22T20:00:00-04:00\n"),
        "{file}"
    );
    assert!(file.ends_with("---\nBring  wine.\n"), "{file}");
    assert_eq!(
        notice(&app),
        Some(("Moved \u{201c}Dinner\u{201d}".into(), String::new()))
    );
    assert!(app.notice_undoes() && app.can_undo());

    // Only its end this time.
    let longer = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:15:00Z",
    );
    send(&mut app, longer);
    assert!(read(&fixture, DINNER).contains("end: 2026-10-22T20:15:00-04:00\n"));
    assert_eq!(notice(&app).unwrap().0, "Changed \u{201c}Dinner\u{201d}");

    app.undo();
    settle(&mut app);
    assert!(read(&fixture, DINNER).contains("end: 2026-10-22T20:00:00-04:00\n"));
    app.undo();
    settle(&mut app);
    let file = read(&fixture, DINNER);
    assert!(
        file.contains("start: 2026-10-21T22:00:00Z\nend: 2026-10-21T23:00:00Z\n"),
        "{file}"
    );
    assert_eq!(notice(&app), None);
    assert!(!app.can_undo());
}

/// An event in a restricted folder you may edit moves like any other, and
/// its file stays in that folder.
#[test]
fn an_event_in_a_restricted_folder_moves_and_stays_in_it() {
    const PRIVATE: &str = "Private/Dinner.md";
    let marker = b"domain: EREREREREREREREREREREQ\n";
    let fixture = workspace(&[("Private/.noura-domain", marker), (PRIVATE, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    assert_eq!(movable(&app), ["Dinner"]);
    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:00:00Z",
    );
    send(&mut app, moved);
    let held = |folder: &str| {
        let folder = std::fs::read_dir(fixture.root.join(folder));
        let names = folder
            .into_iter()
            .flatten()
            .map(|file| file.unwrap().file_name());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    };
    assert!(read(&fixture, PRIVATE).contains("start: 2026-10-22T19:00:00-04:00\n"));
    assert_eq!(held("Private"), [".noura-domain", "Dinner.md"]);
    assert_eq!(fixture.read("Private/.noura-domain"), marker);
    assert!(held("Events").is_empty());

    app.undo();
    settle(&mut app);
    assert!(read(&fixture, PRIVATE).contains("start: 2026-10-21T22:00:00Z\n"));
    assert_eq!(held("Private"), [".noura-domain", "Dinner.md"]);
}

/// A moved event and a file in the trash come back in the order you did
/// them, the last one first.
#[test]
fn undo_goes_back_through_moved_events_and_trashed_files() {
    let fixture = workspace(&[(DINNER, &dinner()), ("Old.md", b"Old.\n")]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:00:00Z",
    );
    send(&mut app, moved);
    app.trash("Old.md");
    settle(&mut app);

    assert!(app.can_undo());
    app.undo();
    settle(&mut app);
    assert!(fixture.exists("Old.md"));
    assert!(read(&fixture, DINNER).contains("start: 2026-10-22T19:00:00-04:00\n"));
    assert!(app.can_undo());
    app.undo();
    settle(&mut app);
    assert!(read(&fixture, DINNER).contains("start: 2026-10-21T22:00:00Z\n"));
    assert!(!app.can_undo());
}

/// Another app may write an end that isn't after the start. The grid shows
/// one day, and the event keeps lasting one wherever it goes.
#[test]
fn a_one_day_event_with_an_end_on_its_start_stays_one_day() {
    for end in ["2026-10-21", "2026-10-19"] {
        let times = format!("start: 2026-10-21\nend: {end}\n");
        let fixture = workspace(&[(DINNER, &event("1a", &times, ""))]);
        let mut app = app_on(&fixture);
        let Some(_folder) = opened(&mut app) else {
            return;
        };
        let moved = to(&app, "Dinner", "2026-10-16", "2026-10-17");
        send(&mut app, moved);
        let file = read(&fixture, DINNER);
        assert!(file.contains("start: 2026-10-16\n"), "{file}");
        assert!(!file.contains("end:"), "{file}");
        app.undo();
        settle(&mut app);
        assert!(read(&fixture, DINNER).contains(&times));
    }
}

#[test]
fn a_drop_on_the_same_time_writes_nothing() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let same = to(
        &app,
        "Dinner",
        "2026-10-21T18:00:00-04:00",
        "2026-10-21T19:00:00-04:00",
    );
    send(&mut app, same);
    assert_eq!(fixture.read(DINNER), dinner());
    assert_eq!(notice(&app), None);
}

#[test]
fn an_event_that_changed_or_went_away_meanwhile_stays_as_it_is() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let late = |app: &App| {
        to(
            app,
            "Dinner",
            "2026-10-22T23:00:00Z",
            "2026-10-23T00:00:00Z",
        )
    };
    let stayed = Some((
        "Couldn't move \u{201c}Dinner\u{201d}".to_owned(),
        "It changed elsewhere.".to_owned(),
    ));

    // Another app moved it after you took hold of it.
    let moved = late(&app);
    let theirs = String::from_utf8(dinner())
        .unwrap()
        .replace("T22:00", "T21:00");
    support::write(&fixture.root, DINNER, theirs.as_bytes());
    send(&mut app, moved);
    assert_eq!(read(&fixture, DINNER), theirs);
    assert_eq!(notice(&app), stayed);
    assert!(!app.can_undo());

    // And then deleted it.
    support::plugins::wait_until(&mut app, "the grid shows their time", |app| {
        grid(app)
            .2
            .iter()
            .any(|entry| entry.start == "2026-10-21T21:00:00Z")
    });
    let moved = late(&app);
    app.dismiss_notice();
    std::fs::remove_file(fixture.root.join(DINNER)).unwrap();
    send(&mut app, moved);
    assert!(!fixture.exists(DINNER));
    assert_eq!(notice(&app), stayed);
}

#[test]
fn undo_leaves_a_time_someone_changed_since() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:00:00Z",
    );
    send(&mut app, moved);
    let theirs = read(&fixture, DINNER).replace("T19:00", "T17:00");
    support::write(&fixture.root, DINNER, theirs.as_bytes());
    app.undo();
    settle(&mut app);
    assert_eq!(read(&fixture, DINNER), theirs);
    assert_eq!(notice(&app).unwrap().0, "Couldn't undo it");
}

#[test]
fn an_event_whose_file_cant_be_written_stays_and_a_notice_says_so() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let folder = fixture.root.join("Events");
    support::read_only(&folder, true);
    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T23:00:00Z",
        "2026-10-23T00:00:00Z",
    );
    send(&mut app, moved);
    support::read_only(&folder, false);
    assert_eq!(fixture.read(DINNER), dinner());
    assert_eq!(
        notice(&app),
        Some(("Couldn't move \u{201c}Dinner\u{201d}".into(), String::new()))
    );
    assert_eq!(grid(&app).2[0].start, "2026-10-21T22:00:00Z");
}

/// A move writes the file as the popover writes a changed time: only the
/// times change, and every other property, one Noura doesn't know included,
/// keeps its value, as the body keeps its bytes.
#[test]
fn a_moved_event_keeps_its_other_properties_and_its_notes() {
    let notes = "# Agenda\n\n* one\n*   two  \n\n\n```\n---\nstart: 1\n```\nno last line break";
    let file = event(
        "1b",
        "location:  {room: \"4\", floor: 2}\ntags: [work, \"été\"]\nx-other-app:\n  \
         - {id: 9007199254740993, ok: yes}\n  - \"007\"\n  - 1.5\n  - ~\n\
         summary: |\n  two\n  lines\nstart: 2026-10-21T22:00:00Z\n\
         end: 2026-10-21T23:00:00Z\ncreated: 2026-10-01T08:00:00Z\n",
        notes,
    );
    let fixture = workspace(&[("Events/Class.md", &file)]);
    let before = parsed("Events/Class.md", &fixture.read("Events/Class.md"));
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    let moved = to(
        &app,
        "Class",
        "2026-10-22T22:00:00Z",
        "2026-10-22T23:00:00Z",
    );
    send(&mut app, moved);

    let bytes = fixture.read("Events/Class.md");
    let after = parsed("Events/Class.md", &bytes);
    let mut expected = before.properties.clone();
    for (key, time) in [
        ("start", "2026-10-22T18:00:00-04:00"),
        ("end", "2026-10-22T19:00:00-04:00"),
    ] {
        expected.insert(key.into(), time.into());
    }
    assert_eq!(after.properties, expected);
    assert_eq!((&after.id, &after.created), (&before.id, &before.created));
    assert!(bytes.ends_with(notes.as_bytes()));
}

fn parsed(path: &str, bytes: &[u8]) -> workspace_format::WorkspaceObject {
    match workspace_format::parse_markdown(path, bytes) {
        workspace_format::ParsedMarkdown::Managed(object) => object,
        other => panic!("{other:?}"),
    }
}

/// An event that repeats stays put and its file keeps every byte, and so do
/// one whose ID two files share, a task and a meeting.
#[test]
fn an_event_that_repeats_and_what_calendar_cant_write_stay_put() {
    let times = "start: 2026-10-21T22:00:00Z\nend: 2026-10-21T23:00:00Z\n";
    let repeats = event(
        "1b",
        &format!("repeat:   FREQ=WEEKLY;BYDAY=WE\n{times}"),
        "",
    );
    let fixture = workspace(&[
        (DINNER, &dinner()),
        ("Events/Rowing.md", &repeats),
        ("Events/One.md", &event("1d", times, "")),
        ("Events/Copy of One.md", &event("1d", times, "")),
        (
            "Tasks/Water.md",
            b"---\nid: task_01jbcdefghjkmnpqrstvwxyz2a\ntype: task\ndue: 2026-10-22\n---\n",
        ),
        (
            "Meetings/Sync/Sync.md",
            b"---\nid: transcription_01jbcdefghjkmnpqrstvwxyz3a\ntype: transcription\n\
              start: 2026-10-23T14:00:00Z\nend: 2026-10-23T14:30:00Z\n---\n",
        ),
    ]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    // Rowing shows three times.
    assert_eq!(grid(&app).2.len(), 8);
    assert_eq!(movable(&app), ["Dinner"]);

    for title in ["Rowing", "Water"] {
        let moved = to(&app, title, "2026-10-22T22:00:00Z", "2026-10-22T23:00:00Z");
        send(&mut app, moved);
    }
    assert_eq!(fixture.read("Events/Rowing.md"), repeats);
    assert!(read(&fixture, "Tasks/Water.md").contains("due: 2026-10-22\n"));
}

/// The keyboard can take an event past the period the grid shows, which
/// follows it.
#[test]
fn the_grid_follows_an_event_that_leaves_its_period() {
    let fixture = workspace(&[(DINNER, &dinner())]);
    let mut app = app_on(&fixture);
    let Some(_folder) = opened(&mut app) else {
        return;
    };
    support::calendar::show(&mut app, "day");
    let moved = to(
        &app,
        "Dinner",
        "2026-10-22T22:00:00Z",
        "2026-10-22T23:00:00Z",
    );
    send(&mut app, moved);
    let (_, shows, entries) = grid(&app);
    assert_eq!(shows, "2026-10-22");
    assert_eq!(entries.len(), 1);
}
