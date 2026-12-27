//! Seam 1: events that repeat, on the Calendar page and in the Inbox, with
//! the clock stopped at 11:00 on Wednesday 21 October 2026 in Toronto. One
//! file holds a series, and each of its dates is an entry of its own.

use crate::support;
use app_core::{App, OpenAs, ViewKind, ViewNode};
use support::{
    FakeSystem, Fixture,
    calendar::{Shown, go_to, grid, show, with_calendar},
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
    app.open_page(support::calendar::PAGE, OpenAs::Preview);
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
