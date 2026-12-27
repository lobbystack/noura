//! The entries of the days a view shows, with every date of the events
//! that repeat. A series gives only the dates that show, and only as many
//! as the view draws become entries: thousands of daily events give more
//! than a hundred thousand dates a month.

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use plugin_sdk::Color;

use crate::{
    dates::{Now, add_days},
    entries::Entry,
    rules::{CalendarError, CalendarRange, select_calendar_entries},
    series::Occurrence,
    types::TASK,
};

/// What a run of days holds.
pub(crate) struct Period {
    /// Its entries in the order the rules set. When it holds more than the
    /// view draws, these are at least the first ones.
    pub(crate) entries: Vec<(Entry, Color)>,
    /// How many it holds.
    pub(crate) count: usize,
}

/// A date of the series at an index, and the instant that orders it.
type Dated = (Timestamp, usize, Occurrence);

/// Keep the first `most` of `dates`.
fn keep_first(dates: &mut Vec<Dated>, most: usize) {
    if dates.len() > most {
        dates.select_nth_unstable_by_key(most, |(at, series, _)| (*at, *series));
        dates.truncate(most);
    }
}

/// What the `days` days from `first` hold of `all`, for a view that draws
/// the first `most`.
pub(crate) fn period(
    all: Vec<(Entry, Color)>,
    now: &Now,
    (first, days): (Date, i64),
    most: usize,
) -> Result<Period, CalendarError> {
    let after = add_days(first, days);
    let (start, end) = (now.midnight(first), now.midnight(after));
    let range = CalendarRange::parse(&start, &end)?;
    let (repeating, mut entries): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|(entry, _)| entry.series.is_some());
    let mut dates: Vec<Dated> = Vec::new();
    let mut count = 0;
    for (index, (entry, _)) in repeating.iter().enumerate() {
        let Some(series) = &entry.series else {
            continue;
        };
        // Doing a late task takes it past today, so the dates in between
        // never come.
        let skipped = |date: &Occurrence| {
            entry.source_type == TASK && date.date > series.first() && date.date <= now.today
        };
        for date in series.occurrences(first, after) {
            if !range.holds(&date.span) || skipped(&date) {
                continue;
            }
            count += 1;
            // Days order by midnight in UTC, as the rules have it.
            let at = date.span.start.instant(&TimeZone::UTC);
            dates.push((at.unwrap_or(Timestamp::MIN), index, date));
            if dates.len() > most.saturating_mul(2) {
                keep_first(&mut dates, most);
            }
        }
    }
    keep_first(&mut dates, most);
    count -= dates.len();
    entries.extend(dates.iter().map(|(_, index, date)| {
        let (entry, color) = &repeating[*index];
        (entry.on(date), *color)
    }));
    let entries = select_calendar_entries(entries, &start, &end)?;
    count += entries.len();
    Ok(Period { entries, count })
}

/// The entry `key` names among `entries`, a date of a series included. A
/// series takes the key of an event that happens once as its first date,
/// and an event that stopped repeating the key of any of its dates.
pub(crate) fn find<'a>(mut entries: impl Iterator<Item = &'a Entry>, key: &str) -> Option<Entry> {
    let (base, date) = split(key);
    let entry = entries.find(|entry| entry.key == base)?;
    let Some(series) = &entry.series else {
        return Some(entry.clone());
    };
    let date = date.unwrap_or(series.first());
    series.occurrence(date).map(|date| entry.on(&date))
}

/// The key of the object's own entry in `key`, and the date of the series
/// after it.
pub(crate) fn split(key: &str) -> (&str, Option<Date>) {
    key.rsplit_once('@')
        .and_then(|(base, date)| Some((base, Some(date.parse().ok()?))))
        .unwrap_or((key, None))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::types::EVENT;

    fn toronto() -> Now {
        Now {
            zone: TimeZone::get("America/Toronto").unwrap(),
            today: "2026-12-21".parse().unwrap(),
        }
    }

    fn event(id: &str, properties: Value) -> (Entry, Color) {
        let properties = properties.as_object().unwrap().clone();
        let entry = Entry::of_event(id, id, properties, &toronto().zone);
        assert_eq!(entry.source_type, EVENT);
        (entry, Color::Blue)
    }

    fn keys(period: &Period) -> Vec<&str> {
        let entries = period.entries.iter();
        entries.map(|(entry, _)| entry.key.as_str()).collect()
    }

    fn day(day: &str) -> Date {
        day.parse().unwrap()
    }

    #[test]
    fn every_date_of_a_series_shows_among_the_events_that_happen_once() {
        let all = vec![
            event("once", json!({ "start": "2026-12-22T15:00:00-05:00" })),
            event(
                "weekly",
                json!({
                    "start": "2026-12-14T09:00:00-05:00",
                    "end": "2026-12-14T10:00:00-05:00",
                    "repeat": "FREQ=WEEKLY;BYDAY=MO,WE",
                    "repeat_except": ["2026-12-23"],
                    "repeat_changes": [{
                        "date": "2026-12-28",
                        "start": "2026-12-29T14:00:00-05:00",
                        "title": "Planning with Ada",
                    }],
                }),
            ),
        ];
        let period = period(all, &toronto(), (day("2026-12-20"), 14), 100).unwrap();
        assert_eq!(
            keys(&period),
            [
                "weekly:start@2026-12-21",
                "once:start",
                "weekly:start@2026-12-28",
                "weekly:start@2026-12-30",
            ]
        );
        assert_eq!(period.count, 4);
        let changed = &period.entries[2].0;
        assert_eq!(changed.title, "Planning with Ada");
        assert_eq!(changed.start, "2026-12-29T14:00:00-05:00");
        assert_eq!(changed.end, None);
        assert_eq!(changed.date, Some(day("2026-12-28")));
    }

    fn task(properties: Value) -> (Entry, Color) {
        let properties = properties.as_object().unwrap().clone();
        let entry = Entry::of(TASK, "task", "Water", properties, &toronto().zone);
        (entry, Color::Orange)
    }

    #[test]
    fn a_repeating_task_shows_where_it_stands_and_its_dates_to_come() {
        let shown = |properties: Value| {
            let all = vec![task(properties)];
            let period = period(all, &toronto(), (day("2026-12-13"), 14), 100).unwrap();
            let keys: Vec<String> = keys(&period).into_iter().map(str::to_owned).collect();
            keys
        };
        let every = |more: Value| {
            let mut properties = json!({ "due": "2026-12-19", "repeat": "FREQ=DAILY" });
            let held = properties.as_object_mut().unwrap();
            held.extend(more.as_object().unwrap().clone());
            properties
        };
        // Late by two days: done today, it goes to tomorrow.
        assert_eq!(
            shown(every(json!({ "repeat": "FREQ=DAILY;COUNT=5" }))),
            ["task:due", "task:due@2026-12-22", "task:due@2026-12-23"]
        );
        for once in [
            json!({ "status": "done" }),
            json!({ "status": "cancelled" }),
            json!({ "repeat_from": "completion" }),
            json!({ "repeat": "every blue moon" }),
            json!({ "repeat": "FREQ=DAILY;UNTIL=20261218" }),
        ] {
            assert_eq!(shown(every(once.clone())), ["task:due"], "{once}");
        }
        // You can't move them, and each finds its task.
        let water = task(every(json!({}))).0;
        let found = |key: &str| find(std::iter::once(&water), key).unwrap();
        assert_eq!(found("task:due").start, "2026-12-19");
        let later = found("task:due@2026-12-24");
        assert_eq!(later.start, "2026-12-24");
        assert!(!crate::details::movable(&later));
    }

    #[test]
    fn an_event_whose_rule_ends_before_it_shows_its_own_date() {
        let ended = json!({ "start": "2026-12-22", "repeat": "FREQ=DAILY;UNTIL=20261201" });
        let all = vec![event("ended", ended)];
        let period = period(all, &toronto(), (day("2026-12-20"), 7), 100).unwrap();
        assert_eq!(keys(&period), ["ended:start"]);
    }

    #[test]
    fn a_series_from_another_time_zone_shows_on_this_devices_days() {
        // Mondays at 1:00 in Paris are Sundays at 19:00 in Toronto.
        let paris = || {
            vec![event(
                "paris",
                json!({
                    "start": "2026-12-14T01:00:00+01:00",
                    "end": "2026-12-14T02:00:00+01:00",
                    "time_zone": "Europe/Paris",
                    "repeat": "FREQ=WEEKLY;BYDAY=MO",
                }),
            )]
        };
        let sunday = period(paris(), &toronto(), (day("2026-12-20"), 1), 100).unwrap();
        assert_eq!(keys(&sunday), ["paris:start@2026-12-21"]);
        let monday = period(paris(), &toronto(), (day("2026-12-21"), 1), 100).unwrap();
        assert!(monday.entries.is_empty());
        assert_eq!(monday.count, 0);
    }

    #[test]
    fn a_view_draws_the_first_dates_and_counts_them_all() {
        let daily = |id: &str, hour: u8| {
            event(
                id,
                json!({
                    "start": format!("2026-12-01T{hour:02}:00:00-05:00"),
                    "repeat": "FREQ=DAILY",
                }),
            )
        };
        let all = vec![
            daily("late", 20),
            daily("early", 8),
            event("noon", json!({ "start": "2026-12-21T12:00:00-05:00" })),
        ];
        let period = period(all, &toronto(), (day("2026-12-21"), 30), 3).unwrap();
        assert_eq!(period.count, 61);
        assert_eq!(
            keys(&period)[..3],
            [
                "early:start@2026-12-21",
                "noon:start",
                "late:start@2026-12-21"
            ]
        );
        assert!(period.entries.len() <= 4);
    }

    #[test]
    fn a_key_finds_its_date_before_and_after_the_event_repeats() {
        let (once, _) = event("a", json!({ "start": "2026-12-21" }));
        let (series, _) = event(
            "a",
            json!({ "start": "2026-12-21", "repeat": "FREQ=DAILY", "repeat_except": ["2026-12-23"] }),
        );
        let found = |entry: &Entry, key: &str| {
            find(std::iter::once(entry), key).map(|entry| (entry.key, entry.start))
        };
        let own = |key: &str, start: &str| Some((key.to_owned(), start.to_owned()));
        assert_eq!(found(&once, "a:start"), own("a:start", "2026-12-21"));
        assert_eq!(
            found(&once, "a:start@2026-12-22"),
            own("a:start", "2026-12-21")
        );
        assert_eq!(
            found(&series, "a:start"),
            own("a:start@2026-12-21", "2026-12-21")
        );
        assert_eq!(
            found(&series, "a:start@2026-12-22"),
            own("a:start@2026-12-22", "2026-12-22")
        );
        assert_eq!(found(&series, "a:start@2026-12-23"), None);
        assert_eq!(found(&series, "b:start"), None);
    }
}
